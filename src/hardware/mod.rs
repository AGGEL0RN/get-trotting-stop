use std::fmt;

pub mod capabilities;
pub mod snapshot;

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(target_os = "windows")]
pub mod windows;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CpuVendor {
    Intel,
    Amd,
    Unknown(String),
}

#[derive(Debug, Clone)]
pub struct CpuInfo {
    pub vendor: CpuVendor,
    pub model: String,
    /// Number of logical processors visible to this process, not physical cores.
    pub logical_threads: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Linux,
}

#[derive(Debug, Clone, Default)]
pub struct CpuCapabilities {
    pub frequency_read: bool,
    pub frequency_control: bool,
    pub voltage_read: bool,
    pub voltage_control: bool,
    pub temperature_read: bool,
    pub power_limit_read: bool,
    pub power_limit_control: bool,
    pub per_core_control: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CpuSnapshot {
    pub frequency_mhz: Option<u64>,
    pub voltage_v: Option<f32>,
    pub temperature_c: Option<f32>,
    pub load_percent: Option<f32>,
}

#[derive(Debug)]
pub enum HardwareError {
    Unsupported,
    PermissionDenied,
    DeviceUnavailable,
    ReadError(String),
    WriteError(String),
}

impl fmt::Display for HardwareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => write!(f, "Operation is not supported"),
            Self::PermissionDenied => write!(f, "Permission denied"),
            Self::DeviceUnavailable => write!(f, "Hardware interface unavailable"),
            Self::ReadError(message) => write!(f, "Read error: {message}"),
            Self::WriteError(message) => write!(f, "Write error: {message}"),
        }
    }
}

impl std::error::Error for HardwareError {}

/// Read-only common interface for the first HAL milestone.
/// Control methods will be introduced with transactional rollback semantics.
pub trait HardwareBackend: Send + Sync {
    fn platform(&self) -> Platform;
    fn detect_cpu(&self) -> Result<CpuInfo, HardwareError>;
    fn capabilities(&self) -> Result<CpuCapabilities, HardwareError>;
    fn read_snapshot(&self) -> Result<CpuSnapshot, HardwareError>;
}
