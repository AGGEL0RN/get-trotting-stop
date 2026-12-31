# Building Get Trotting Stop

## Supported release builds

GitHub Actions builds GTS for Windows x64 and Linux x64.

1. Open **Actions → Build GTS**.
2. Select **Run workflow**.
3. Choose the source branch or tag and the application version.
4. Leave **Publish GitHub Release** disabled when you only want to validate builds.
5. Download the Windows and Linux artifacts after the workflow completes.

A GitHub Release is published only when the explicit publish option is enabled for a manual run, or when a version tag is pushed. Rust and Cargo are required on the build runner, not on end-user systems.

## Build locally

Install the stable Rust toolchain, then run:

```bash
cargo check
cargo test
cargo build --release
```

The executable is written to `target/release/`.

## Platform support and limitations

GTS currently targets Windows x64 and Linux x64. The application provides CPU identification and read-only monitoring. Available measurements depend on the operating system, kernel, hardware and exposed sensor interfaces.

The current profile system saves and restores the monitoring refresh interval. It does not yet apply CPU frequency, voltage or power-limit settings.

CPU frequency/voltage control is not implemented. GTS does not write MSRs, change voltage, set CPU frequency, modify power limits or install a kernel driver. Do not treat the disabled CPU Control page as an active hardware-control feature.

Windows CPU temperature and Windows physical package/core mapping are not currently provided by the built-in backend. Linux temperature and frequency availability depend on the active kernel driver and sysfs/hwmon interfaces.

The executable is an application, not a hardware driver. No administrator privileges are required for its current read-only functionality.
