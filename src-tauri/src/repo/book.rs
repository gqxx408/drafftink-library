use crate::error::{AppError, AppResult};
use crate::repo::NOW_EXPR;
use postgres::GenericClient;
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

fn map(r: &postgres::Row) -> Book {
    Book {
        id: r.get(0),
        isbn: r.get(1),
        title: r.get(2),
        author: r.get(3),
        publisher: r.get(4),
        category: r.get(5),
        status: r.get(6),
        created_at: r.get(7),
        updated_at: r.get(8),
    }
}

pub fn get<C: GenericClient + ?Sized>(conn: &mut C, id: i64) -> AppResult<Book> {
    conn.query_opt(
        "SELECT id,isbn,title,author,publisher,category,status,created_at,updated_at
         FROM book WHERE id = $1",
        &[&id],
    )?
    .map(|r| map(&r))
    .ok_or_else(|| AppError::Db("图书不存在".into()))
}

pub fn set_status<C: GenericClient + ?Sized>(conn: &mut C, id: i64, status: &str) -> AppResult<()> {
    let sql = format!("UPDATE book SET status=$1, updated_at={NOW_EXPR} WHERE id=$2");
    conn.execute(&sql, &[&status, &id])?;
    Ok(())
}

pub fn upsert<C: GenericClient + ?Sized>(conn: &mut C, input: &BookInput) -> AppResult<i64> {
    let status = input.status.clone().unwrap_or_else(|| "AVAILABLE".into());
    match input.id {
        Some(id) => {
            let sql = format!(
                "UPDATE book SET isbn=$1,title=$2,author=$3,publisher=$4,category=$5,status=$6,
                 updated_at={NOW_EXPR} WHERE id=$7"
            );
            conn.execute(
                &sql,
                &[&input.isbn, &input.title, &input.author, &input.publisher,
                  &input.category, &status, &id],
            )?;
            Ok(id)
        }
        None => {
            let row = conn.query_one(
                "INSERT INTO book (isbn,title,author,publisher,category,status)
                 VALUES ($1,$2,$3,$4,$5,$6) RETURNING id",
                &[&input.isbn, &input.title, &input.author, &input.publisher,
                  &input.category, &status],
            )?;
            Ok(row.get(0))
        }
    }
}

pub fn list<C: GenericClient + ?Sized>(
    conn: &mut C,
    keyword: Option<&str>,
    status: Option<&str>,
    limit: i64,
    offset: i64,
) -> AppResult<(Vec<Book>, i64)> {
    let kw = keyword.map(|s| format!("%{s}%")).unwrap_or_else(|| "%".into());
    let st = status.map(|s| s.to_string()).unwrap_or_default();
    let empty = String::new();
    let total: i64 = conn.query_one(
        "SELECT COUNT(*) FROM book WHERE ($1='' OR title LIKE $2 OR isbn LIKE $2 OR author LIKE $2)
         AND ($3='' OR status=$3)",
        &[&empty, &kw, &st],
    )?.get(0);
    let rows = conn.query(
        "SELECT id,isbn,title,author,publisher,category,status,created_at,updated_at
         FROM book WHERE ($1='' OR title LIKE $2 OR isbn LIKE $2 OR author LIKE $2)
         AND ($3='' OR status=$3)
         ORDER BY id DESC LIMIT $4 OFFSET $5",
        &[&empty, &kw, &st, &limit, &offset],
    )?;
    Ok((rows.iter().map(map).collect(), total))
}
