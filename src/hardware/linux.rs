use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use crate::cpu::detection::detect_cpu;
use crate::hardware::{
    CoreSnapshot, CpuCapabilities, CpuInfo, CpuSnapshot, HardwareBackend, HardwareError,
    FrequencyLimits, MetricSource, Platform,
};

#[derive(Debug, Clone, Copy)]
struct CpuTimes {
    total: u64,
    idle: u64,
}

pub struct LinuxBackend {
    previous_cpu_times: Mutex<HashMap<usize, CpuTimes>>,
}

impl LinuxBackend {
    pub fn new() -> Self {
        Self { previous_cpu_times: Mutex::new(HashMap::new()) }
    }

    fn read_text(path: &Path) -> Result<Option<String>, HardwareError> {
        match fs::read_to_string(path) {
            Ok(value) => Ok(Some(value)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => Err(HardwareError::PermissionDenied),
            Err(error) => Err(HardwareError::ReadError(error.to_string())),
        }
    }

    fn read_frequency(cpu_id: usize) -> Result<Option<(u64, MetricSource)>, HardwareError> {
        let base = format!("/sys/devices/system/cpu/cpu{cpu_id}/cpufreq");
        for (path, source) in [
            (format!("{base}/cpuinfo_cur_freq"), MetricSource::CpuFreqHardware),
            (format!("{base}/scaling_cur_freq"), MetricSource::CpuFreqScaling),
        ] {
            if let Some(value) = Self::read_text(Path::new(&path))? {
                let khz = value.trim().parse::<u64>()
                    .map_err(|error| HardwareError::ReadError(error.to_string()))?;
                if khz > 0 { return Ok(Some((khz / 1000, source))); }
            }
        }
        Ok(None)
    }

    fn parse_proc_stat(contents: &str) -> HashMap<usize, CpuTimes> {
        let mut result = HashMap::new();
        for line in contents.lines() {
            let mut fields = line.split_whitespace();
            let Some(label) = fields.next() else { continue };
            let Some(id_text) = label.strip_prefix("cpu") else { continue };
            if id_text.is_empty() { continue; }
            let Ok(cpu_id) = id_text.parse::<usize>() else { continue };
            let values: Vec<u64> = fields.filter_map(|part| part.parse().ok()).collect();
            if values.len() < 4 { continue; }
            let total = values.iter().take(8).copied().sum::<u64>();
            let idle = values[3].saturating_add(values.get(4).copied().unwrap_or(0));
            result.insert(cpu_id, CpuTimes { total, idle });
        }
        result
    }

    fn read_cpu_loads(&self) -> Result<HashMap<usize, f32>, HardwareError> {
        let contents = fs::read_to_string("/proc/stat")
            .map_err(|error| HardwareError::ReadError(error.to_string()))?;
        let current = Self::parse_proc_stat(&contents);
        let mut previous = self.previous_cpu_times.lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut loads = HashMap::new();
        for (cpu_id, now) in &current {
            if let Some(before) = previous.get(cpu_id) {
                let total_delta = now.total.saturating_sub(before.total);
                let idle_delta = now.idle.saturating_sub(before.idle);
                if total_delta > 0 {
                    let busy = total_delta.saturating_sub(idle_delta);
                    loads.insert(*cpu_id, (busy as f64 / total_delta as f64 * 100.0).clamp(0.0, 100.0) as f32);
                }
            }
        }
        *previous = current;
        Ok(loads)
    }

    fn read_cpu_topology(cpu_id: usize) -> Option<(usize, usize)> {
        let base = format!("/sys/devices/system/cpu/cpu{cpu_id}/topology");
        let package = fs::read_to_string(format!("{base}/physical_package_id"))
            .ok()?.trim().parse::<usize>().ok()?;
        let core = fs::read_to_string(format!("{base}/core_id"))
            .ok()?.trim().parse::<usize>().ok()?;
        Some((package, core))
    }

    fn read_frequency_limits_from_sysfs() -> Result<Option<FrequencyLimits>, HardwareError> {
        let base = Path::new("/sys/devices/system/cpu/cpu0/cpufreq");
        let read_khz = |name: &str| -> Result<Option<u64>, HardwareError> {
            let path = base.join(name);
            match fs::read_to_string(&path) {
                Ok(value) => value.trim().parse::<u64>().map(Some)
                    .map_err(|error| HardwareError::ReadError(format!("{}: {error}", path.display()))),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => Err(HardwareError::PermissionDenied),
                Err(error) => Err(HardwareError::ReadError(format!("{}: {error}", path.display()))),
            }
        };
        let (Some(hardware_min_khz), Some(hardware_max_khz), Some(min_khz), Some(max_khz)) = (
            read_khz("cpuinfo_min_freq")?, read_khz("cpuinfo_max_freq")?,
            read_khz("scaling_min_freq")?, read_khz("scaling_max_freq")?
        ) else { return Ok(None); };
        if hardware_min_khz == 0 || hardware_max_khz < hardware_min_khz ||
            min_khz < hardware_min_khz || max_khz > hardware_max_khz || min_khz > max_khz {
            return Err(HardwareError::ReadError("Invalid frequency limits reported by cpufreq".into()));
        }
        Ok(Some(FrequencyLimits { min_khz, max_khz, hardware_min_khz, hardware_max_khz }))
    }

    fn write_limit(path: &Path, value: u64) -> Result<(), HardwareError> {
        fs::write(path, value.to_string()).map_err(|error| {
            if error.kind() == std::io::ErrorKind::PermissionDenied {
                HardwareError::PermissionDenied
            } else {
                HardwareError::WriteError(format!("{}: {error}", path.display()))
            }
        })
    }

    fn read_cpu_temperature() -> Result<Option<f32>, HardwareError> {
        let root = Path::new("/sys/class/hwmon");
        let entries = match fs::read_dir(root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => return Err(HardwareError::PermissionDenied),
            Err(error) => return Err(HardwareError::ReadError(error.to_string())),
        };
        let mut maximum: Option<f32> = None;
        for entry in entries.flatten() {
            let dir = entry.path();
            let name = fs::read_to_string(dir.join("name")).unwrap_or_default().trim().to_ascii_lowercase();
            if !["coretemp", "k10temp", "zenpower", "cpu_thermal"].iter().any(|known| name.contains(known)) {
                continue;
            }
            let Ok(files) = fs::read_dir(dir) else { continue };
            for file in files.flatten() {
                let filename = file.file_name();
                let filename = filename.to_string_lossy();
                if !filename.starts_with("temp") || !filename.ends_with("_input") { continue; }
                let Ok(raw) = fs::read_to_string(file.path()) else { continue };
                let Ok(value) = raw.trim().parse::<f32>() else { continue };
                let celsius = value / 1000.0;
                if celsius.is_finite() && (-40.0..=150.0).contains(&celsius) {
                    maximum = Some(maximum.map_or(celsius, |old| old.max(celsius)));
                }
            }
        }
        Ok(maximum)
    }
}

impl Default for LinuxBackend {
    fn default() -> Self { Self::new() }
}

impl HardwareBackend for LinuxBackend {
    fn platform(&self) -> Platform { Platform::Linux }
    fn detect_cpu(&self) -> Result<CpuInfo, HardwareError> { Ok(detect_cpu()) }

