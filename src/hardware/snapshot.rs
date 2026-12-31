use super::CpuSnapshot;

impl CpuSnapshot {
    pub fn is_empty(&self) -> bool {
        self.frequency_mhz.is_none()
            && self.voltage_v.is_none()
            && self.temperature_c.is_none()
            && self.load_percent.is_none()
    }
}
