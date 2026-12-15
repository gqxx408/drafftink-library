//! 注册表与配置驱动切换（设计文档 §5.5）
//! 切换识别方式先 stop 旧适配器，再 start 新适配器；领域层不感知。

use super::adapter::{AdapterContext, ReaderAdapter, ReaderConfig, ReaderHealth};
use super::adapters::barcode_keyboard::BarcodeKeyboardAdapter;
use super::adapters::mock::MockAdapter;
#[cfg(feature = "nfc")]
use super::adapters::nfc_pcsc::NfcPcscAdapter;
#[cfg(feature = "barcode-camera")]
use super::adapters::barcode_camera::BarcodeCameraAdapter;
use super::types::{ReaderError, ReaderKind};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

pub struct ReaderRegistry {
    active: RwLock<ReaderKind>,
    adapters: HashMap<ReaderKind, Arc<dyn ReaderAdapter>>,
    keyboard: Arc<BarcodeKeyboardAdapter>,
    mock: Arc<MockAdapter>,
    ctx: AdapterContext,
}

impl ReaderRegistry {
    pub fn new(ctx: AdapterContext) -> Self {
        let keyboard: Arc<BarcodeKeyboardAdapter> = Arc::new(BarcodeKeyboardAdapter::new());
        let mock: Arc<MockAdapter> = Arc::new(MockAdapter::new());

        let mut adapters: HashMap<ReaderKind, Arc<dyn ReaderAdapter>> = HashMap::new();
        adapters.insert(ReaderKind::BarcodeKeyboard, keyboard.clone());
        adapters.insert(ReaderKind::Mock, mock.clone());
        #[cfg(feature = "nfc")]
        adapters.insert(ReaderKind::NfcPcsc, Arc::new(NfcPcscAdapter::new()));
        #[cfg(feature = "barcode-camera")]
        adapters.insert(ReaderKind::BarcodeCamera, Arc::new(BarcodeCameraAdapter::new()));

        Self {
            active: RwLock::new(ReaderKind::BarcodeKeyboard),
            adapters,
            keyboard,
            mock,
            ctx,
        }
    }

    pub fn active_kind(&self) -> ReaderKind {
        *self.active.read().unwrap()
    }

    /// 启动当前配置的适配器（应用启动时调用）
    pub fn start_initial(&self, kind: ReaderKind) -> Result<ReaderHealth, ReaderError> {
        let adapter = self.adapters.get(&kind).ok_or_else(|| {
            ReaderError::Config(format!("识别方式未编译进本程序: {}", kind.as_str()))
        })?;
        adapter.start(self.ctx.clone())?;
        *self.active.write().unwrap() = kind;
        adapter.probe()
    }

    /// 切换识别方式：先 stop 旧适配器，再 start 新适配器
    pub fn switch(&self, next: ReaderKind) -> Result<ReaderHealth, ReaderError> {
        let old = *self.active.read().unwrap();
        if old == next {
            return self.probe();
        }
        if let Some(a) = self.adapters.get(&old) {
            a.stop()?;
        }
        let adapter = self.adapters.get(&next).ok_or_else(|| {
            ReaderError::Config(format!("识别方式未编译进本程序: {}", next.as_str()))
        })?;
        adapter.start(self.ctx.clone())?;
        *self.active.write().unwrap() = next;
        self.probe()
    }

    pub fn probe(&self) -> Result<ReaderHealth, ReaderError> {
        let kind = *self.active.read().unwrap();
        self.adapters
            .get(&kind)
            .ok_or_else(|| ReaderError::Config("活动适配器缺失".into()))?
            .probe()
    }

    pub fn probe_kind(&self, kind: ReaderKind) -> Result<ReaderHealth, ReaderError> {
        self.adapters
            .get(&kind)
            .ok_or_else(|| ReaderError::NotReady(format!("{} 未编译或未注册", kind.as_str())))?
            .probe()
    }

    pub fn capabilities_of(&self, kind: ReaderKind) -> Option<crate::ident::types::ReaderCapabilities> {
        self.adapters.get(&kind).map(|a| a.capabilities())
    }

    pub fn keyboard(&self) -> Arc<BarcodeKeyboardAdapter> {
        self.keyboard.clone()
    }

    pub fn mock(&self) -> Arc<MockAdapter> {
        self.mock.clone()
    }

    pub fn context(&self) -> &AdapterContext {
        &self.ctx
    }

    pub fn config(&self) -> Arc<ReaderConfig> {
        self.ctx.config.clone()
    }
}