    fn capabilities(&self) -> Result<CpuCapabilities, HardwareError> {
        let frequency_read = Self::read_frequency(0)?.is_some();
        let per_core_frequency_read = Self::read_frequency(1)?.is_some();
        let temperature_read = Self::read_cpu_temperature()?.is_some();
        let frequency_limits_read = Path::new("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_min_freq").is_file()
            && Path::new("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq").is_file();
        let load_read = Path::new("/proc/stat").is_file();
        Ok(CpuCapabilities {
            frequency_read, frequency_control: false, voltage_read: false, voltage_control: false,
            temperature_read, power_limit_read: false, power_limit_control: false, per_core_control: false,
            load_read, per_core_frequency_read, per_core_load_read: load_read, frequency_limits_read,
        })
    }

    fn read_frequency_limits(&self) -> Result<Option<FrequencyLimits>, HardwareError> {
        Self::read_frequency_limits_from_sysfs()
    }

    fn set_frequency_limits(&self, min_khz: u64, max_khz: u64) -> Result<(), HardwareError> {
        let Some(current) = Self::read_frequency_limits_from_sysfs()? else {
            return Err(HardwareError::Unsupported);
        };
        if min_khz < current.hardware_min_khz || max_khz > current.hardware_max_khz ||
            min_khz > max_khz || min_khz == 0 {
            return Err(HardwareError::WriteError(format!(
                "Requested range {min_khz}..{max_khz} kHz is outside supported limits {}..{} kHz",
                current.hardware_min_khz, current.hardware_max_khz
            )));
        }

        let base = Path::new("/sys/devices/system/cpu/cpu0/cpufreq");
        let min_path = base.join("scaling_min_freq");
        let max_path = base.join("scaling_max_freq");
        let first = if min_khz > current.max_khz {
            Self::write_limit(&max_path, max_khz)?;
            Self::write_limit(&min_path, min_khz)
        } else if max_khz < current.min_khz {
            Self::write_limit(&min_path, min_khz)?;
            Self::write_limit(&max_path, max_khz)
        } else {
            Self::write_limit(&min_path, min_khz)?;
            Self::write_limit(&max_path, max_khz)
        };

        if let Err(error) = first {
            let restore_min = Self::write_limit(&min_path, current.min_khz);
            let restore_max = Self::write_limit(&max_path, current.max_khz);
            if restore_min.is_err() || restore_max.is_err() {
                return Err(HardwareError::WriteError(format!(
                    "{error}; additionally failed to restore previous CPU frequency limits"
                )));
            }
            return Err(error);
        }
        Ok(())
    }

