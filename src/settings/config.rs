use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub refresh_interval_ms: u64,
    pub ram_target_mb: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self { refresh_interval_ms: 1000, ram_target_mb: 50 }
    }
}
