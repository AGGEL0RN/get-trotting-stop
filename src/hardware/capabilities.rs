use super::CpuCapabilities;

#[derive(Debug, Clone)]
pub struct BackendStatus {
    pub monitoring_available: bool,
    pub control_available: bool,
    pub limitations: Vec<String>,
}

impl BackendStatus {
    pub fn from_capabilities(caps: &CpuCapabilities) -> Self {
        Self {
            monitoring_available: caps.frequency_read
                || caps.temperature_read
                || caps.voltage_read,
            control_available: caps.frequency_control
                || caps.voltage_control
                || caps.power_limit_control,
            limitations: Vec::new(),
        }
    }
}
