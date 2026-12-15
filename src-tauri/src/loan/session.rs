//! 借阅会话状态机（设计文档 §7.1 / §7.2）
//! 自适应顺序：由 CodeResolver 给出的 EntityType 决定槽位，支持先书后卡、换卡、换书。

use crate::error::{AppError, AppResult};
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;

const SESSION_TTL_SECS: i64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionPhase {
    Idle,
    CardReady,
    BookReady,
    BothReady,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BorrowerBrief {
    pub id: i64,
    pub name: String,
    pub raw_code: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookBrief {
    pub id: i64,
    pub title: String,
    pub raw_code: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub phase: SessionPhase,
    pub borrower: Option<BorrowerSlotView>,
    pub book: Option<BookSlotView>,
    pub hint: String,
    pub last_event_id: Option<String>,
    pub expires_at: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BorrowerSlotView {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookSlotView {
    pub id: i64,
    pub title: String,
}

#[derive(Debug, Clone, Default)]
pub struct BorrowSession {
    borrower: Option<BorrowerBrief>,
    book: Option<BookBrief>,
    last_event_id: Option<String>,
    expires_at: Option<DateTime<Utc>>,
    error: Option<String>,
}

impl BorrowSession {
    pub fn new() -> Self {
        Self::default()
    }

    fn phase(&self) -> SessionPhase {
        match (self.borrower.is_some(), self.book.is_some()) {
            (true, true) => SessionPhase::BothReady,
            (true, false) => SessionPhase::CardReady,
            (false, true) => SessionPhase::BookReady,
            (false, false) => SessionPhase::Idle,
        }
    }

    /// 若会话已过期，复位为空（防止误提交）
    fn ensure_fresh(&mut self) {
        if let Some(exp) = self.expires_at {
            if Utc::now() > exp {
                self.reset();
            }
        }
    }

    fn touch(&mut self, event_id: &str) {
        self.last_event_id = Some(event_id.to_string());
        self.expires_at = Some(Utc::now() + Duration::seconds(SESSION_TTL_SECS));
        self.error = None;
    }

    pub fn push_borrower(
        &mut self,
        id: i64,
        name: String,
        raw_code: String,
        event_id: &str,
    ) -> SessionView {
        self.ensure_fresh();
        self.borrower = Some(BorrowerBrief { id, name, raw_code });
        self.touch(event_id);
        self.snapshot()
    }

    pub fn push_book(
        &mut self,
        id: i64,
        title: String,
        raw_code: String,
        event_id: &str,
    ) -> SessionView {
        self.ensure_fresh();
        self.book = Some(BookBrief { id, title, raw_code });
        self.touch(event_id);
        self.snapshot()
    }

    pub fn mark_unknown(&mut self, event_id: &str) -> SessionView {
        self.touch(event_id);
        self.error = Some("E_IDENT_UNKNOWN".into());
        self.snapshot()
    }

    pub fn reset(&mut self) {
        self.borrower = None;
        self.book = None;
        self.last_event_id = None;
        self.expires_at = None;
        self.error = None;
    }

    pub fn snapshot(&self) -> SessionView {
        let phase = self.phase();
        let hint = match phase {
            SessionPhase::Idle => "请扫描借书卡或图书".to_string(),
            SessionPhase::CardReady => "已识别读者，请扫描图书".to_string(),
            SessionPhase::BookReady => "已识别图书，请扫描借书卡".to_string(),
            SessionPhase::BothReady => "卡与书均已就位，可确认借阅".to_string(),
        };
        SessionView {
            phase,
            borrower: self.borrower.as_ref().map(|b| BorrowerSlotView {
                id: b.id,
                name: b.name.clone(),
            }),
            book: self.book.as_ref().map(|b| BookSlotView {
                id: b.id,
                title: b.title.clone(),
            }),
            hint,
            last_event_id: self.last_event_id.clone(),
            expires_at: self.expires_at.map(|t| t.to_rfc3339()),
            error: self.error.clone(),
        }
    }

    /// 取借书所需的双方槽位（事务层用），未齐返回 E_SESSION_INCOMPLETE
    pub fn require_both(&self) -> AppResult<(&BookBrief, &BorrowerBrief)> {
        match (&self.book, &self.borrower) {
            (Some(b), Some(r)) => Ok((b, r)),
            _ => Err(AppError::SessionIncomplete),
        }
    }

    pub fn book_brief(&self) -> Option<&BookBrief> {
        self.book.as_ref()
    }

    pub fn borrower_brief(&self) -> Option<&BorrowerBrief> {
        self.borrower.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_order_book_first() {
        let mut s = BorrowSession::new();
        assert_eq!(s.push_book(1, "三体".into(), "B1".into(), "e1").phase, SessionPhase::BookReady);
        assert_eq!(s.push_borrower(1, "张三".into(), "C1".into(), "e2").phase, SessionPhase::BothReady);
        assert!(s.require_both().is_ok());
    }

    #[test]
    fn adaptive_order_card_first() {
        let mut s = BorrowSession::new();
        assert_eq!(s.push_borrower(1, "张三".into(), "C1".into(), "e1").phase, SessionPhase::CardReady);
        assert_eq!(s.push_book(1, "三体".into(), "B1".into(), "e2").phase, SessionPhase::BothReady);
    }

    #[test]
    fn replacing_slot_keeps_other() {
        let mut s = BorrowSession::new();
        s.push_borrower(1, "张三".into(), "C1".into(), "e1");
        s.push_book(1, "三体".into(), "B1".into(), "e2");
        s.push_book(2, "球状闪电".into(), "B2".into(), "e3");
        let (book, borrower) = s.require_both().unwrap();
        assert_eq!(book.id, 2);
        assert_eq!(borrower.id, 1);
    }

    #[test]
    fn incomplete_returns_error() {
        let s = BorrowSession::new();
        assert!(matches!(s.require_both(), Err(AppError::SessionIncomplete)));
    }

    #[test]
    fn reset_clears_everything() {
        let mut s = BorrowSession::new();
        s.push_book(1, "三体".into(), "B1".into(), "e1");
        s.reset();
        assert_eq!(s.snapshot().phase, SessionPhase::Idle);
        assert!(s.snapshot().book.is_none());
    }
}
