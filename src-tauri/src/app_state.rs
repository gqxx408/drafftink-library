//! 应用状态与启动引导（设计文档 §3.4 / §6.3）
//! AppState = BusState(共享 DB/会话/配置) + Registry(识别适配器) + BackupConfig

use crate::backup::{self, BackupConfig};
use crate::config;
use crate::error::{AppError, AppResult};
use crate::ident::adapter::{AdapterContext, ReaderConfig};
use crate::ident::bus::{BusState, TauriEventSink};
use crate::ident::registry::ReaderRegistry;
use crate::ident::types::ReaderKind;
use rusqlite::{Connection, TransactionBehavior};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::Manager;

pub struct AppState {
    pub bus: Arc<BusState>,
    pub registry: Arc<ReaderRegistry>,
    pub backup: BackupConfig,
    pub app_handle: tauri::AppHandle,
}

impl AppState {
    /// 从 Tauri AppHandle 引导：定位数据目录 → 备份 → 建库迁移 → 读配置 → 建总线/注册表 → 启动初始适配器
    pub fn bootstrap_with_handle(app: &tauri::AppHandle) -> AppResult<Self> {
        let data_dir: PathBuf = app
            .path()
            .app_data_dir()
            .map_err(|e| AppError::Io(format!("获取数据目录失败: {e}")))?;
        std::fs::create_dir_all(&data_dir)
            .map_err(|e| AppError::Io(format!("创建数据目录失败: {e}")))?;

        let db_path = data_dir.join("library.sqlite3");
        let backup_cfg = BackupConfig {
            db_path: db_path.clone(),
            backup_dir: data_dir.join("backup"),
        };
        // 迁移前强制备份（首次运行时库还不存在，backup 会跳过）
        if db_path.exists() {
            let _ = backup::backup(&backup_cfg);
        }

        let mut conn = Connection::open(&db_path)?;
        apply_migrations(&mut conn)?;

        let cfg = config::load_or_init(&conn)?;
        let reader_cfg = Arc::new(ReaderConfig {
            min_code_len: cfg.reader.min_code_len,
            dedupe_window_ms: cfg.reader.dedupe_window_ms,
            max_gap_ms: cfg.reader.max_gap_ms,
            device_name_hint: cfg.reader.device_name_hint.clone(),
        });

        let bus = Arc::new(BusState::new(conn, cfg.clone()));
        let event_sink: Arc<TauriEventSink> = Arc::new(TauriEventSink {
            app: app.clone(),
            state: bus.clone(),
        });
        let ctx = AdapterContext {
            sink: event_sink,
            config: reader_cfg,
        };
        let registry = Arc::new(ReaderRegistry::new(ctx));

        // 启动配置指定的适配器（无效值回退 barcode-keyboard）
        let initial = ReaderKind::parse(&cfg.reader.mode).unwrap_or(ReaderKind::BarcodeKeyboard);
        let _ = registry.start_initial(initial);

        Ok(Self {
            bus,
            registry,
            backup: backup_cfg,
            app_handle: app.clone(),
        })
    }
}

/// 按序应用迁移脚本，单事务内执行并写版本号；脚本幂等
pub fn apply_migrations(conn: &mut Connection) -> AppResult<()> {
    let migrations: &[(&str, i64, &str)] = &[
        (include_str!("../migrations/v1__init.sql"), 1, "init schema"),
    ];

    // 确定已应用版本集合
    let has_table: bool = {
        let mut stmt = conn.prepare(
            "SELECT name FROM sqlite_master WHERE type='table' AND name='schema_migration'",
        )?;
        stmt.exists([])?
    };
    let applied: Vec<i64> = if has_table {
        let mut stmt = conn.prepare("SELECT version FROM schema_migration")?;
        let rows = stmt.query_map([], |r| r.get::<_, i64>(0))?;
        let mut v = Vec::new();
        for r in rows {
            v.push(r?);
        }
        v
    } else {
        Vec::new()
    };

    // 所有未应用的迁移在单事务内执行并登记版本
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for (sql, version, desc) in migrations {
        if applied.contains(version) {
            continue;
        }
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT OR IGNORE INTO schema_migration (version, description) VALUES (?1, ?2)",
            rusqlite::params![version, desc],
        )?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_apply_and_are_idempotent() {
        let mut c = Connection::open_in_memory().unwrap();
        apply_migrations(&mut c).unwrap();
        apply_migrations(&mut c).unwrap();
        let n: i64 = c.query_row(
            "SELECT COUNT(*) FROM schema_migration WHERE version=1",
            [],
            |r| r.get(0),
        ).unwrap();
        assert_eq!(n, 1);
        // 关键表与约束存在
        c.execute("INSERT INTO book (title) VALUES ('测试')", []).unwrap();
    }

    #[test]
    fn unique_open_book_index_exists() {
        let mut c = Connection::open_in_memory().unwrap();
        apply_migrations(&mut c).unwrap();
        c.execute("INSERT INTO book (id,title) VALUES (1,'A')", []).unwrap();
        c.execute("INSERT INTO borrower (id,name) VALUES (1,'B')", []).unwrap();
        let now = chrono::Utc::now().to_rfc3339();
        c.execute(
            "INSERT INTO loan (book_id,borrower_id,borrowed_at,due_at) VALUES (1,1,?1,?2)",
            rusqlite::params![now, now],
        ).unwrap();
        assert!(c.execute(
            "INSERT INTO loan (book_id,borrower_id,borrowed_at,due_at) VALUES (1,1,?1,?2)",
            rusqlite::params![now, now],
        ).is_err());
    }
}
