use crate::cpu::undervolting::{SafetyPolicy, UndervoltError};

pub fn validate_temperature(
    current_temperature_c: Option<f32>,
    policy: &SafetyPolicy,
) -> Result<(), UndervoltError> {
    let temperature = current_temperature_c.ok_or(UndervoltError::BackendUnavailable)?;
    if !temperature.is_finite() || temperature >= policy.max_temperature_c {
        return Err(UndervoltError::SafetyLimitReached);
    }
    Ok(())
}
