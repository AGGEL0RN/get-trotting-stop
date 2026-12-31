use super::CpuSnapshot;

impl CpuSnapshot {
    pub fn is_empty(&self) -> bool {
        self.frequency_mhz.is_none()
            && self.voltage_v.is_none()
            && self.temperature_c.is_none()
            && self.load_percent.is_none()
            && self.cores.iter().all(|core| {
                core.frequency_mhz.is_none() && core.load_percent.is_none()
            })
    }

    pub fn has_monitoring_data(&self) -> bool {
        !self.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::CoreSnapshot;

    #[test]
    fn empty_snapshot_is_empty() {
        assert!(CpuSnapshot::default().is_empty());
    }

    #[test]
    fn per_core_data_makes_snapshot_non_empty() {
        let snapshot = CpuSnapshot {
            cores: vec![CoreSnapshot {
                logical_id: 0,
                load_percent: Some(12.5),
                ..CoreSnapshot::default()
            }],
            ..CpuSnapshot::default()
        };
        assert!(!snapshot.is_empty());
    }
}
