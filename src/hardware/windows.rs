use std::mem::size_of;
use std::sync::Mutex;

use crate::cpu::detection::detect_cpu;
use crate::hardware::{
    CoreSnapshot, CpuCapabilities, CpuInfo, CpuSnapshot, HardwareBackend, HardwareError,
    MetricSource, Platform,
};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FileTime { low_date_time: u32, high_date_time: u32 }

impl FileTime {
    fn as_u64(self) -> u64 { (u64::from(self.high_date_time) << 32) | u64::from(self.low_date_time) }
}

#[derive(Clone, Copy)]
struct SystemTimes { idle: u64, kernel: u64, user: u64 }

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ProcessorPowerInformation {
    number: u32,
    max_mhz: u32,
    current_mhz: u32,
    mhz_limit: u32,
    max_idle_state: u32,
    current_idle_state: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(idle_time: *mut FileTime, kernel_time: *mut FileTime, user_time: *mut FileTime) -> i32;
    fn GetActiveProcessorCount(group_number: u16) -> u32;
}

#[link(name = "powrprof")]
extern "system" {
    fn CallNtPowerInformation(
        information_level: u32,
        input_buffer: *const std::ffi::c_void,
        input_buffer_length: u32,
        output_buffer: *mut std::ffi::c_void,
        output_buffer_length: u32,
    ) -> i32;
}

/// Read-only Windows backend. Frequency is the OS-reported processor value,
/// not a guaranteed instantaneous effective clock.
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

    fn read_processor_frequencies() -> Option<Vec<CoreSnapshot>> {
        // ALL_PROCESSOR_GROUPS (0xffff) includes every active logical processor.
        let count = unsafe { GetActiveProcessorCount(0xffff) } as usize;
        if count == 0 { return None; }

        let mut info = vec![ProcessorPowerInformation::default(); count];
        let output_size = size_of::<ProcessorPowerInformation>().checked_mul(count)?;
        let output_size = u32::try_from(output_size).ok()?;

        // ProcessorInformation is POWER_INFORMATION_LEVEL value 11.
        // SAFETY: info owns a writable, correctly sized contiguous output buffer.
        let status = unsafe {
            CallNtPowerInformation(
                11,
                std::ptr::null(),
                0,
                info.as_mut_ptr().cast(),
                output_size,
            )
        };
        if status < 0 { return None; }

        Some(info.into_iter().enumerate().map(|(index, item)| CoreSnapshot {
            logical_id: index,
            frequency_mhz: (item.current_mhz > 0).then_some(u64::from(item.current_mhz)),
            load_percent: None,
        }).collect())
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
            frequency_read: true,
            per_core_frequency_read: true,
            ..CpuCapabilities::default()
        })
    }

    fn read_snapshot(&self) -> Result<CpuSnapshot, HardwareError> {
        let load = self.calculate_load(Self::read_system_times()?);
        let cores = Self::read_processor_frequencies().unwrap_or_default();
        let mut valid_frequencies = cores.iter().filter_map(|core| core.frequency_mhz);
        let mut total = 0_u64;
        let mut samples = 0_u64;
        for value in valid_frequencies.by_ref() {
            total = total.saturating_add(value);
            samples += 1;
        }
        let frequency_mhz = (samples > 0).then_some(total / samples);

        Ok(CpuSnapshot {
            frequency_mhz,
            load_percent: load,
            cores,
            frequency_source: frequency_mhz.map(|_| MetricSource::WindowsPowerInformation),
            load_source: load.map(|_| MetricSource::WindowsSystemTimes),
            ..CpuSnapshot::default()
        })
    }
}
