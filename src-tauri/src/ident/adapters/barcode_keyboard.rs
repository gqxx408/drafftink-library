//! USB 扫码枪键盘楔适配器（设计文档 §5.4）
//! 无硬件线程；前端做字符间隔阈值判别后通过 submit_scan 注入整串字符。

use crate::ident::adapter::{AdapterContext, ReaderAdapter, ReaderHealth};
use crate::ident::types::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct BarcodeKeyboardAdapter {
    running: AtomicBool,
}

impl BarcodeKeyboardAdapter {
    pub fn new() -> Self {
        Self { running: AtomicBool::new(false) }
    }

    /// 命令层调用：把前端捕获的一串字符转成标准事件并投递
    pub fn ingest(&self, ctx: &AdapterContext, raw: &str) -> Result<(), ReaderError> {
        let code = normalize(raw);
        if code.len() < ctx.config.min_code_len {
            return Err(ReaderError::Read("码长不足，疑似手工输入".into()));
        }
        ctx.sink.publish(IdentificationEvent {
            event_id: uuid::Uuid::new_v4().to_string(),
            source: self.kind(),
            reader_id: "keyboard-wedge".into(),
            raw_code: code,
            code_type_hint: Some(CodeType::Barcode),
            target_hint: None, // 关键：不猜是书还是卡
            captured_at: chrono::Utc::now().to_rfc3339(),
            confidence: None,
        })
    }
}

impl Default for BarcodeKeyboardAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl ReaderAdapter for BarcodeKeyboardAdapter {
    fn kind(&self) -> ReaderKind {
        ReaderKind::BarcodeKeyboard
    }

    fn capabilities(&self) -> ReaderCapabilities {
        ReaderCapabilities {
            push_only: true,
            needs_focus: true,
            supports_batch: false,
            requires_device: false,
        }
    }

    fn start(&self, _ctx: AdapterContext) -> Result<(), ReaderError> {
        self.running.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn stop(&self) -> Result<(), ReaderError> {
        self.running.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn probe(&self) -> Result<ReaderHealth, ReaderError> {
        Ok(ReaderHealth {
            kind: self.kind(),
            running: self.running.load(Ordering::SeqCst),
            device: Some("keyboard-wedge".into()),
            detail: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct CollectSink {
        events: Mutex<Vec<IdentificationEvent>>,
    }
    impl EventSink for CollectSink {
        fn publish(&self, e: IdentificationEvent) -> Result<(), ReaderError> {
            self.events.lock().unwrap().push(e);
            Ok(())
        }
    }

    fn ctx(sink: Arc<dyn EventSink>) -> AdapterContext {
        AdapterContext { sink, config: Arc::new(crate::ident::adapter::ReaderConfig::default()) }
    }

    #[test]
    fn ingest_normalizes_and_does_not_guess_target() {
        let sink = Arc::new(CollectSink { events: Mutex::new(vec![]) });
        let a = BarcodeKeyboardAdapter::new();
        let c = ctx(sink.clone());
        a.ingest(&c, " abc123 ").unwrap();
        let events = sink.events.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].raw_code, "ABC123");
        assert_eq!(events[0].target_hint, None);
        assert_eq!(events[0].source, ReaderKind::BarcodeKeyboard);
    }

    #[test]
    fn ingest_rejects_short_code() {
        let sink = Arc::new(CollectSink { events: Mutex::new(vec![]) });
        let a = BarcodeKeyboardAdapter::new();
        let c = ctx(sink.clone());
        assert!(a.ingest(&c, "123").is_err());
        assert!(sink.events.lock().unwrap().is_empty());
    }
}
