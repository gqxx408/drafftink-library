//! 借阅与查询管理相关 Tauri 命令（设计文档 §8.1）

use crate::app_state::AppState;
use crate::backup::{self};
use crate::config::AppConfig;
use crate::error::{AppError, AppResult};
use crate::ident::resolver::resolve;
use crate::loan::service;
use crate::repo::{audit, book, borrower, identifier, loan};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, State};

// ——— 会话 ———

#[tauri::command]
pub fn get_session(state: State<'_, AppState>) -> AppResult<crate::loan::session::SessionView> {
    let s = state.bus.session.lock().map_err(|_| AppError::DbBusy)?;
    Ok(s.snapshot())
}

#[tauri::command]
pub fn reset_session(state: State<'_, AppState>) -> AppResult<()> {
    let mut s = state.bus.session.lock().map_err(|_| AppError::DbBusy)?;
    s.reset();
    Ok(())
}

#[tauri::command]
pub fn confirm_borrow(state: State<'_, AppState>) -> AppResult<service::BorrowReceipt> {
    let cfg = state.bus.config();
    let session = state.bus.session.lock().map_err(|_| AppError::DbBusy)?.clone();
    let receipt = {
        let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
        service::confirm_borrow(&mut db, &session, &cfg.loan, None)?
    };
    // 成功后复位会话
    let mut s = state.bus.session.lock().map_err(|_| AppError::DbBusy)?;
    s.reset();
    let _ = state.app_handle.emit("loan://completed", &receipt);
    Ok(receipt)
}

#[tauri::command]
pub fn return_book(state: State<'_, AppState>, raw_code: String) -> AppResult<service::ReturnReceipt> {
    let book_id = {
        let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
        let resolved = resolve(&mut *db, &raw_code, None)?;
        match resolved {
            crate::ident::resolver::ResolvedSubject::Book { book_id, .. } => book_id,
            crate::ident::resolver::ResolvedSubject::Unknown(_) => return Err(AppError::IdentUnknown),
            _ => return Err(AppError::BookNotAvailable),
        }
    };
    let receipt = {
        let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
        service::return_book(&mut db, book_id, None)?
    };
    let _ = state.app_handle.emit("loan://completed", &receipt);
    Ok(receipt)
}

#[tauri::command]
pub fn renew_loan(state: State<'_, AppState>, loan_id: i64) -> AppResult<loan::Loan> {
    let cfg = state.bus.config();
    let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
    service::renew_loan(&mut db, loan_id, &cfg.loan, None)
}

