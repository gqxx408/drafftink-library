//! Mock 适配器：测试 / 演示注入（设计文档 §5.4 / §12）

use crate::ident::adapter::{AdapterContext, ReaderAdapter, ReaderHealth};
use crate::ident::types::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct MockAdapter {
    running: AtomicBool,
}

impl MockAdapter {
    pub fn new() -> Self {
        Self { running: AtomicBool::new(true) }
    }

    pub fn inject(&self, ctx: &AdapterContext, raw: &str, code_type: Option<CodeType>) -> Result<(), ReaderError> {
        let code = normalize(raw);
        if code.is_empty() {
            return Err(ReaderError::Read("空码".into()));
        }
        ctx.sink.publish(IdentificationEvent {
            event_id: uuid::Uuid::new_v4().to_string(),
            source: ReaderKind::Mock,
            reader_id: "mock-reader".into(),
            raw_code: code,
            code_type_hint: code_type,
            target_hint: None,
            captured_at: chrono::Utc::now().to_rfc3339(),
            confidence: None,
        })
    }
}

impl Default for MockAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl ReaderAdapter for MockAdapter {
    fn kind(&self) -> ReaderKind {
        ReaderKind::Mock
    }
    fn capabilities(&self) -> ReaderCapabilities {
        ReaderCapabilities {
            push_only: true,
            needs_focus: false,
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
            device: Some("mock-reader".into()),
            detail: None,
        })
    }
}
