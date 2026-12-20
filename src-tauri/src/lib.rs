//! 图书管理系统 · Rust Core（Tauri 2）
//! 分层：ident 识别抽象层 / loan 领域层 / repo 数据访问层（设计文档 §3）

pub mod app_state;
pub mod backup;
pub mod config;
pub mod db;
pub mod error;
pub mod ident;
pub mod loan;
pub mod repo;

#[cfg(test)]
pub mod test_support;

use app_state::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::default().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let state = AppState::bootstrap_with_handle(&handle)
                .map_err(|e| format!("应用初始化失败: {e}"))?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // 识别
            ident::cmd::get_reader_status,
            ident::cmd::list_reader_kinds,
            ident::cmd::switch_reader,
            ident::cmd::submit_scan,
            ident::cmd::inject_mock_event,
            // 会话与借阅
            loan::cmd::get_session,
            loan::cmd::reset_session,
            loan::cmd::confirm_borrow,
            loan::cmd::return_book,
            loan::cmd::renew_loan,
            // 查询与管理
            loan::cmd::list_books,
            loan::cmd::get_book,
            loan::cmd::upsert_book,
            loan::cmd::list_borrowers,
            loan::cmd::upsert_borrower,
            loan::cmd::list_loans,
            loan::cmd::list_overdue,
            loan::cmd::list_identifiers,
            loan::cmd::bind_identifier,
            loan::cmd::import_csv,
            // 配置与备份
            loan::cmd::get_app_config,
            loan::cmd::update_app_config,
            loan::cmd::list_audit,
            loan::cmd::backup_now,
            loan::cmd::list_backups,
            loan::cmd::restore_backup,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run library app");
}
