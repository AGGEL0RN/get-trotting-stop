#[derive(Debug, Clone)]
pub struct SafetyPolicy {
    /// Application warning threshold; not a universal CPU safety specification.
    pub warning_temperature_c: f32,
    pub require_confirmation: bool,
    pub rollback_on_error: bool,
}

impl Default for SafetyPolicy {
    fn default() -> Self {
        Self {
            warning_temperature_c: 90.0,
            require_confirmation: true,
            rollback_on_error: true,
        }
    }
}

#[derive(Debug)]
pub enum SafetyError {
    TemperatureLimitExceeded,
    OperationNotConfirmed,
    HardwareStateUnknown,
}
