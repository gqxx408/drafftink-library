//! 统一错误类型与稳定错误码（设计文档 §7.6 / §5 约束）
//! 错误码稳定，前端按 code 分支；message 为用户可读中文，且不得包含密钥/完整卡号（§6）

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    // ── 识别域 ──
    #[error("空码或码长不足")]
    IdentEmpty,
    #[error("未登记的卡或书")]
    IdentUnknown,
    #[error("重复的识别事件")]
    IdentDuplicate,

    // ── 会话域 ──
    #[error("借书卡与图书尚未就位")]
    SessionIncomplete,
    #[error("会话不存在或已过期")]
    SessionExpired,

    // ── 业务域 ──
    #[error("读者状态异常（停用或已毕业）")]
    BorrowerInactive,
    #[error("超出可借册数（上限 {limit}）")]
    QuotaExceeded { limit: i64 },
    #[error("图书不可借阅（已借出 / 维修 / 遗失）")]
    BookNotAvailable,
    #[error("存在逾期未还记录")]
    OverdueBlocked,
    #[error("无在借记录")]
    LoanNotFound,
    #[error("续借次数已用尽")]
    RenewLimit,

    // ── 设备域 ──
    #[error("读卡器 / 适配器未就绪")]
    ReaderNotReady,
    #[error("{0}")]
    Reader(String),

    // ── 数据库域 ──
    #[error("数据库忙，请重试")]
    DbBusy,
    #[error("数据库约束冲突")]
    DbConstraint,
    #[error("数据库错误：{0}")]
    Db(String),

    // ── 配置 / 文件域 ──
    #[error("配置错误：{0}")]
    Config(String),
    #[error("文件操作失败：{0}")]
    Io(String),
    #[error("参数错误：{0}")]
    InvalidArg(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::IdentEmpty => "E_IDENT_EMPTY",
            AppError::IdentUnknown => "E_IDENT_UNKNOWN",
            AppError::IdentDuplicate => "E_IDENT_DUPLICATE",
            AppError::SessionIncomplete => "E_SESSION_INCOMPLETE",
            AppError::SessionExpired => "E_SESSION_EXPIRED",
            AppError::BorrowerInactive => "E_BORROWER_INACTIVE",
            AppError::QuotaExceeded { .. } => "E_QUOTA_EXCEEDED",
            AppError::BookNotAvailable => "E_BOOK_NOT_AVAILABLE",
            AppError::OverdueBlocked => "E_OVERDUE_BLOCKED",
            AppError::LoanNotFound => "E_LOAN_NOT_FOUND",
            AppError::RenewLimit => "E_RENEW_LIMIT",
            AppError::ReaderNotReady => "E_READER_NOT_READY",
            AppError::Reader(_) => "E_READER_ERROR",
            AppError::DbBusy => "E_DB_BUSY",
            AppError::DbConstraint => "E_DB_CONSTRAINT",
            AppError::Db(_) => "E_DB_ERROR",
            AppError::Config(_) => "E_CONFIG",
            AppError::Io(_) => "E_IO",
            AppError::InvalidArg(_) => "E_INVALID_ARG",
        }
    }

    pub fn kind(&self) -> &'static str {
        match self.code().split('_').nth(1).unwrap_or("COMMON") {
            "IDENT" => "ident",
            "SESSION" => "session",
            "BORROWER" | "QUOTA" | "BOOK" | "OVERDUE" | "LOAN" | "RENEW" => "loan",
            "READER" => "reader",
            "DB" => "db",
            _ => "common",
        }
    }
}

/// 手工实现 Serialize，产出 { code, message, kind, detail? }
/// 使命令层可直接 `?` 返回 Result<_, AppError>，Tauri 序列化为结构化对象。
impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut s = serializer.serialize_struct("AppError", 4)?;
        s.serialize_field("code", self.code())?;
        s.serialize_field("message", &self.to_string())?;
        s.serialize_field("kind", self.kind())?;
        let detail: Option<String> = match self {
            AppError::QuotaExceeded { limit } => Some(serde_json::json!({ "limit": limit }).to_string()),
            AppError::Reader(m)
            | AppError::Db(m)
            | AppError::Config(m)
            | AppError::Io(m)
            | AppError::InvalidArg(m) => Some(m.clone()),
            _ => None,
        };
        s.serialize_field("detail", &detail)?;
        s.end()
    }
}

impl From<postgres::Error> for AppError {
    fn from(e: postgres::Error) -> Self {
        if let Some(code) = e.code() {
            use postgres::error::SqlState;
            match *code {
                // 序列化失败 / 锁冲突
                SqlState::T_R_SERIALIZATION_FAILURE
                | SqlState::LOCK_NOT_AVAILABLE => return AppError::DbBusy,
                // 唯一约束 / 外键 / 检查约束 / 非空
                SqlState::UNIQUE_VIOLATION
                | SqlState::FOREIGN_KEY_VIOLATION
                | SqlState::CHECK_VIOLATION
                | SqlState::NOT_NULL_VIOLATION => return AppError::DbConstraint,
                _ => {}
            }
        }
        AppError::Db(e.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
