//! 摄像头扫码适配器占位（M2，feature `barcode-camera`）
//! 设计文档 §4.3：依赖 nokhwa + zxing-cpp；本期 M0/M1 不启用，
//! 接口已由 ReaderAdapter trait 固定，后续实现只需填充本文件，业务层零改动。

use crate::ident::adapter::{AdapterContext, ReaderAdapter, ReaderHealth};
use crate::ident::types::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct BarcodeCameraAdapter {
    running: AtomicBool,
}

impl BarcodeCameraAdapter {
    pub fn new() -> Self {
        Self { running: AtomicBool::new(false) }
    }
}

impl Default for BarcodeCameraAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl ReaderAdapter for BarcodeCameraAdapter {
    fn kind(&self) -> ReaderKind {
        ReaderKind::BarcodeCamera
    }

    fn capabilities(&self) -> ReaderCapabilities {
        ReaderCapabilities {
            push_only: true,
            needs_focus: false,
            supports_batch: false,
            requires_device: true,
        }
    }

    fn start(&self, _ctx: AdapterContext) -> Result<(), ReaderError> {
        Err(ReaderError::NotReady(
            "摄像头扫码适配器尚未实现（M2 里程碑）".into(),
        ))
    }

    fn stop(&self) -> Result<(), ReaderError> {
        self.running.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn probe(&self) -> Result<ReaderHealth, ReaderError> {
        Ok(ReaderHealth {
            kind: self.kind(),
            running: self.running.load(Ordering::SeqCst),
            device: None,
            detail: Some("未实现（M2）".into()),
        })
    }
}