// ——— 查询 ———

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageQuery {
    pub keyword: Option<String>,
    pub status: Option<String>,
    pub borrower_id: Option<i64>,
    pub only_overdue: Option<bool>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

impl PageQuery {
    fn limit(&self) -> i64 {
        self.limit.unwrap_or(50).clamp(1, 500)
    }
    fn offset(&self) -> i64 {
        self.offset.unwrap_or(0).max(0)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: i64,
}

#[tauri::command]
pub fn list_books(state: State<'_, AppState>, query: PageQuery) -> AppResult<Page<book::Book>> {
    let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
    let (items, total) = book::list(
        &mut *db,
        query.keyword.as_deref(),
        query.status.as_deref(),
        query.limit(),
        query.offset(),
    )?;
    Ok(Page { items, total })
}

#[tauri::command]
pub fn get_book(state: State<'_, AppState>, id: i64) -> AppResult<book::Book> {
    let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
    book::get(&mut *db, id)
}

#[tauri::command]
pub fn upsert_book(state: State<'_, AppState>, input: book::BookInput) -> AppResult<i64> {
    let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
    let id = book::upsert(&mut *db, &input)?;
    audit::append(&mut *db, "UPSERT_BOOK", Some("BOOK"), Some(id), &serde_json::json!({}))?;
    Ok(id)
}

#[tauri::command]
pub fn list_borrowers(state: State<'_, AppState>, query: PageQuery) -> AppResult<Page<borrower::Borrower>> {
    let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
    let (items, total) = borrower::list(
        &mut *db,
        query.keyword.as_deref(),
        query.status.as_deref(),
        query.limit(),
        query.offset(),
    )?;
    Ok(Page { items, total })
}

#[tauri::command]
pub fn upsert_borrower(state: State<'_, AppState>, input: borrower::BorrowerInput) -> AppResult<i64> {
    let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
    let id = borrower::upsert(&mut *db, &input)?;
    audit::append(&mut *db, "UPSERT_BORROWER", Some("BORROWER"), Some(id), &serde_json::json!({}))?;
    Ok(id)
}

#[tauri::command]
pub fn list_loans(state: State<'_, AppState>, query: PageQuery) -> AppResult<Page<loan::Loan>> {
    let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
    let (items, total) = loan::list(
        &mut *db,
        query.status.as_deref(),
        query.borrower_id,
        query.only_overdue.unwrap_or(false),
        query.limit(),
        query.offset(),
    )?;
    Ok(Page { items, total })
}

#[tauri::command]
pub fn list_overdue(state: State<'_, AppState>, query: PageQuery) -> AppResult<Page<loan::Loan>> {
    let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
    let (items, total) = loan::list(&mut *db, None, query.borrower_id, true, query.limit(), query.offset())?;
    Ok(Page { items, total })
}

#[tauri::command]
pub fn list_identifiers(
    state: State<'_, AppState>,
    entity_type: String,
    entity_id: i64,
) -> AppResult<Vec<identifier::Identifier>> {
    let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
    identifier::list_for_entity(&mut *db, &entity_type, entity_id)
}

#[tauri::command]
pub fn bind_identifier(
    state: State<'_, AppState>,
    code: String,
    code_type: String,
    entity_type: String,
    entity_id: i64,
    is_primary: bool,
) -> AppResult<()> {
    let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
    let mut tx = db.transaction()?;
    identifier::ensure_entity_exists(&mut tx, &entity_type, entity_id)?;
    identifier::bind(&mut tx, &code, &code_type, &entity_type, entity_id, is_primary)?;
    audit::append(
        &mut tx,
        "BIND_IDENTIFIER",
        Some(&entity_type),
        Some(entity_id),
        &serde_json::json!({ "codeType": code_type }),
    )?;
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub ok: usize,
    pub errors: Vec<String>,
}

#[tauri::command]
pub fn import_csv(state: State<'_, AppState>, kind: String, content: String) -> AppResult<ImportReport> {
    let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
    let mut ok = 0usize;
    let mut errors = Vec::new();

    match kind.as_str() {
        "nfc" | "nfc_uid" => {
            let mut rows = Vec::new();
            for (i, line) in content.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() || i == 0 && line.to_lowercase().starts_with("uid") {
                    continue;
                }
                let cols: Vec<&str> = line.split(',').collect();
                if cols.len() < 3 {
                    errors.push(format!("第 {} 行格式错误", i + 1));
                    continue;
                }
                match cols[2].trim().parse::<i64>() {
                    Ok(eid) => rows.push((cols[0].trim().into(), cols[1].trim().into(), eid)),
                    Err(_) => errors.push(format!("第 {} 行 entity_id 非数字", i + 1)),
                }
            }
            let (n, errs) = identifier::import_nfc_bindings(&mut db, &rows)?;
            ok = n;
            errors.extend(errs);
        }
        "book" => {
            let mut tx = db.transaction()?;
            for (i, line) in content.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() || i == 0 && line.to_lowercase().starts_with("title") {
                    continue;
                }
                let cols: Vec<&str> = line.split(',').collect();
                if cols.is_empty() || cols[0].trim().is_empty() {
                    errors.push(format!("第 {} 行标题为空", i + 1));
                    continue;
                }
                match book::upsert(&mut tx, &book::BookInput {
                    title: cols[0].trim().into(),
                    isbn: cols.get(1).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                    author: cols.get(2).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                    ..Default::default()
                }) {
                    Ok(_) => ok += 1,
                    Err(e) => errors.push(format!("第 {} 行: {e}", i + 1)),
                }
            }
            tx.commit()?;
        }
        "borrower" => {
            let mut tx = db.transaction()?;
            for (i, line) in content.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() || i == 0 && line.to_lowercase().starts_with("name") {
                    continue;
                }
                let cols: Vec<&str> = line.split(',').collect();
                if cols.is_empty() || cols[0].trim().is_empty() {
                    errors.push(format!("第 {} 行姓名为空", i + 1));
                    continue;
                }
                match borrower::upsert(&mut tx, &borrower::BorrowerInput {
                    name: cols[0].trim().into(),
                    class_name: cols.get(1).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                    grade: cols.get(2).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
                    ..Default::default()
                }) {
                    Ok(_) => ok += 1,
                    Err(e) => errors.push(format!("第 {} 行: {e}", i + 1)),
                }
            }
            tx.commit()?;
        }
        other => return Err(AppError::InvalidArg(format!("不支持的导入类型: {other}"))),
    }
    Ok(ImportReport { ok, errors })
}

// ——— 配置与备份 ———

#[tauri::command]
pub fn get_app_config(state: State<'_, AppState>) -> AppResult<AppConfig> {
    Ok(state.bus.config())
}

#[tauri::command]
pub fn update_app_config(
    state: State<'_, AppState>,
    patch: serde_json::Value,
) -> AppResult<AppConfig> {
    let current = state.bus.config();
    let base = serde_json::to_value(&current)
        .map_err(|e| AppError::Config(e.to_string()))?;
    let merged = crate::config::deep_merge(base, patch);
    let next: AppConfig = serde_json::from_value(merged)
        .map_err(|e| AppError::Config(format!("配置合并失败: {e}")))?;
    state.bus.update_config(next.clone())?;
    Ok(next)
}

#[tauri::command]
pub fn list_audit(state: State<'_, AppState>, limit: Option<i64>) -> AppResult<Vec<audit::AuditLog>> {
    let mut db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
    audit::list(&mut *db, limit.unwrap_or(100).clamp(1, 1000))
}

#[tauri::command]
pub fn backup_now(state: State<'_, AppState>) -> AppResult<String> {
    let p = backup::backup(&state.backup)?;
    Ok(p.to_string_lossy().to_string())
}

#[tauri::command]
pub fn list_backups(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    backup::list_backups(&state.backup)
}

#[tauri::command]
pub fn restore_backup(state: State<'_, AppState>, file_name: String) -> AppResult<()> {
    // 恢复前关闭连接；恢复后应用无法立即重连（Tauri 进程需重启），这里返回成功并提示重启
    let from = state.backup.backup_dir.join(&file_name);
    {
        let db = state.bus.db.lock().map_err(|_| AppError::DbBusy)?;
        drop(db);
    }
    backup::restore(&state.backup, &from)
}
