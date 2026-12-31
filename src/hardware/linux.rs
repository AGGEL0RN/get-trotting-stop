use std::fs;

use crate::cpu::detection::detect_cpu;
use crate::hardware::{
    CpuCapabilities, CpuInfo, CpuSnapshot, HardwareBackend, HardwareError, Platform,
};

pub struct LinuxBackend;

impl LinuxBackend {
    pub fn new() -> Self {
        Self
    }

    fn read_frequency_mhz() -> Result<Option<u64>, HardwareError> {
        let path = "/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq";
        match fs::read_to_string(path) {
            Ok(value) => {
                let khz = value.trim().parse::<u64>()
                    .map_err(|e| HardwareError::ReadError(e.to_string()))?;
                Ok(Some(khz / 1000))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                Err(HardwareError::PermissionDenied)
            }
            Err(error) => Err(HardwareError::ReadError(error.to_string())),
        }
    }
}

impl Default for LinuxBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl HardwareBackend for LinuxBackend {
    fn platform(&self) -> Platform {
        Platform::Linux
    }

    fn detect_cpu(&self) -> Result<CpuInfo, HardwareError> {
        Ok(detect_cpu())
    }

    fn capabilities(&self) -> Result<CpuCapabilities, HardwareError> {
        let frequency_read = Self::read_frequency_mhz()?.is_some();
        Ok(CpuCapabilities {
            frequency_read,
            // No generic Linux sysfs interface guarantees safe voltage/frequency writes.
            frequency_control: false,
            voltage_read: false,
            voltage_control: false,
            temperature_read: false,
            power_limit_read: false,
            power_limit_control: false,
            per_core_control: false,
        })
    }

    fn read_snapshot(&self) -> Result<CpuSnapshot, HardwareError> {
        Ok(CpuSnapshot {
            frequency_mhz: Self::read_frequency_mhz()?,
            ..CpuSnapshot::default()
        })
    }
}