    fn read_snapshot(&self) -> Result<CpuSnapshot, HardwareError> {
        let loads = self.read_cpu_loads()?;
        let stat = fs::read_to_string("/proc/stat").map_err(|error| HardwareError::ReadError(error.to_string()))?;
        let mut cpu_ids: Vec<usize> = Self::parse_proc_stat(&stat).keys().copied().collect();
        cpu_ids.sort_unstable();
        let mut cores = Vec::new();
        for cpu_id in cpu_ids {
            let frequency = Self::read_frequency(cpu_id)?;
            let topology = Self::read_cpu_topology(cpu_id);
            cores.push(CoreSnapshot {
                logical_id: cpu_id,
                package_id: topology.map(|(package, _)| package),
                physical_core_id: topology.map(|(_, core)| core),
                frequency_mhz: frequency.map(|(mhz, _)| mhz),
                load_percent: loads.get(&cpu_id).copied(),
            });
        }
        let first_frequency = Self::read_frequency(0)?;
        let temperature = Self::read_cpu_temperature()?;
        let aggregate_load = if loads.is_empty() { None } else {
            Some(loads.values().copied().sum::<f32>() / loads.len() as f32)
        };
        Ok(CpuSnapshot {
            frequency_mhz: first_frequency.map(|(mhz, _)| mhz),
            voltage_v: None,
            temperature_c: temperature,
            load_percent: aggregate_load,
            cores,
            frequency_source: first_frequency.map(|(_, source)| source),
            temperature_source: temperature.map(|_| MetricSource::Hwmon),
            load_source: aggregate_load.map(|_| MetricSource::ProcStat),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_per_cpu_proc_stat_rows() {
        let sample = "cpu 100 0 50 850 0 0 0 0 0 0\ncpu0 50 0 25 425 0 0 0 0 0 0\ncpu1 50 0 25 425 0 0 0 0 0 0\n";
        let parsed = LinuxBackend::parse_proc_stat(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed.get(&0).map(|times| times.total), Some(500));
        assert_eq!(parsed.get(&1).map(|times| times.idle), Some(425));
    }
}
