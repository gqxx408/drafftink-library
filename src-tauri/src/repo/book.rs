use crate::error::{AppError, AppResult};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub id: i64,
    pub isbn: Option<String>,
    pub title: String,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub category: Option<String>,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookInput {
    pub id: Option<i64>,
    pub isbn: Option<String>,
    pub title: String,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub category: Option<String>,
    pub status: Option<String>,
}

pub fn get(conn: &Connection, id: i64) -> AppResult<Book> {
    conn.query_row(
        "SELECT id,isbn,title,author,publisher,category,status,created_at,updated_at
         FROM book WHERE id = ?1",
        [id],
        |r| Ok(Book {
            id: r.get(0)?,
            isbn: r.get(1)?,
            title: r.get(2)?,
            author: r.get(3)?,
            publisher: r.get(4)?,
            category: r.get(5)?,
            status: r.get(6)?,
            created_at: r.get(7)?,
            updated_at: r.get(8)?,
        }),
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => AppError::Db("图书不存在".into()),
        other => other.into(),
    })
}

pub fn set_status(conn: &Connection, id: i64, status: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE book SET status = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?2",
        params![status, id],
    )?;
    Ok(())
}

pub fn upsert(conn: &Connection, input: &BookInput) -> AppResult<i64> {
    let status = input.status.clone().unwrap_or_else(|| "AVAILABLE".into());
    match input.id {
        Some(id) => {
            conn.execute(
                "UPDATE book SET isbn=?1,title=?2,author=?3,publisher=?4,category=?5,status=?6,
                 updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?7",
                params![input.isbn, input.title, input.author, input.publisher, input.category, status, id],
            )?;
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO book (isbn,title,author,publisher,category,status) VALUES (?1,?2,?3,?4,?5,?6)",
                params![input.isbn, input.title, input.author, input.publisher, input.category, status],
            )?;
            Ok(conn.last_insert_rowid())
        }
    }
}

pub fn list(
    conn: &Connection,
    keyword: Option<&str>,
    status: Option<&str>,
    limit: i64,
    offset: i64,
) -> AppResult<(Vec<Book>, i64)> {
    let kw = keyword.map(|s| format!("%{s}%")).unwrap_or_else(|| "%".into());
    let st = status.map(|s| s.to_string()).unwrap_or_default();
    let total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM book WHERE (?1='' OR title LIKE ?2 OR isbn LIKE ?2 OR author LIKE ?2)
         AND (?3='' OR status=?3)",
        params!["", kw, st],
        |r| r.get(0),
    )?;
    let mut stmt = conn.prepare(
        "SELECT id,isbn,title,author,publisher,category,status,created_at,updated_at
         FROM book WHERE (?1='' OR title LIKE ?2 OR isbn LIKE ?2 OR author LIKE ?2)
         AND (?3='' OR status=?3)
         ORDER BY id DESC LIMIT ?4 OFFSET ?5",
    )?;
    let rows = stmt.query_map(params!["", kw, st, limit, offset], |r| Ok(Book {
        id: r.get(0)?,
        isbn: r.get(1)?,
        title: r.get(2)?,
        author: r.get(3)?,
        publisher: r.get(4)?,
        category: r.get(5)?,
        status: r.get(6)?,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
    }))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok((out, total))
}
