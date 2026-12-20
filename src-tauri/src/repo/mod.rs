//! 数据访问层：纯 SQL，参数绑定，不承载业务规则（设计文档 §3.2）
//! PostgreSQL 版：所有函数接受 `impl GenericClient`，同一份代码既能传 Client 也能传 Transaction。

pub mod audit;
pub mod book;
pub mod borrower;
pub mod identifier;
pub mod loan;

use chrono::Utc;

/// RFC3339 UTC 字符串，与 DDL 默认值格式一致
pub fn now_rfc3339() -> String {
    Utc::now().to_rfc3339()
}

/// DDL 中时间戳默认值表达式（UTC、毫秒、Z 结尾）
pub const NOW_EXPR: &str =
    "to_char(NOW() AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"')";
