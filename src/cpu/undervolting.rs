use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VoltageMethod {
    IntelOffset,
    IntelAdaptive,
    AmdCurveOptimizer,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Adjustment {
    OffsetMv(i32),
    AdaptiveOffsetMv(i32),
    CurveOptimizerAll(i8),
    CurveOptimizerPerCore(BTreeMap<usize, i8>),
}

impl Adjustment {
    pub fn method(&self) -> VoltageMethod {
        match self {
            Self::OffsetMv(_) => VoltageMethod::IntelOffset,
            Self::AdaptiveOffsetMv(_) => VoltageMethod::IntelAdaptive,
            Self::CurveOptimizerAll(_) | Self::CurveOptimizerPerCore(_) =>
                VoltageMethod::AmdCurveOptimizer,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppliedState {
    pub method: VoltageMethod,
    pub adjustment: Adjustment,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndervoltProfile {
    pub name: String,
    pub state: AppliedState,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct MethodLimits {
    pub method: VoltageMethod,
    pub min_value: i32,
    pub max_value: i32,
    pub step: u32,
    pub per_core: bool,
}

#[derive(Debug, Clone, Default)]
pub struct VoltageCapabilities {
    pub methods: Vec<MethodLimits>,
}

#[derive(Debug)]
pub enum UndervoltError {
    Unsupported,
    InvalidValue,
    PermissionDenied,
    HardwareRejected,
    StabilityFailed,
    BackendUnavailable,
    SafetyLimitReached,
    Cancelled,
    RollbackFailed,
    Serialization(String),
}

pub trait VoltageBackend {
    fn capabilities(&self) -> Result<VoltageCapabilities, UndervoltError>;
    fn read_state(&self) -> Result<AppliedState, UndervoltError>;
    fn apply(&mut self, state: &AppliedState) -> Result<(), UndervoltError>;
    fn restore(&mut self, state: &AppliedState) -> Result<(), UndervoltError>;
}

pub trait StabilityTester {
    fn run_baseline(&mut self, minimum_seconds: u64) -> Result<bool, UndervoltError>;
    fn test_adjustment(&mut self, minimum_seconds: u64) -> Result<bool, UndervoltError>;
}

#[derive(Debug, Clone)]
pub struct SafetyPolicy {
    pub max_temperature_c: f32,
    pub operation_timeout_seconds: u64,
    pub minimum_test_seconds: u64,
}

impl Default for SafetyPolicy {
    fn default() -> Self {
        Self {
            max_temperature_c: 85.0,
            operation_timeout_seconds: 300,
            minimum_test_seconds: 30,
        }
    }
}

pub struct UndervoltingEngine<B> {
    pub backend: B,
    pub profile: Option<UndervoltProfile>,
}

impl<B: VoltageBackend> UndervoltingEngine<B> {
    pub fn new(backend: B) -> Self { Self { backend, profile: None } }

    pub fn validate(&self, state: &AppliedState) -> Result<(), UndervoltError> {
        if state.method != state.adjustment.method() {
            return Err(UndervoltError::InvalidValue);
        }

        let caps = self.backend.capabilities()?;
        let limits = caps.methods.iter().find(|m| m.method == state.method)
            .ok_or(UndervoltError::Unsupported)?;

        match &state.adjustment {
            Adjustment::OffsetMv(v) | Adjustment::AdaptiveOffsetMv(v) => {
                if *v < limits.min_value || *v > limits.max_value {
                    return Err(UndervoltError::InvalidValue);
                }
                let step = limits.step.max(1) as i32;
                if (*v - limits.min_value) % step != 0 {
                    return Err(UndervoltError::InvalidValue);
                }
            }
            Adjustment::CurveOptimizerAll(v) => {
                if i32::from(*v) < limits.min_value || i32::from(*v) > limits.max_value {
                    return Err(UndervoltError::InvalidValue);
                }
            }
            Adjustment::CurveOptimizerPerCore(values) => {
                if !limits.per_core || values.is_empty() ||
                    values.values().any(|v| i32::from(*v) < limits.min_value || i32::from(*v) > limits.max_value) {
                    return Err(UndervoltError::InvalidValue);
                }
            }
        }
        Ok(())
    }

    /// Transaction: capture the exact prior method+value, apply, and restore
    /// the exact prior state if the backend reports failure.
    pub fn apply_manual(&mut self, name: String, state: AppliedState) -> Result<(), UndervoltError> {
        self.validate(&state)?;
        let previous = self.backend.read_state()?;

        if let Err(_apply_error) = self.backend.apply(&state) {
            return match self.backend.restore(&previous) {
                Ok(()) => Err(UndervoltError::HardwareRejected),
                Err(_) => Err(UndervoltError::RollbackFailed),
            };
        }

        self.profile = Some(UndervoltProfile { name, state, enabled: true });
        Ok(())
    }

    pub fn restore_previous(&mut self, previous: &AppliedState) -> Result<(), UndervoltError> {
        self.backend.restore(previous)
    }

    pub fn save_profile(&self) -> Result<String, UndervoltError> {
        let profile = self.profile.as_ref().ok_or(UndervoltError::Unsupported)?;
        serde_json::to_string_pretty(profile)
            .map_err(|e| UndervoltError::Serialization(e.to_string()))
    }

    pub fn load_profile(json: &str) -> Result<UndervoltProfile, UndervoltError> {
        serde_json::from_str(json)
            .map_err(|e| UndervoltError::Serialization(e.to_string()))
    }
}
