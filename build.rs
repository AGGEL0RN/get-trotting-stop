use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=sensor-bridge/publish/GTS-SensorBridge.exe");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by Cargo"));
    let destination = out.join("GTS-SensorBridge.exe");

    #[cfg(target_os = "windows")]
    {
        let source = PathBuf::from("sensor-bridge/publish/GTS-SensorBridge.exe");
        if source.is_file() {
            fs::copy(&source, &destination).expect("copy CPU sensor bridge into build output");
        } else {
            // Keep local Rust-only builds possible; temperature support will report unavailable.
            fs::write(&destination, []).expect("write empty sensor bridge placeholder");
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        fs::write(&destination, []).expect("write empty sensor bridge placeholder");
    }
}
