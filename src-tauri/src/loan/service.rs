//! 借阅事务服务（设计文档 §7.3 / §7.4）
//! 所有校验在事务内重读数据库，不信任会话快照；会话只是 UI 上下文。

use crate::config::LoanConfig;
use crate::error::{AppError, AppResult};
use crate::loan::rules::effective_quota;
use crate::loan::session::BorrowSession;
use crate::repo::{audit, book, borrower, loan};
use chrono::{Duration, Utc};
use rusqlite::{params, Connection, TransactionBehavior};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BorrowReceipt {
    pub loan_id: i64,
    pub book_title: String,
    pub borrower_name: String,
    pub due_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnReceipt {
    pub loan_id: i64,
    pub book_title: String,
    pub borrower_name: String,
    pub returned_at: String,
}

/// 借书：BEGIN IMMEDIATE → 校验 → INSERT loan → UPDATE book → audit → COMMIT
pub fn confirm_borrow(
    conn: &mut Connection,
    session: &BorrowSession,
    cfg: &LoanConfig,
    operator: Option<&str>,
) -> AppResult<BorrowReceipt> {
    let (b, r) = session.require_both()?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

    // 1. 读者状态
    let reader = borrower::get(&tx, r.id)?;
    if reader.status != "ACTIVE" {
        return Err(AppError::BorrowerInactive);
    }

    // 2. 配额（事务内重读）
    let open_cnt = loan::count_open(&tx, r.id)?;
    let limit = effective_quota(reader.max_quota, cfg.default_quota);
    if open_cnt >= limit {
        return Err(AppError::QuotaExceeded { limit });
    }

    // 3. 图书状态二次校验
    let book_row = book::get(&tx, b.id)?;
    if book_row.status != "AVAILABLE" {
        return Err(AppError::BookNotAvailable);
    }

    // 4. 逾期拦截（可配置）
    if cfg.block_on_overdue && loan::has_overdue(&tx, r.id)? {
        return Err(AppError::OverdueBlocked);
    }

    // 5. 写库
    let now = Utc::now();
    let due = now + Duration::days(cfg.default_days);
    let now_s = now.to_rfc3339();
    let due_s = due.to_rfc3339();
    let id = loan::insert_open(
        &tx,
        b.id,
        r.id,
        &now_s,
        &due_s,
        &b.raw_code,
        &r.raw_code,
        operator,
    )?;
    book::set_status(&tx, b.id, "BORROWED")?;
    audit::append(
        &tx,
        "BORROW",
        Some("LOAN"),
        Some(id),
        &serde_json::json!({ "bookId": b.id, "borrowerId": r.id }),
    )?;

    tx.commit()?;
    Ok(BorrowReceipt {
        loan_id: id,
        book_title: book_row.title,
        borrower_name: reader.name,
        due_at: due_s,
    })
}

/// 还书：单事件直接提交，不需要卡（设计文档 §7.4）
pub fn return_book(
    conn: &mut Connection,
    book_id: i64,
    operator: Option<&str>,
) -> AppResult<ReturnReceipt> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

    let loan_id = loan::find_open_by_book(&tx, book_id)?.ok_or(AppError::LoanNotFound)?;
    let l = loan::get(&tx, loan_id)?;
    let book_row = book::get(&tx, book_id)?;
    let reader = borrower::get(&tx, l.borrower_id)?;
    let now_s = Utc::now().to_rfc3339();

    tx.execute(
        "UPDATE loan SET status='RETURNED', returned_at=?1 WHERE id=?2",
        params![now_s, loan_id],
    )?;
    book::set_status(&tx, book_id, "AVAILABLE")?;
    audit::append(
        &tx,
        "RETURN",
        Some("LOAN"),
        Some(loan_id),
        &serde_json::json!({ "bookId": book_id, "operator": operator }),
    )?;

    tx.commit()?;
    Ok(ReturnReceipt {
        loan_id,
        book_title: book_row.title,
        borrower_name: reader.name,
        returned_at: now_s,
    })
}

