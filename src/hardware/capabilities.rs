use super::CpuCapabilities;

#[derive(Debug, Clone)]
pub struct BackendStatus {
    pub monitoring_available: bool,
    pub control_available: bool,
    pub limitations: Vec<String>,
}

impl BackendStatus {
    pub fn from_capabilities(caps: &CpuCapabilities) -> Self {
        let mut limitations = Vec::new();
        if !caps.frequency_read {
            limitations.push("Частота CPU недоступна через текущий backend".to_string());
        }
        if !caps.temperature_read {
            limitations.push("Датчик температуры CPU не обнаружен".to_string());
        }
        if !caps.power_limit_read {
            limitations.push("Чтение лимитов мощности пока не поддерживается".to_string());
        }
        if !caps.frequency_control && !caps.performance_state_control {
            limitations.push("Управление частотой или состоянием производительности недоступно через текущий backend".to_string());
        }
        if !caps.voltage_control {
            limitations.push("Управление напряжением не реализовано в этой версии".to_string());
        }

        Self {
            monitoring_available: caps.frequency_read
                || caps.temperature_read
                || caps.load_read
                || caps.power_limit_read,
            control_available: caps.frequency_control
                || caps.performance_state_control
                || caps.voltage_control
                || caps.power_limit_control,
            limitations,
        }
    }
}
