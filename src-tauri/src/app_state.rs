//! 应用状态与启动引导（设计文档 §3.4 / §6.3，PG 适配）
//! AppState = BusState(共享 PG Client/会话/配置) + Registry(识别适配器) + BackupConfig

use crate::backup::{self, BackupConfig};
use crate::config;
use crate::db;
use crate::error::{AppError, AppResult};
use crate::ident::adapter::{AdapterContext, ReaderConfig};
use crate::ident::bus::{BusState, TauriEventSink};
use crate::ident::registry::ReaderRegistry;
use crate::ident::types::ReaderKind;
use postgres::Client;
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
    /// 从 Tauri AppHandle 引导：定位数据目录 → 迁移前备份 → 连接PG → 迁移 → 读配置
    /// → 建总线/注册表 → 启动初始适配器
    pub fn bootstrap_with_handle(app: &tauri::AppHandle) -> AppResult<Self> {
        let data_dir: PathBuf = app
            .path()
            .app_data_dir()
            .map_err(|e| AppError::Io(format!("获取数据目录失败: {e}")))?;
        std::fs::create_dir_all(&data_dir)
            .map_err(|e| AppError::Io(format!("创建数据目录失败: {e}")))?;

        let backup_cfg = BackupConfig {
            data_dir: data_dir.clone(),
            backup_dir: data_dir.join("backup"),
        };
        // 迁移前强制逻辑备份（pg_dump）；失败不阻断启动，仅记录
        let _ = backup::backup(&backup_cfg);

        let mut conn = db::connect()?;
        apply_migrations(&mut conn)?;

        let cfg = config::load_or_init(&mut conn)?;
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
pub fn apply_migrations(conn: &mut Client) -> AppResult<()> {
    let migrations: &[(&str, i64, &str)] = &[
        (include_str!("../migrations/v1__init.sql"), 1, "init schema"),
    ];

    let has_table: bool = {
        let row = conn.query_opt(
            "SELECT 1 FROM information_schema.tables
             WHERE table_schema = CURRENT_SCHEMA() AND table_name = 'schema_migration'",
            &[],
        )?;
        row.is_some()
    };
    let applied: Vec<i64> = if has_table {
        conn.query("SELECT version FROM schema_migration", &[])?
            .iter().map(|r| r.get::<_, i64>(0)).collect()
    } else {
        Vec::new()
    };

    let mut tx = conn.transaction()?;
    for (sql, version, desc) in migrations {
        if applied.contains(version) {
            continue;
        }
        tx.batch_execute(sql)?;
        tx.execute(
            "INSERT INTO schema_migration (version, description) VALUES ($1, $2)
             ON CONFLICT (version) DO NOTHING",
            &[version, desc],
        )?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestDb;

    #[test]
    fn migrations_apply_and_are_idempotent() {
        let mut t = TestDb::fresh();
        apply_migrations(&mut t.client).unwrap();
        apply_migrations(&mut t.client).unwrap();
        let n: i64 = t.client.query_one(
            "SELECT COUNT(*) FROM schema_migration WHERE version=1", &[]).unwrap().get(0);
        assert_eq!(n, 1);
        t.client.execute("INSERT INTO book (title) VALUES ('测试')", &[]).unwrap();
    }

    #[test]
    fn unique_open_book_index_exists() {
        let mut t = TestDb::fresh();
        apply_migrations(&mut t.client).unwrap();
        t.exec("INSERT INTO book (id,title) VALUES (1,'A')");
        t.exec("INSERT INTO borrower (id,name) VALUES (1,'B')");
        let now = crate::repo::now_rfc3339();
        t.client.execute(
            "INSERT INTO loan (book_id,borrower_id,borrowed_at,due_at) VALUES (1,1,$1,$2)",
            &[&now, &now],
        ).unwrap();
        assert!(t.client.execute(
            "INSERT INTO loan (book_id,borrower_id,borrowed_at,due_at) VALUES (1,1,$1,$2)",
            &[&now, &now],
        ).is_err());
    }
}
