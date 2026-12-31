use crate::cpu::detection::detect_cpu;
use crate::hardware::{
    CpuCapabilities, CpuInfo, CpuSnapshot, HardwareBackend, HardwareError, Platform,
};

/// Windows backend placeholder. No kernel driver or hardware writes are implemented.
pub struct WindowsBackend;

impl WindowsBackend {
    pub fn new() -> Self {
        Self
    }
}

impl Default for WindowsBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl HardwareBackend for WindowsBackend {
    fn platform(&self) -> Platform {
        Platform::Windows
    }

    fn detect_cpu(&self) -> Result<CpuInfo, HardwareError> {
        Ok(detect_cpu())
    }

    fn capabilities(&self) -> Result<CpuCapabilities, HardwareError> {
        Ok(CpuCapabilities::default())
    }

    fn read_snapshot(&self) -> Result<CpuSnapshot, HardwareError> {
        Err(HardwareError::Unsupported)
    }
}
