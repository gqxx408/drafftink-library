//! 数据访问层：纯 SQL，参数绑定，不承载业务规则（设计文档 §3.2）

pub mod audit;
pub mod book;
pub mod borrower;
pub mod identifier;
pub mod loan;

pub fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339()
}