/// 续借：校验 renewed_count < max_renew 且未逾期 → due_at 顺延
pub fn renew_loan(
    conn: &mut Connection,
    loan_id: i64,
    cfg: &LoanConfig,
    operator: Option<&str>,
) -> AppResult<loan::Loan> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let l = loan::get(&tx, loan_id)?;
    if l.status != "OPEN" {
        return Err(AppError::LoanNotFound);
    }
    let borrower_row = borrower::get(&tx, l.borrower_id)?;
    if borrower_row.status != "ACTIVE" {
        return Err(AppError::BorrowerInactive);
    }
    if l.renewed_count >= cfg.max_renew {
        return Err(AppError::RenewLimit);
    }
    // 已逾期不允许续借
    let now_s = crate::repo::now_rfc3339();
    if l.due_at < now_s {
        return Err(AppError::OverdueBlocked);
    }

    let mut due = chrono::DateTime::parse_from_rfc3339(&l.due_at)
        .map_err(|e| AppError::Db(format!("到期时间解析失败: {e}")))?
        .with_timezone(&Utc);
    due += Duration::days(cfg.default_days);
    let due_s = due.to_rfc3339();

    tx.execute(
        "UPDATE loan SET due_at=?1, renewed_count=renewed_count+1 WHERE id=?2",
        params![due_s, loan_id],
    )?;
    audit::append(
        &tx,
        "RENEW",
        Some("LOAN"),
        Some(loan_id),
        &serde_json::json!({ "operator": operator }),
    )?;
    tx.commit()?;
    loan::get(conn, loan_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repo::identifier;

    fn setup() -> (Connection, LoanConfig) {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(include_str!("../../migrations/v1__init.sql")).unwrap();
        let cfg = LoanConfig {
            default_days: 30,
            max_renew: 1,
            default_quota: 3,
            block_on_overdue: false,
        };
        (c, cfg)
    }

    fn seed(c: &Connection) {
        c.execute("INSERT INTO book (id,title) VALUES (1,'三体'),(2,'球状闪电')", []).unwrap();
        c.execute("INSERT INTO borrower (id,name,max_quota) VALUES (1,'张三',2)", []).unwrap();
        c.execute(
            "INSERT INTO identifier (code,code_type,entity_type,entity_id,is_primary) VALUES
             ('BOOK001','BARCODE','BOOK',1,1),('CARD001','BARCODE','BORROWER',1,1)",
            [],
        ).unwrap();
    }

    fn session_with_both() -> BorrowSession {
        let mut s = BorrowSession::new();
        s.push_book(1, "三体".into(), "BOOK001".into(), "e1");
        s.push_borrower(1, "张三".into(), "CARD001".into(), "e2");
        s
    }

    #[test]
    fn borrow_happy_path() {
        let (mut c, cfg) = setup();
        seed(&c);
        let receipt = confirm_borrow(&mut c, &session_with_both(), &cfg, Some("op1")).unwrap();
        assert!(receipt.loan_id > 0);
        let b = book::get(&c, 1).unwrap();
        assert_eq!(b.status, "BORROWED");
        assert_eq!(loan::count_open(&c, 1).unwrap(), 1);
        let logs = audit::list(&c, 10).unwrap();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].action, "BORROW");
    }

    #[test]
    fn borrow_quota_enforced_in_transaction() {
        let (mut c, cfg) = setup();
        seed(&c);
        // 先塞满配额（已借 2 册，读者 max_quota=2）
        let now = crate::repo::now_rfc3339();
        for bid in [1, 2] {
            loan::insert_open(&c, bid, 1, &now, &now, "X", "Y", None).unwrap();
            book::set_status(&c, bid, "BORROWED").unwrap();
        }
        // 会话指向书1（已借出）会先撞 BookNotAvailable；改用第三本书避免状态干扰
        c.execute("INSERT INTO book (id,title) VALUES (3,'三体3')", []).unwrap();
        let mut s = BorrowSession::new();
        s.push_book(3, "三体3".into(), "BOOK003".into(), "e1");
        s.push_borrower(1, "张三".into(), "CARD001".into(), "e2");
        assert!(matches!(confirm_borrow(&mut c, &s, &cfg, None), Err(AppError::QuotaExceeded { limit: 2 })));
    }

    #[test]
    fn borrow_book_unavailable_blocked() {
        let (mut c, cfg) = setup();
        seed(&c);
        book::set_status(&c, 1, "REPAIR").unwrap();
        assert!(matches!(
            confirm_borrow(&mut c, &session_with_both(), &cfg, None),
            Err(AppError::BookNotAvailable)
        ));
    }

    #[test]
    fn borrow_inactive_borrower_blocked() {
        let (mut c, cfg) = setup();
        seed(&c);
        borrower::upsert(&c, &borrower::BorrowerInput {
            id: Some(1), name: "张三".into(), status: Some("GRADUATED".into()), ..Default::default()
        }).unwrap();
        assert!(matches!(
            confirm_borrow(&mut c, &session_with_both(), &cfg, None),
            Err(AppError::BorrowerInactive)
        ));
    }

    #[test]
    fn return_flow_restores_book() {
        let (mut c, cfg) = setup();
        seed(&c);
        confirm_borrow(&mut c, &session_with_both(), &cfg, None).unwrap();
        let receipt = return_book(&mut c, 1, Some("op1")).unwrap();
        assert!(receipt.returned_at.contains('T'));
        assert_eq!(book::get(&c, 1).unwrap().status, "AVAILABLE");
        assert_eq!(loan::count_open(&c, 1).unwrap(), 0);
    }

    #[test]
    fn return_without_open_loan_fails() {
        let (mut c, _cfg) = setup();
        seed(&c);
        assert!(matches!(return_book(&mut c, 1, None), Err(AppError::LoanNotFound)));
    }

    #[test]
    fn renew_respects_limit() {
        let (mut c, cfg) = setup();
        seed(&c);
        confirm_borrow(&mut c, &session_with_both(), &cfg, None).unwrap();
        let loan_id = loan::find_open_by_book(&c, 1).unwrap().unwrap();
        let renewed = renew_loan(&mut c, loan_id, &cfg, None).unwrap();
        assert_eq!(renewed.renewed_count, 1);
        assert!(matches!(renew_loan(&mut c, loan_id, &cfg, None), Err(AppError::RenewLimit)));
    }

    #[test]
    fn unique_open_book_constraint_holds() {
        let (c, _cfg) = setup();
        seed(&c);
        let now = crate::repo::now_rfc3339();
        loan::insert_open(&c, 1, 1, &now, &now, "A", "B", None).unwrap();
        assert!(loan::insert_open(&c, 1, 1, &now, &now, "C", "D", None).is_err());
    }

    #[test]
    fn transaction_rollback_on_rule_failure() {
        let (mut c, cfg) = setup();
        seed(&c);
        borrower::upsert(&c, &borrower::BorrowerInput {
            id: Some(1), name: "张三".into(), status: Some("SUSPENDED".into()), ..Default::default()
        }).unwrap();
        let _ = confirm_borrow(&mut c, &session_with_both(), &cfg, None);
        // 失败后没有任何 loan 落库
        let n: i64 = c.query_row("SELECT COUNT(*) FROM loan", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn bind_and_nfc_import() {
        let (c, _cfg) = setup();
        seed(&c);
        identifier::bind(&c, "04A61EC0FE", "NFC_UID", "BOOK", 1, false).unwrap();
        let (ok, errs) = identifier::import_nfc_bindings(
            &c,
            &[("04A61EC0FF".into(), "BOOK".into(), 1), ("BAD".into(), "BOOK".into(), 999)],
        ).unwrap();
        assert_eq!(ok, 1);
        assert_eq!(errs.len(), 1);
    }
}
