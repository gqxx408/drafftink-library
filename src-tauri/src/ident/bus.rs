//! 事件总线：去重、分发与持久化边界（设计文档 §5.6）
//! 去重在总线层统一做（键 = (source, raw_code)），事件不落库，只有业务结果落库。

use crate::ident::adapter::AdapterContext;
use crate::ident::resolver::{resolve, ResolvedSubject};
use crate::ident::types::*;
use crate::loan::session::BorrowSession;
use crate::config::AppConfig;
use rusqlite::Connection;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::Emitter;

/// 总线持有的共享状态：DB 连接、会话、去重缓存
pub struct BusState {
    pub db: Mutex<Connection>,
    pub session: Mutex<BorrowSession>,
    dedupe: Mutex<HashMap<(ReaderKind, String), Instant>>,
    config: Mutex<AppConfig>,
}

impl BusState {
    pub fn new(db: Connection, config: AppConfig) -> Self {
        Self {
            db: Mutex::new(db),
            session: Mutex::new(BorrowSession::new()),
            dedupe: Mutex::new(HashMap::new()),
            config: Mutex::new(config),
        }
    }

    pub fn config(&self) -> AppConfig {
        self.config.lock().unwrap().clone()
    }

    pub fn set_config(&self, cfg: AppConfig) {
        *self.config.lock().unwrap() = cfg;
    }

    /// 更新内存配置并持久化到 app_config 表（单写者，命令线程调用）
    pub fn update_config(&self, cfg: AppConfig) -> crate::error::AppResult<()> {
        {
            let db = self.db.lock().map_err(|_| crate::error::AppError::DbBusy)?;
            crate::config::save(&db, &cfg)?;
        }
        *self.config.lock().unwrap() = cfg;
        Ok(())
    }

    /// 判定是否重复；重复返回 Err(IdentDuplicate)
    fn check_dedupe(&self, source: ReaderKind, code: &str, window_ms: u64) -> Result<(), ReaderError> {
        let mut map = self.dedupe.lock().unwrap();
        let now = Instant::now();
        // 清理过期键
        map.retain(|_, t| now.duration_since(*t) < Duration::from_millis(window_ms));
        let key = (source, code.to_string());
        if let Some(last) = map.get(&key) {
            if now.duration_since(*last) < Duration::from_millis(window_ms) {
                return Err(ReaderError::Publish("E_IDENT_DUPLICATE".into()));
            }
        }
        map.insert(key, now);
        Ok(())
    }
}

/// 生产环境的 EventSink：向前端发事件 + 同步投递领域层
pub struct TauriEventSink {
    pub app: tauri::AppHandle,
    pub state: Arc<BusState>,
}

impl EventSink for TauriEventSink {
    fn publish(&self, e: IdentificationEvent) -> Result<(), ReaderError> {
        let cfg = self.state.config();
        self.state.check_dedupe(
            e.source,
            &e.raw_code,
            cfg.reader.dedupe_window_ms,
        )?;

        // 1) 向前端发 UI 事件
        let _ = self.app.emit("ident://detected", &e);

        // 2) 同步投递领域层：resolve → session.push → emit session-updated
        let resolved = {
            let db = self.state.db.lock().map_err(|_| ReaderError::Publish("DB 锁中毒".into()))?;
            resolve(&db, &e.raw_code, e.code_type_hint)
                .map_err(|other| ReaderError::Publish(other.to_string()))?
        };

        let view = {
            let mut session = self.state.session
                .lock()
                .map_err(|_| ReaderError::Publish("会话锁中毒".into()))?;
            match resolved {
                ResolvedSubject::Book { book_id, title, raw_code, .. } => {
                    session.push_book(book_id, title, raw_code, &e.event_id)
                }
                ResolvedSubject::Borrower { borrower_id, name, raw_code, .. } => {
                    session.push_borrower(borrower_id, name, raw_code, &e.event_id)
                }
                ResolvedSubject::Unknown(_) => {
                    let v = session.mark_unknown(&e.event_id);
                    let _ = self.app.emit("loan://error", &serde_json::json!({
                        "code": "E_IDENT_UNKNOWN", "message": "未登记的卡或书"
                    }));
                    v
                }
            }
        };
        let _ = self.app.emit("loan://session-updated", &view);
        Ok(())
    }
}

/// 测试用 EventSink：只收集事件，不依赖 Tauri
pub struct CollectSink {
    pub events: Mutex<Vec<IdentificationEvent>>,
}

impl CollectSink {
    pub fn new() -> Self {
        Self { events: Mutex::new(vec![]) }
    }
}

impl Default for CollectSink {
    fn default() -> Self {
        Self::new()
    }
}

impl EventSink for CollectSink {
    fn publish(&self, event: IdentificationEvent) -> Result<(), ReaderError> {
        self.events.lock().unwrap().push(event);
        Ok(())
    }
}

/// 构造一个仅含 Mock + Keyboard 适配器的上下文（供设置页 probe 使用）
pub fn build_context(sink: Arc<dyn EventSink>, config: Arc<crate::ident::adapter::ReaderConfig>) -> AdapterContext {
    AdapterContext { sink, config }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_with_window(ms: u64) -> Arc<BusState> {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(include_str!("../../migrations/v1__init.sql")).unwrap();
        let mut cfg = AppConfig::default();
        cfg.reader.dedupe_window_ms = ms;
        Arc::new(BusState::new(c, cfg))
    }

    #[test]
    fn dedupe_suppresses_window() {
        let s = state_with_window(800);
        assert!(s.check_dedupe(ReaderKind::BarcodeKeyboard, "ABC123", 800).is_ok());
        let dup = s.check_dedupe(ReaderKind::BarcodeKeyboard, "ABC123", 800);
        assert!(dup.is_err());
        assert!(dup.unwrap_err().to_string().contains("E_IDENT_DUPLICATE"));
    }

    #[test]
    fn dedupe_allows_different_source() {
        let s = state_with_window(800);
        assert!(s.check_dedupe(ReaderKind::BarcodeKeyboard, "ABC123", 800).is_ok());
        assert!(s.check_dedupe(ReaderKind::Mock, "ABC123", 800).is_ok());
    }
}
