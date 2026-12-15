//! 应用配置（设计文档 §5.5 / §10.2）
//! 存于 app_config 表，单行 JSON；启动时读取，设置页通过 update_app_config 写入。

use crate::error::{AppError, AppResult};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

pub const CONFIG_KEY: &str = "app";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderSettings {
    pub mode: String,
    pub dedupe_window_ms: u64,
    pub max_gap_ms: u64,
    pub device_name_hint: String,
    pub min_code_len: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoanConfig {
    pub default_days: i64,
    pub max_renew: i64,
    pub default_quota: i64,
    pub block_on_overdue: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackConfig {
    pub sound: bool,
    pub auto_commit: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub reader: ReaderSettings,
    pub loan: LoanConfig,
    pub feedback: FeedbackConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            reader: ReaderSettings {
                mode: "barcode-keyboard".into(),
                dedupe_window_ms: 800,
                max_gap_ms: 50,
                device_name_hint: "ACR122".into(),
                min_code_len: 6,
            },
            loan: LoanConfig {
                default_days: 30,
                max_renew: 1,
                default_quota: 3,
                block_on_overdue: false,
            },
            feedback: FeedbackConfig {
                sound: true,
                auto_commit: false,
            },
        }
    }
}

/// 读取配置；若不存在则写入默认值并返回
pub fn load_or_init(conn: &Connection) -> AppResult<AppConfig> {
    let raw: Option<String> = match conn.query_row(
        "SELECT value FROM app_config WHERE key = ?1",
        [CONFIG_KEY],
        |row| row.get(0),
    ) {
        Ok(v) => Some(v),
        Err(rusqlite::Error::QueryReturnedNoRows) => None,
        Err(e) => return Err(e.into()),
    };

    match raw {
        Some(json) => {
            let cfg: AppConfig = serde_json::from_str(&json)
                .map_err(|e| AppError::Config(format!("配置 JSON 解析失败: {e}")))?;
            Ok(cfg)
        }
        None => {
            let cfg = AppConfig::default();
            save(conn, &cfg)?;
            Ok(cfg)
        }
    }
}

pub fn save(conn: &Connection, cfg: &AppConfig) -> AppResult<()> {
    let json = serde_json::to_string(cfg)
        .map_err(|e| AppError::Config(format!("配置序列化失败: {e}")))?;
    conn.execute(
        "INSERT INTO app_config (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
        rusqlite::params![CONFIG_KEY, json],
    )?;
    Ok(())
}

/// 合并式更新：把 patch 序列化为 JSON 后逐字段覆盖（前端传 PartialConfig）
pub fn merge_patch(conn: &Connection, patch: serde_json::Value) -> AppResult<AppConfig> {
    let mut cfg = load_or_init(conn)?;
    let base = serde_json::to_value(&cfg)
        .map_err(|e| AppError::Config(format!("配置序列化失败: {e}")))?;
    let merged = deep_merge(base, patch);
    cfg = serde_json::from_value(merged)
        .map_err(|e| AppError::Config(format!("配置合并失败: {e}")))?;
    save(conn, &cfg)?;
    Ok(cfg)
}

pub fn deep_merge(base: serde_json::Value, patch: serde_json::Value) -> serde_json::Value {
    match (base, patch) {
        (serde_json::Value::Object(mut b), serde_json::Value::Object(p)) => {
            for (k, v) in p {
                let merged = match b.remove(&k) {
                    Some(old) => deep_merge(old, v),
                    None => v,
                };
                b.insert(k, merged);
            }
            serde_json::Value::Object(b)
        }
        (        _ , patch) => patch,
    }
}
