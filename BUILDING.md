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

GTS currently targets Windows x64 and Linux x64. The application provides CPU identification and monitoring. Linux can also change the minimum and maximum CPU frequency limits when a writable CPUFreq policy is exposed. Available measurements and controls depend on the operating system, kernel, hardware and exposed interfaces.

The current profile system saves and restores the monitoring refresh interval. It does not yet apply CPU frequency, voltage or power-limit settings.

Linux CPU frequency limit control uses the kernel CPUFreq policy files for CPU 0's policy (typically shared by the CPUs in that policy). It validates requested values against the hardware-reported minimum and maximum. Writing these files normally requires root privileges. If a write fails, GTS attempts to restore the previous limits.

Windows CPU frequency control is not implemented yet. Voltage control and power-limit control are not implemented on either platform. GTS does not write MSRs or install a kernel driver.

Windows CPU temperature and Windows physical package/core mapping are not currently provided by the built-in backend. Linux temperature and frequency availability depend on the active kernel driver and sysfs/hwmon interfaces.

The executable is an application, not a hardware driver. Read-only monitoring does not require administrator privileges. Applying Linux CPUFreq limits normally requires root privileges; without them, GTS displays the system permission error.
