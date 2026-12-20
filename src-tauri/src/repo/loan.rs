use crate::error::{AppError, AppResult};
use postgres::GenericClient;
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

fn map(r: &postgres::Row) -> Loan {
    Loan {
        id: r.get(0),
        book_id: r.get(1),
        borrower_id: r.get(2),
        borrowed_at: r.get(3),
        due_at: r.get(4),
        returned_at: r.get(5),
        renewed_count: r.get(6),
        status: r.get(7),
        book_title: r.get(8),
        borrower_name: r.get(9),
    }
}

pub fn count_open<C: GenericClient + ?Sized>(conn: &mut C, borrower_id: i64) -> AppResult<i64> {
    let n: i64 = conn.query_one(
        "SELECT COUNT(*) FROM loan WHERE borrower_id=$1 AND status='OPEN'",
        &[&borrower_id],
    )?.get(0);
    Ok(n)
}

pub fn has_overdue<C: GenericClient + ?Sized>(conn: &mut C, borrower_id: i64) -> AppResult<bool> {
    let now = crate::repo::now_rfc3339();
    let n: i64 = conn.query_one(
        "SELECT COUNT(*) FROM loan WHERE borrower_id=$1 AND status='OPEN' AND due_at < $2",
        &[&borrower_id, &now],
    )?.get(0);
    Ok(n > 0)
}

pub fn find_open_by_book<C: GenericClient + ?Sized>(conn: &mut C, book_id: i64) -> AppResult<Option<i64>> {
    let row = conn.query_opt(
        "SELECT id FROM loan WHERE book_id=$1 AND status='OPEN'",
        &[&book_id],
    )?;
    Ok(row.map(|r| r.get(0)))
}

pub fn get<C: GenericClient + ?Sized>(conn: &mut C, id: i64) -> AppResult<Loan> {
    conn.query_opt(
        "SELECT l.id,l.book_id,l.borrower_id,l.borrowed_at,l.due_at,l.returned_at,
                l.renewed_count,l.status,b.title,r.name
         FROM loan l JOIN book b ON b.id=l.book_id JOIN borrower r ON r.id=l.borrower_id
         WHERE l.id=$1",
        &[&id],
    )?
    .map(|r| map(&r))
    .ok_or(AppError::LoanNotFound)
}

#[allow(clippy::too_many_arguments)]
pub fn insert_open<C: GenericClient + ?Sized>(
    conn: &mut C,
    book_id: i64,
    borrower_id: i64,
    borrowed_at: &str,
    due_at: &str,
    book_code: &str,
    card_code: &str,
    operator: Option<&str>,
) -> AppResult<i64> {
    let row = conn.query_one(
        "INSERT INTO loan (book_id,borrower_id,borrowed_at,due_at,status,book_ident_code,card_ident_code,operator)
         VALUES ($1,$2,$3,$4,'OPEN',$5,$6,$7) RETURNING id",
        &[&book_id, &borrower_id, &borrowed_at, &due_at, &book_code, &card_code, &operator],
    )?;
    Ok(row.get(0))
}

pub fn list<C: GenericClient + ?Sized>(
    conn: &mut C,
    status: Option<&str>,
    borrower_id: Option<i64>,
    only_overdue: bool,
    limit: i64,
    offset: i64,
) -> AppResult<(Vec<Loan>, i64)> {
    let st = status.unwrap_or("").to_string();
    let bid = borrower_id.unwrap_or(-1);
    let now = crate::repo::now_rfc3339();
    let overdue_flag = if only_overdue { 1i64 } else { 0i64 };

    let total: i64 = conn.query_one(
        "SELECT COUNT(*) FROM loan l WHERE ($1='' OR l.status=$1)
         AND ($2=-1 OR l.borrower_id=$2)
         AND ($3=0 OR (l.status='OPEN' AND l.due_at < $4))",
        &[&st, &bid, &overdue_flag, &now],
    )?.get(0);

    let rows = conn.query(
        "SELECT l.id,l.book_id,l.borrower_id,l.borrowed_at,l.due_at,l.returned_at,
                l.renewed_count,l.status,b.title,r.name
         FROM loan l JOIN book b ON b.id=l.book_id JOIN borrower r ON r.id=l.borrower_id
         WHERE ($1='' OR l.status=$1) AND ($2=-1 OR l.borrower_id=$2)
           AND ($3=0 OR (l.status='OPEN' AND l.due_at < $4))
         ORDER BY l.id DESC LIMIT $5 OFFSET $6",
        &[&st, &bid, &overdue_flag, &now, &limit, &offset],
    )?;
    Ok((rows.iter().map(map).collect(), total))
}
