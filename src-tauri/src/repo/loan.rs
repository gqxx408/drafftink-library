use crate::error::{AppError, AppResult};
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Loan {
    pub id: i64,
    pub book_id: i64,
    pub borrower_id: i64,
    pub borrowed_at: String,
    pub due_at: String,
    pub returned_at: Option<String>,
    pub renewed_count: i64,
    pub status: String,
    pub book_title: Option<String>,
    pub borrower_name: Option<String>,
}

pub fn count_open(conn: &Connection, borrower_id: i64) -> AppResult<i64> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM loan WHERE borrower_id=?1 AND status='OPEN'",
        [borrower_id],
        |r| r.get(0),
    )?;
    Ok(n)
}

pub fn has_overdue(conn: &Connection, borrower_id: i64) -> AppResult<bool> {
    let now = crate::repo::now_rfc3339();
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM loan WHERE borrower_id=?1 AND status='OPEN' AND due_at < ?2",
        params![borrower_id, now],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

pub fn find_open_by_book(conn: &Connection, book_id: i64) -> AppResult<Option<i64>> {
    let id: Option<i64> = conn
        .query_row(
            "SELECT id FROM loan WHERE book_id=?1 AND status='OPEN'",
            [book_id],
            |r| r.get(0),
        )
        .ok();
    Ok(id)
}

pub fn get(conn: &Connection, id: i64) -> AppResult<Loan> {
    conn.query_row(
        "SELECT l.id,l.book_id,l.borrower_id,l.borrowed_at,l.due_at,l.returned_at,
                l.renewed_count,l.status,b.title,r.name
         FROM loan l JOIN book b ON b.id=l.book_id JOIN borrower r ON r.id=l.borrower_id
         WHERE l.id=?1",
        [id],
        |r| Ok(Loan {
            id: r.get(0)?,
            book_id: r.get(1)?,
            borrower_id: r.get(2)?,
            borrowed_at: r.get(3)?,
            due_at: r.get(4)?,
            returned_at: r.get(5)?,
            renewed_count: r.get(6)?,
            status: r.get(7)?,
            book_title: r.get(8)?,
            borrower_name: r.get(9)?,
        }),
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => AppError::LoanNotFound,
        other => other.into(),
    })
}

#[allow(clippy::too_many_arguments)]
pub fn insert_open(
    conn: &Connection,
    book_id: i64,
    borrower_id: i64,
    borrowed_at: &str,
    due_at: &str,
    book_code: &str,
    card_code: &str,
    operator: Option<&str>,
) -> AppResult<i64> {
    conn.execute(
        "INSERT INTO loan (book_id,borrower_id,borrowed_at,due_at,status,book_ident_code,card_ident_code,operator)
         VALUES (?1,?2,?3,?4,'OPEN',?5,?6,?7)",
        params![book_id, borrower_id, borrowed_at, due_at, book_code, card_code, operator],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn list(
    conn: &Connection,
    status: Option<&str>,
    borrower_id: Option<i64>,
    only_overdue: bool,
    limit: i64,
    offset: i64,
) -> AppResult<(Vec<Loan>, i64)> {
    let st = status.unwrap_or("");
    let bid = borrower_id.unwrap_or(-1);
    let now = crate::repo::now_rfc3339();
    let overdue_flag = only_overdue as i64;

    let total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM loan l WHERE (?1='' OR l.status=?1)
         AND (?2=-1 OR l.borrower_id=?2)
         AND (?3=0 OR (l.status='OPEN' AND l.due_at < ?4))",
        params![st, bid, overdue_flag, now],
        |r| r.get(0),
    )?;

    let sql = "SELECT l.id,l.book_id,l.borrower_id,l.borrowed_at,l.due_at,l.returned_at,
                      l.renewed_count,l.status,b.title,r.name
               FROM loan l JOIN book b ON b.id=l.book_id JOIN borrower r ON r.id=l.borrower_id
               WHERE (?1='' OR l.status=?1) AND (?2=-1 OR l.borrower_id=?2)
                 AND (?3=0 OR (l.status='OPEN' AND l.due_at < ?4))
               ORDER BY l.id DESC LIMIT ?5 OFFSET ?6";
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params![st, bid, overdue_flag, now, limit, offset], |r| Ok(Loan {
        id: r.get(0)?,
        book_id: r.get(1)?,
        borrower_id: r.get(2)?,
        borrowed_at: r.get(3)?,
        due_at: r.get(4)?,
        returned_at: r.get(5)?,
        renewed_count: r.get(6)?,
        status: r.get(7)?,
        book_title: r.get(8)?,
        borrower_name: r.get(9)?,
    }))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok((out, total))
}
