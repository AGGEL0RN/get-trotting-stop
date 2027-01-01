use raw_cpuid::CpuId;

use crate::hardware::{CpuInfo, CpuVendor};

#[cfg(target_arch = "x86_64")]
fn detect_physical_cores(vendor: &CpuVendor) -> Option<usize> {
    // Use architectural CPUID topology fields, and report unknown rather than guess.
    unsafe {
        match vendor {
            CpuVendor::Intel => {
                let max_leaf = std::arch::x86_64::__cpuid(0).eax;
                if max_leaf < 4 { return None; }
                let cache = std::arch::x86_64::__cpuid_count(4, 0);
                if cache.eax & 0x1f == 0 { return None; }
                Some(((cache.eax >> 26) & 0x3f) as usize + 1)
            }
            CpuVendor::Amd => {
                let max_extended = std::arch::x86_64::__cpuid(0x8000_0000).eax;
                if max_extended < 0x8000_0008 { return None; }
                let topology = std::arch::x86_64::__cpuid(0x8000_0008);
                Some((topology.ecx & 0xff) as usize + 1)
            }
            CpuVendor::Unknown(_) => None,
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
fn detect_physical_cores(_vendor: &CpuVendor) -> Option<usize> {
    None
}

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
    let model = cpuid.get_processor_brand_string()
        .map(|brand| brand.as_str().trim().to_string())
        .unwrap_or_else(|| "Unknown CPU".to_string());
    let logical_threads = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1);
    let physical_cores = detect_physical_cores(&vendor);
    CpuInfo { vendor, model, logical_threads, physical_cores }
}
