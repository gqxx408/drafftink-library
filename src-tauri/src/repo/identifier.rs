use crate::error::{AppError, AppResult};
use postgres::GenericClient;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Identifier {
    pub id: i64,
    pub code: String,
    pub code_type: String,
    pub entity_type: String,
    pub entity_id: i64,
    pub is_primary: bool,
    pub enabled: bool,
}

/// 绑定一个码到实体（事务内由调用方校验实体存在）
pub fn bind<C: GenericClient + ?Sized>(
    conn: &mut C,
    code: &str,
    code_type: &str,
    entity_type: &str,
    entity_id: i64,
    is_primary: bool,
) -> AppResult<()> {
    let normalized = crate::ident::types::normalize(code);
    // NFC/条码共存：UNIQUE(code, code_type)；同一实体若已有主码则取消其主标记
    if is_primary {
        conn.execute(
            "UPDATE identifier SET is_primary=FALSE WHERE entity_type=$1 AND entity_id=$2 AND is_primary=TRUE",
            &[&entity_type, &entity_id],
        )?;
    }
    conn.execute(
        "INSERT INTO identifier (code,code_type,entity_type,entity_id,is_primary,enabled)
         VALUES ($1,$2,$3,$4,$5,TRUE)
         ON CONFLICT(code,code_type) DO UPDATE SET
           entity_type=excluded.entity_type, entity_id=excluded.entity_id,
           is_primary=excluded.is_primary, enabled=TRUE",
        &[&normalized, &code_type, &entity_type, &entity_id, &is_primary],
    )?;
    Ok(())
}

pub fn list_for_entity<C: GenericClient + ?Sized>(
    conn: &mut C,
    entity_type: &str,
    entity_id: i64,
) -> AppResult<Vec<Identifier>> {
    let rows = conn.query(
        "SELECT id,code,code_type,entity_type,entity_id,is_primary,enabled
         FROM identifier WHERE entity_type=$1 AND entity_id=$2 ORDER BY id",
        &[&entity_type, &entity_id],
    )?;
    Ok(rows.iter().map(|r| Identifier {
        id: r.get(0),
        code: r.get(1),
        code_type: r.get(2),
        entity_type: r.get(3),
        entity_id: r.get(4),
        is_primary: r.get(5),
        enabled: r.get(6),
    }).collect())
}

/// 校验实体存在（identifier 多态关联无外键，应用层在事务内保证）
pub fn ensure_entity_exists<C: GenericClient + ?Sized>(
    conn: &mut C,
    entity_type: &str,
    entity_id: i64,
) -> AppResult<()> {
    let table = match entity_type {
        "BOOK" => "book",
        "BORROWER" => "borrower",
        other => return Err(AppError::InvalidArg(format!("未知实体类型: {other}"))),
    };
    let sql = format!("SELECT 1 FROM {table} WHERE id=$1");
    let exists = conn.query_opt(&sql, &[&entity_id])?;
    match exists {
        Some(_) => Ok(()),
        None => Err(AppError::InvalidArg(format!("实体不存在: {entity_type}#{entity_id}"))),
    }
}

/// 换 NFC 批量导入绑定：CSV (uid, entity_type, entity_id)
pub fn import_nfc_bindings(
    conn: &mut postgres::Client,
    rows: &[(String, String, i64)],
) -> AppResult<(usize, Vec<String>)> {
    let mut tx = conn.transaction()?;
    let mut ok = 0usize;
    let mut errors = Vec::new();
    for (uid, etype, eid) in rows {
        match ensure_entity_exists(&mut tx, etype, *eid)
            .and_then(|_| bind(&mut tx, uid, "NFC_UID", etype, *eid, false))
        {
            Ok(()) => ok += 1,
            Err(e) => errors.push(format!("{uid}: {e}")),
        }
    }
    tx.commit()?;
    Ok((ok, errors))
}
