use crate::error::{AppError, AppResult};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Borrower {
    pub id: i64,
    pub name: String,
    pub class_name: Option<String>,
    pub grade: Option<String>,
    pub status: String,
    pub max_quota: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BorrowerInput {
    pub id: Option<i64>,
    pub name: String,
    pub class_name: Option<String>,
    pub grade: Option<String>,
    pub status: Option<String>,
    pub max_quota: Option<i64>,
}

pub fn get(conn: &Connection, id: i64) -> AppResult<Borrower> {
    conn.query_row(
        "SELECT id,name,class_name,grade,status,max_quota,created_at FROM borrower WHERE id=?1",
        [id],
        |r| Ok(Borrower {
            id: r.get(0)?,
            name: r.get(1)?,
            class_name: r.get(2)?,
            grade: r.get(3)?,
            status: r.get(4)?,
            max_quota: r.get(5)?,
            created_at: r.get(6)?,
        }),
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => AppError::Db("读者不存在".into()),
        other => other.into(),
    })
}

pub fn upsert(conn: &Connection, input: &BorrowerInput) -> AppResult<i64> {
    let status = input.status.clone().unwrap_or_else(|| "ACTIVE".into());
    let quota = input.max_quota.unwrap_or(3);
    match input.id {
        Some(id) => {
            conn.execute(
                "UPDATE borrower SET name=?1,class_name=?2,grade=?3,status=?4,max_quota=?5 WHERE id=?6",
                params![input.name, input.class_name, input.grade, status, quota, id],
            )?;
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO borrower (name,class_name,grade,status,max_quota) VALUES (?1,?2,?3,?4,?5)",
                params![input.name, input.class_name, input.grade, status, quota],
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
) -> AppResult<(Vec<Borrower>, i64)> {
    let kw = keyword.map(|s| format!("%{s}%")).unwrap_or_else(|| "%".into());
    let st = status.map(|s| s.to_string()).unwrap_or_default();
    let total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM borrower WHERE (?1='' OR name LIKE ?2 OR class_name LIKE ?2)
         AND (?3='' OR status=?3)",
        params!["", kw, st],
        |r| r.get(0),
    )?;
    let mut stmt = conn.prepare(
        "SELECT id,name,class_name,grade,status,max_quota,created_at FROM borrower
         WHERE (?1='' OR name LIKE ?2 OR class_name LIKE ?2) AND (?3='' OR status=?3)
         ORDER BY id DESC LIMIT ?4 OFFSET ?5",
    )?;
    let rows = stmt.query_map(params!["", kw, st, limit, offset], |r| Ok(Borrower {
        id: r.get(0)?,
        name: r.get(1)?,
        class_name: r.get(2)?,
        grade: r.get(3)?,
        status: r.get(4)?,
        max_quota: r.get(5)?,
        created_at: r.get(6)?,
    }))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok((out, total))
}
