//! 适配器契约（设计文档 §5.3）
//! start 接收 AdapterContext 而非 AppHandle → 适配器不绑定 Tauri 运行时，可注入 MockEventSink 单测。

use super::types::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone)]
pub struct AdapterContext {
    pub sink: Arc<dyn EventSink>,
    pub config: Arc<ReaderConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderConfig {
    pub min_code_len: usize,
    pub dedupe_window_ms: u64,
    pub max_gap_ms: u64,
    pub device_name_hint: String,
}

impl Default for ReaderConfig {
    fn default() -> Self {
        Self {
            min_code_len: 6,
            dedupe_window_ms: 800,
            max_gap_ms: 50,
            device_name_hint: "ACR122".into(),
        }
    }
}

/// 所有识别方式必须实现的唯一 trait
pub trait ReaderAdapter: Send + Sync {
    fn kind(&self) -> ReaderKind;
    fn capabilities(&self) -> ReaderCapabilities;
    /// 启动采集（幂等）
    fn start(&self, ctx: AdapterContext) -> Result<(), ReaderError>;
    /// 停止采集并释放设备句柄（幂等）
    fn stop(&self) -> Result<(), ReaderError>;
    /// 健康探测，供设置页显示「读卡器是否在线」
    fn probe(&self) -> Result<ReaderHealth, ReaderError>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderHealth {
    pub kind: ReaderKind,
    pub running: bool,
    pub device: Option<String>,
    pub detail: Option<String>,
}
