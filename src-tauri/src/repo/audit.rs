use crate::error::AppResult;
use postgres::GenericClient;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditLog {
    pub id: i64,
    pub action: String,
    pub entity_type: Option<String>,
    pub entity_id: Option<i64>,
    pub payload_json: Option<String>,
    pub created_at: String,
}

/// 追加审计日志（设计文档 §10.2：不打印完整姓名与卡号，仅记实体 ID）
pub fn append<C: GenericClient + ?Sized>(
    conn: &mut C,
    action: &str,
    entity_type: Option<&str>,
    entity_id: Option<i64>,
    payload: &serde_json::Value,
) -> AppResult<()> {
    let payload_s = payload.to_string();
    conn.execute(
        "INSERT INTO audit_log (action,entity_type,entity_id,payload_json) VALUES ($1,$2,$3,$4)",
        &[&action, &entity_type, &entity_id, &payload_s],
    )?;
    Ok(())
}

pub fn list<C: GenericClient + ?Sized>(conn: &mut C, limit: i64) -> AppResult<Vec<AuditLog>> {
    let rows = conn.query(
        "SELECT id,action,entity_type,entity_id,payload_json,created_at
         FROM audit_log ORDER BY id DESC LIMIT $1",
        &[&limit],
    )?;
    Ok(rows.iter().map(|r| AuditLog {
        id: r.get(0),
        action: r.get(1),
        entity_type: r.get(2),
        entity_id: r.get(3),
        payload_json: r.get(4),
        created_at: r.get(5),
    }).collect())
}
