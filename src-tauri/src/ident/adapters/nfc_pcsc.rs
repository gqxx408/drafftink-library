//! NFC PC/SC 适配器（M4，设计文档 §11）
//! 未启用 `nfc` feature 时本模块不编译；业务层零改动。
//! UID 读取：APDU FF CA 00 00 00 → 响应去掉尾部状态字 90 00 → 大写十六进制。

use crate::ident::adapter::{AdapterContext, ReaderAdapter, ReaderHealth};
use crate::ident::types::*;
use pcsc::{Protocols, Scope, ShareMode};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

pub struct NfcPcscAdapter {
    stop_flag: Arc<AtomicBool>,
    handle: std::sync::Mutex<Option<JoinHandle<()>>>,
    device: std::sync::Mutex<Option<String>>,
}

impl NfcPcscAdapter {
    pub fn new() -> Self {
        Self {
            stop_flag: Arc::new(AtomicBool::new(false)),
            handle: std::sync::Mutex::new(None),
            device: std::sync::Mutex::new(None),
        }
    }
}

impl Default for NfcPcscAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl ReaderAdapter for NfcPcscAdapter {
    fn kind(&self) -> ReaderKind {
        ReaderKind::NfcPcsc
    }

    fn capabilities(&self) -> ReaderCapabilities {
        ReaderCapabilities {
            push_only: true,
            needs_focus: false,
            supports_batch: true,
            requires_device: true,
        }
    }

    fn start(&self, ctx: AdapterContext) -> Result<(), ReaderError> {
        if self.handle.lock().unwrap().is_some() {
            return Ok(()); // 幂等
        }
        self.stop_flag.store(false, Ordering::SeqCst);

        let pctx = pcsc::Context::establish(Scope::User)
            .map_err(|e| ReaderError::NotReady(format!("PC/SC 建上下文失败: {e}")))?;

        let readers = pctx
            .list_readers_owned()
            .map_err(|e| ReaderError::NotReady(format!("列举读卡器失败: {e}")))?;
        let names: Vec<String> = readers
            .iter()
            .map(|r| r.to_string_lossy().into_owned())
            .filter(|n| n.contains(&ctx.config.device_name_hint))
            .collect();
        if names.is_empty() {
            return Err(ReaderError::NotReady(format!(
                "未找到匹配读卡器（提示: {}）",
                ctx.config.device_name_hint
            )));
        }
        *self.device.lock().unwrap() = Some(names[0].clone());

        let flag = self.stop_flag.clone();
        let device = names[0].clone();
        let dedupe_ms = ctx.config.dedupe_window_ms;
        let h = std::thread::spawn(move || {
            let local_ctx = match pcsc::Context::establish(Scope::User) {
                Ok(c) => c,
                Err(_) => return,
            };
            let mut last_uid = String::new();
            let mut last_at = std::time::Instant::now() - std::time::Duration::from_millis(dedupe_ms + 1);
            while !flag.load(Ordering::SeqCst) {
                let mut buf = [0u8; pcsc::MAX_BUFFER_SIZE];
                let card = match local_ctx.connect(
                    std::ffi::CString::new(device.as_str()).unwrap().as_c_str(),
                    ShareMode::Shared,
                    Protocols::ANY,
                ) {
                    Ok(c) => c,
                    Err(_) => {
                        std::thread::sleep(std::time::Duration::from_millis(300));
                        continue;
                    }
                };
                let apdu = [0xFF, 0xCA, 0x00, 0x00, 0x00];
                let rapdu = match card.transmit(&apdu, &mut buf) {
                    Ok(r) => r,
                    Err(_) => {
                        std::thread::sleep(std::time::Duration::from_millis(200));
                        continue;
                    }
                };
                if rapdu.len() < 2 {
                    continue;
                }
                let payload = &rapdu[..rapdu.len() - 2];
                let uid: String = payload.iter().map(|b| format!("{b:02X}")).collect();
                let now = std::time::Instant::now();
                if uid != last_uid
                    || now.duration_since(last_at).as_millis() as u64 >= dedupe_ms
                {
                    last_uid = uid.clone();
                    last_at = now;
                    let _ = ctx.sink.publish(IdentificationEvent {
                        event_id: uuid::Uuid::new_v4().to_string(),
                        source: ReaderKind::NfcPcsc,
                        reader_id: device.clone(),
                        raw_code: uid,
                        code_type_hint: Some(CodeType::NfcUid),
                        target_hint: None,
                        captured_at: chrono::Utc::now().to_rfc3339(),
                        confidence: None,
                    });
                }
                drop(card);
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        });
        *self.handle.lock().unwrap() = Some(h);
        Ok(())
    }

    fn stop(&self) -> Result<(), ReaderError> {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.lock().unwrap().take() {
            let _ = h.join();
        }
        Ok(())
    }

    fn probe(&self) -> Result<ReaderHealth, ReaderError> {
        let pctx = pcsc::Context::establish(Scope::User)
            .map_err(|e| ReaderError::NotReady(format!("PC/SC 不可用: {e}")))?;
        let readers = pctx
            .list_readers_owned()
            .map_err(|e| ReaderError::NotReady(format!("列举读卡器失败: {e}")))?;
        let names: Vec<String> = readers
            .iter()
            .map(|r| r.to_string_lossy().into_owned())
            .collect();
        let running = self.handle.lock().unwrap().is_some();
        Ok(ReaderHealth {
            kind: self.kind(),
            running,
            device: self.device.lock().unwrap().clone(),
            detail: Some(format!("在线读卡器 {} 台: {}", names.len(), names.join(", "))),
        })
    }
}
