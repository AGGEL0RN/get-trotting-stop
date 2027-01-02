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
    /// Physical cores reported by CPUID when the processor exposes a reliable value.
    pub physical_cores: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Linux,
}

/// Describes where a measurement came from. It prevents the GUI from
/// presenting an OS-requested frequency as a guaranteed hardware measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricSource {
    CpuFreqHardware,
    CpuFreqScaling,
    Hwmon,
    ProcStat,
    WindowsSystemTimes,
    WindowsPowerInformation,
    WindowsPerformanceCounter,
    LibreHardwareMonitor,
}

#[derive(Debug, Clone, Default)]
pub struct CpuCapabilities {
    pub frequency_read: bool,
    pub frequency_control: bool,
    /// Legacy processor performance-state control capability; GTS uses native MHz caps where available.
    pub performance_state_control: bool,
    pub voltage_read: bool,
    pub voltage_control: bool,
    pub temperature_read: bool,
    pub power_limit_read: bool,
    pub power_limit_control: bool,
    pub per_core_control: bool,
    pub load_read: bool,
    pub per_core_frequency_read: bool,
    pub per_core_load_read: bool,
    pub frequency_limits_read: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CoreSnapshot {
    /// OS-visible logical processor index.
    pub logical_id: usize,
    /// Physical package/socket identifier, when exposed by the OS.
    pub package_id: Option<usize>,
    /// Core identifier within the package, when exposed by the OS.
    pub physical_core_id: Option<usize>,
    pub frequency_mhz: Option<u64>,
    pub load_percent: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlUnit { Kilohertz, Megahertz }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrequencyLimits {
    /// Unit used by the values below. Linux CPUFreq uses kHz; Windows MaxFrequency uses MHz.
    pub unit: ControlUnit,
    /// Minimum value in the unit declared above (0 when the backend has no numeric minimum).
    pub min_khz: u64,
    /// Maximum value in the unit declared above (0 may mean no explicit cap).
    pub max_khz: u64,
    pub hardware_min_khz: u64,
    pub hardware_max_khz: u64,
}

#[derive(Debug, Clone, Default)]
pub struct CpuSnapshot {
    pub frequency_mhz: Option<u64>,
    pub voltage_v: Option<f32>,
    pub temperature_c: Option<f32>,
    pub load_percent: Option<f32>,
    pub cores: Vec<CoreSnapshot>,
    pub frequency_source: Option<MetricSource>,
    pub temperature_source: Option<MetricSource>,
    pub load_source: Option<MetricSource>,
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

/// Hardware abstraction for GTS 0.2. Write operations are exposed only through
/// explicit platform interfaces that validate supported ranges and report failures.
pub trait HardwareBackend: Send + Sync {
    fn platform(&self) -> Platform;
    fn detect_cpu(&self) -> Result<CpuInfo, HardwareError>;
    fn capabilities(&self) -> Result<CpuCapabilities, HardwareError>;
    fn read_snapshot(&self) -> Result<CpuSnapshot, HardwareError>;
    /// Read current and hardware-supported CPU frequency limits, in the returned ControlUnit.
    fn read_frequency_limits(&self) -> Result<Option<FrequencyLimits>, HardwareError>;
    /// Apply validated frequency limits in the backend's native ControlUnit. Backends reject unsupported writes.
    fn set_frequency_limits(&self, min_khz: u64, max_khz: u64) -> Result<(), HardwareError>;
}
