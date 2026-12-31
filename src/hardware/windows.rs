use std::sync::Mutex;

use crate::cpu::detection::detect_cpu;
use crate::hardware::{
    CpuCapabilities, CpuInfo, CpuSnapshot, HardwareBackend, HardwareError, MetricSource, Platform,
};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FileTime { low_date_time: u32, high_date_time: u32 }

impl FileTime {
    fn as_u64(self) -> u64 { (u64::from(self.high_date_time) << 32) | u64::from(self.low_date_time) }
}

#[derive(Clone, Copy)]
struct SystemTimes { idle: u64, kernel: u64, user: u64 }

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(idle_time: *mut FileTime, kernel_time: *mut FileTime, user_time: *mut FileTime) -> i32;
}

/// Read-only Windows backend. CPU frequency and temperature are not fabricated.
pub struct WindowsBackend { previous_times: Mutex<Option<SystemTimes>> }

impl WindowsBackend {
    pub fn new() -> Self { Self { previous_times: Mutex::new(None) } }

    fn read_system_times() -> Result<SystemTimes, HardwareError> {
        let mut idle = FileTime::default();
        let mut kernel = FileTime::default();
        let mut user = FileTime::default();
        // SAFETY: pointers reference valid writable FILETIME-compatible structs.
        let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        if ok == 0 { return Err(HardwareError::DeviceUnavailable); }
        Ok(SystemTimes { idle: idle.as_u64(), kernel: kernel.as_u64(), user: user.as_u64() })
    }

    fn calculate_load(&self, current: SystemTimes) -> Option<f32> {
        let mut previous = self.previous_times.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let load = (*previous).and_then(|before| {
            let idle_delta = current.idle.saturating_sub(before.idle);
            let total_before = before.kernel.saturating_add(before.user);
            let total_now = current.kernel.saturating_add(current.user);
            let total_delta = total_now.saturating_sub(total_before);
            if total_delta == 0 { return None; }
            let busy_delta = total_delta.saturating_sub(idle_delta);
            Some((busy_delta as f64 / total_delta as f64 * 100.0).clamp(0.0, 100.0) as f32)
        });
        *previous = Some(current);
        load
    }
}

impl Default for WindowsBackend { fn default() -> Self { Self::new() } }

impl HardwareBackend for WindowsBackend {
    fn platform(&self) -> Platform { Platform::Windows }
    fn detect_cpu(&self) -> Result<CpuInfo, HardwareError> { Ok(detect_cpu()) }

    fn capabilities(&self) -> Result<CpuCapabilities, HardwareError> {
        Ok(CpuCapabilities {
            load_read: true,
            ..CpuCapabilities::default()
        })
    }

    fn read_snapshot(&self) -> Result<CpuSnapshot, HardwareError> {
        let load = self.calculate_load(Self::read_system_times()?);
        Ok(CpuSnapshot {
            load_percent: load,
            load_source: load.map(|_| MetricSource::WindowsSystemTimes),
            ..CpuSnapshot::default()
        })
    }
}
