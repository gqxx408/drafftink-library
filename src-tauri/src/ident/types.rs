//! 识别层领域类型（设计文档 §5.2）
//! 这是识别层与业务层的唯一契约：适配器只产出原始码 + 来源元数据，不解释业务含义。

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// 识别方式（配置值，也用于事件溯源）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReaderKind {
    BarcodeKeyboard,
    BarcodeCamera,
    NfcPcsc,
    Mock,
}

impl ReaderKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ReaderKind::BarcodeKeyboard => "barcode-keyboard",
            ReaderKind::BarcodeCamera => "barcode-camera",
            ReaderKind::NfcPcsc => "nfc-pcsc",
            ReaderKind::Mock => "mock",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "barcode-keyboard" => Some(ReaderKind::BarcodeKeyboard),
            "barcode-camera" => Some(ReaderKind::BarcodeCamera),
            "nfc-pcsc" => Some(ReaderKind::NfcPcsc),
            "mock" => Some(ReaderKind::Mock),
            _ => None,
        }
    }

    pub fn all() -> Vec<Self> {
        vec![
            ReaderKind::BarcodeKeyboard,
            ReaderKind::BarcodeCamera,
            ReaderKind::NfcPcsc,
            ReaderKind::Mock,
        ]
    }
}

/// 实体类型：仅由 CodeResolver 判定，适配器不得填写业务结论
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum EntityType {
    Book,
    Borrower,
}

impl EntityType {
    pub fn as_str(&self) -> &'static str {
        match self {
            EntityType::Book => "BOOK",
            EntityType::Borrower => "BORROWER",
        }
    }
}

/// 码的承载形式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CodeType {
    Barcode,
    NfcUid,
    QrCode,
    Rfid,
}

impl CodeType {
    pub fn as_str(&self) -> &'static str {
        match self {
            CodeType::Barcode => "BARCODE",
            CodeType::NfcUid => "NFC_UID",
            CodeType::QrCode => "QR_CODE",
            CodeType::Rfid => "RFID",
        }
    }
}

/// 适配器能力声明（供 UI 决定显示哪些按钮）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderCapabilities {
    pub push_only: bool,
    pub needs_focus: bool,
    pub supports_batch: bool,
    pub requires_device: bool,
}

/// 跨层唯一的标准事件
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentificationEvent {
    pub event_id: String,
    pub source: ReaderKind,
    pub reader_id: String,
    pub raw_code: String,
    pub code_type_hint: Option<CodeType>,
    pub target_hint: Option<EntityType>,
    pub captured_at: String,
    pub confidence: Option<f32>,
}

/// 事件出口抽象：让适配器可在无 Tauri 环境下单测
pub trait EventSink: Send + Sync {
    fn publish(&self, event: IdentificationEvent) -> Result<(), ReaderError>;
}

#[derive(Debug, Error)]
pub enum ReaderError {
    #[error("设备未就绪: {0}")]
    NotReady(String),
    #[error("读取失败: {0}")]
    Read(String),
    #[error("事件投递失败: {0}")]
    Publish(String),
    #[error("配置错误: {0}")]
    Config(String),
}

impl From<ReaderError> for crate::error::AppError {
    fn from(e: ReaderError) -> Self {
        match e {
            ReaderError::NotReady(_) => crate::error::AppError::ReaderNotReady,
            ReaderError::Read(msg) | ReaderError::Publish(msg) | ReaderError::Config(msg) => {
                crate::error::AppError::Reader(msg)
            }
        }
    }
}

/// 归一化：去首尾空白、去控制字符与零宽不可见字符、统一大写（设计文档 §2 / §5.4）
/// U+200B~U+200F / U+FEFF 等零宽字符 is_control() 返回 false，需显式过滤，
/// 否则复制粘贴的卡号会因隐藏字符绑定失败。
pub fn normalize(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(*c,
                    '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{200E}' | '\u{200F}'
                    | '\u{FEFF}' | '\u{2060}' | '\u{00AD}')
        })
        .collect::<String>()
        .to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_strips_noise_and_uppercases() {
        assert_eq!(normalize("  ab\t12\ncd  "), "AB12CD");
        assert_eq!(normalize("nfc:04a6\u{200b}1ec0"), "NFC:04A61EC0");
    }

    #[test]
    fn reader_kind_roundtrip() {
        for k in ReaderKind::all() {
            assert_eq!(ReaderKind::parse(k.as_str()), Some(k));
        }
        assert_eq!(ReaderKind::parse("bogus"), None);
    }
}
