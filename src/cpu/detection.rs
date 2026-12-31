use raw_cpuid::CpuId;

use crate::hardware::{CpuInfo, CpuVendor};

pub fn detect_cpu() -> CpuInfo {
    let cpuid = CpuId::new();

    let vendor = match cpuid.get_vendor_info() {
        Some(info) => match info.as_str() {
            "GenuineIntel" => CpuVendor::Intel,
            "AuthenticAMD" => CpuVendor::Amd,
            other => CpuVendor::Unknown(other.to_string()),
        },
        None => CpuVendor::Unknown("Unknown".to_string()),
    };

    let model = cpuid
        .get_processor_brand_string()
        .map(|brand| brand.as_str().trim().to_string())
        .unwrap_or_else(|| "Unknown CPU".to_string());

    let logical_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    CpuInfo {
        vendor,
        model,
        logical_threads,
    }
}
