//! 识别相关 Tauri 命令（设计文档 §8.1）

use crate::app_state::AppState;
use crate::error::AppResult;
use crate::ident::adapter::ReaderHealth;
use crate::ident::types::{CodeType, ReaderKind};
use serde::Serialize;
use tauri::{Emitter, State};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderKindInfo {
    pub kind: ReaderKind,
    pub name: String,
    pub available: bool,
    pub capabilities: Option<crate::ident::types::ReaderCapabilities>,
}

#[tauri::command]
pub fn get_reader_status(state: State<'_, AppState>) -> AppResult<ReaderHealth> {
    state.registry.probe().map_err(Into::into)
}

#[tauri::command]
pub fn list_reader_kinds(state: State<'_, AppState>) -> AppResult<Vec<ReaderKindInfo>> {
    let names = [
        (ReaderKind::BarcodeKeyboard, "USB 扫码枪（键盘楔）"),
        (ReaderKind::BarcodeCamera, "摄像头扫码"),
        (ReaderKind::NfcPcsc, "NFC 读卡器（PC/SC）"),
        (ReaderKind::Mock, "模拟识别（演示/测试）"),
    ];
    let mut out = Vec::new();
    for (kind, name) in names {
        let available = state.registry.probe_kind(kind).is_ok();
        let capabilities = state.registry.capabilities_of(kind);
        out.push(ReaderKindInfo {
            kind,
            name: name.into(),
            available,
            capabilities,
        });
    }
    Ok(out)
}

#[tauri::command]
pub fn switch_reader(state: State<'_, AppState>, kind: ReaderKind) -> AppResult<ReaderHealth> {
    let health = state.registry.switch(kind)?;
    // 持久化配置
    {
        let mut cfg = state.bus.config();
        cfg.reader.mode = kind.as_str().into();
        state.bus.update_config(cfg)?;
    }
    crate::repo::audit::append(
        &mut *state.bus.db.lock().unwrap(),
        "SWITCH_READER",
        Some("READER"),
        None,
        &serde_json::json!({ "mode": kind.as_str() }),
    )?;
    let _ = state.app_handle.emit("reader://status-changed", &health);
    Ok(health)
}

/// 键盘楔注入：前端捕获的整串字符 → 标准事件
#[tauri::command]
pub fn submit_scan(state: State<'_, AppState>, raw_code: String) -> AppResult<()> {
    let ctx = state.registry.context().clone();
    state.registry.keyboard().ingest(&ctx, &raw_code).map_err(Into::into)
}

/// 测试/演示注入
#[tauri::command]
pub fn inject_mock_event(
    state: State<'_, AppState>,
    raw_code: String,
    code_type: Option<CodeType>,
) -> AppResult<()> {
    let ctx = state.registry.context().clone();
    state.registry.mock().inject(&ctx, &raw_code, code_type).map_err(Into::into)
}
