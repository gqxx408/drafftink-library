use crate::error::{AppError, AppResult};
use postgres::GenericClient;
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

fn map(r: &postgres::Row) -> Borrower {
    Borrower {
        id: r.get(0),
        name: r.get(1),
        class_name: r.get(2),
        grade: r.get(3),
        status: r.get(4),
        max_quota: r.get(5),
        created_at: r.get(6),
    }
}

pub fn get<C: GenericClient + ?Sized>(conn: &mut C, id: i64) -> AppResult<Borrower> {
    conn.query_opt(
        "SELECT id,name,class_name,grade,status,max_quota,created_at FROM borrower WHERE id=$1",
        &[&id],
    )?
    .map(|r| map(&r))
    .ok_or_else(|| AppError::Db("读者不存在".into()))
}

pub fn upsert<C: GenericClient + ?Sized>(conn: &mut C, input: &BorrowerInput) -> AppResult<i64> {
    let status = input.status.clone().unwrap_or_else(|| "ACTIVE".into());
    let quota = input.max_quota.unwrap_or(3);
    match input.id {
        Some(id) => {
            conn.execute(
                "UPDATE borrower SET name=$1,class_name=$2,grade=$3,status=$4,max_quota=$5 WHERE id=$6",
                &[&input.name, &input.class_name, &input.grade, &status, &quota, &id],
            )?;
            Ok(id)
        }
        None => {
            let row = conn.query_one(
                "INSERT INTO borrower (name,class_name,grade,status,max_quota)
                 VALUES ($1,$2,$3,$4,$5) RETURNING id",
                &[&input.name, &input.class_name, &input.grade, &status, &quota],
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
) -> AppResult<(Vec<Borrower>, i64)> {
    let kw = keyword.map(|s| format!("%{s}%")).unwrap_or_else(|| "%".into());
    let st = status.map(|s| s.to_string()).unwrap_or_default();
    let empty = String::new();
    let total: i64 = conn.query_one(
        "SELECT COUNT(*) FROM borrower WHERE ($1='' OR name LIKE $2 OR class_name LIKE $2)
         AND ($3='' OR status=$3)",
        &[&empty, &kw, &st],
    )?.get(0);
    let rows = conn.query(
        "SELECT id,name,class_name,grade,status,max_quota,created_at FROM borrower
         WHERE ($1='' OR name LIKE $2 OR class_name LIKE $2) AND ($3='' OR status=$3)
         ORDER BY id DESC LIMIT $4 OFFSET $5",
        &[&empty, &kw, &st, &limit, &offset],
    )?;
    Ok((rows.iter().map(map).collect(), total))
}
