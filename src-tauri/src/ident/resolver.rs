//! 码 → 实体解析：条码与 NFC 共存的桥梁（设计文档 §5.7）
//! 换 NFC 时唯一需要补的是 identifier 表数据，而不是改代码。

use crate::error::{AppError, AppResult};
use crate::ident::types::{CodeType, EntityType};
use rusqlite::Connection;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ResolvedSubject {
    Book {
        book_id: i64,
        title: String,
        raw_code: String,
        code_type: String,
    },
    Borrower {
        borrower_id: i64,
        name: String,
        raw_code: String,
        code_type: String,
    },
    Unknown(String),
}

impl ResolvedSubject {
    pub fn entity_type(&self) -> Option<EntityType> {
        match self {
            ResolvedSubject::Book { .. } => Some(EntityType::Book),
            ResolvedSubject::Borrower { .. } => Some(EntityType::Borrower),
            ResolvedSubject::Unknown(_) => None,
        }
    }
}

/// 按归一化后的 raw code 查 identifier 表，命中后联表取展示信息。
/// code_type 可选：给定则限定类型（用于 NFC UID 与条码重名时区分），None 表示任意类型。
pub fn resolve(conn: &Connection, raw: &str, code_type: Option<CodeType>) -> AppResult<ResolvedSubject> {
    let normalized = crate::ident::types::normalize(raw);

    let found: Result<(String, i64, String), rusqlite::Error> = match code_type {
        Some(ct) => conn.query_row(
            "SELECT entity_type, entity_id, code_type FROM identifier
             WHERE code = ?1 AND code_type = ?2 AND enabled = 1
             ORDER BY is_primary DESC LIMIT 1",
            rusqlite::params![normalized, ct.as_str()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ),
        None => conn.query_row(
            "SELECT entity_type, entity_id, code_type FROM identifier
             WHERE code = ?1 AND enabled = 1
             ORDER BY is_primary DESC LIMIT 1",
            [normalized.as_str()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ),
    };
    let (entity_type, entity_id, ctype) = match found {
        Ok(v) => v,
        // 未命中不是错误，而是返回 Unknown（设计文档 §5.7）
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Ok(ResolvedSubject::Unknown(normalized))
        }
        Err(other) => return Err(other.into()),
    };

    match entity_type.as_str() {
        "BOOK" => {
            let title: String = conn.query_row(
                "SELECT title FROM book WHERE id = ?1",
                [entity_id],
                |row| row.get(0),
            )?;
            Ok(ResolvedSubject::Book {
                book_id: entity_id,
                title,
                raw_code: normalized,
                code_type: ctype,
            })
        }
        "BORROWER" => {
            let name: String = conn.query_row(
                "SELECT name FROM borrower WHERE id = ?1",
                [entity_id],
                |row| row.get(0),
            )?;
            Ok(ResolvedSubject::Borrower {
                borrower_id: entity_id,
                name,
                raw_code: normalized,
                code_type: ctype,
            })
        }
        _ => Err(AppError::Db(format!("未知 entity_type: {entity_type}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppResult;

    fn mem_conn() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(include_str!("../../migrations/v1__init.sql")).unwrap();
        c
    }

    fn seed(c: &Connection) -> AppResult<()> {
        c.execute("INSERT INTO book (id,title) VALUES (1,'三体')", [])?;
        c.execute("INSERT INTO borrower (id,name) VALUES (1,'张三')", [])?;
        c.execute(
            "INSERT INTO identifier (code,code_type,entity_type,entity_id,is_primary) VALUES
             ('690123456789','BARCODE','BOOK',1,1),
             ('04A61EC0FE','NFC_UID','BOOK',1,0),
             ('S00001','BARCODE','BORROWER',1,1)",
            [],
        )?;
        Ok(())
    }

    #[test]
    fn resolve_barcode_and_nfc_to_same_book() {
        let c = mem_conn();
        seed(&c).unwrap();
        match resolve(&c, " 690123456789 ", None).unwrap() {
            ResolvedSubject::Book { book_id, code_type, .. } => {
                assert_eq!(book_id, 1);
                assert_eq!(code_type, "BARCODE");
            }
            _ => panic!("应为 BOOK"),
        }
        match resolve(&c, "04a61ec0fe", Some(CodeType::NfcUid)).unwrap() {
            ResolvedSubject::Book { book_id, code_type, .. } => {
                assert_eq!(book_id, 1);
                assert_eq!(code_type, "NFC_UID");
            }
            _ => panic!("应为 BOOK"),
        }
    }

    #[test]
    fn resolve_unknown_code() {
        let c = mem_conn();
        seed(&c).unwrap();
        match resolve(&c, "NOTBOUND", None).unwrap() {
            ResolvedSubject::Unknown(code) => assert_eq!(code, "NOTBOUND"),
            _ => panic!("应为 Unknown"),
        }
    }

    #[test]
    fn resolve_respects_code_type() {
        let c = mem_conn();
        seed(&c).unwrap();
        assert!(matches!(
            resolve(&c, "690123456789", Some(CodeType::NfcUid)).unwrap(),
            ResolvedSubject::Unknown(_)
        ));
    }
}
