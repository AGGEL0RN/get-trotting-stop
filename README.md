# Get Trotting Stop (GTS)

Open-source Rust application for CPU identification and read-only monitoring on Windows and Linux.

## Current status — 0.1.5

### Monitoring

- CPU vendor and processor brand detection.
- Logical processor count detection.
- Linux: physical package and core identifiers are read from CPU topology sysfs when exposed.
- Windows: logical processor telemetry is available; physical package/core mapping is not yet implemented.
- Windows: overall CPU utilization using `GetSystemTimes`.
- Windows: per-logical-processor utilization using `NtQuerySystemInformation` processor performance counters.
- Windows: effective CPU frequency estimate using the Processor Performance performance counter, with a reported-frequency fallback from Windows Power Information.
- Linux: per-logical-processor utilization from `/proc/stat`.
- Linux: CPU frequency through CPUFreq sysfs where exposed.
- Linux: CPU temperature from recognized hwmon drivers.
- Configurable monitoring refresh interval: 250 ms, 500 ms, 1, 2 or 5 seconds; the selected interval is saved between launches.
- Persistent user profiles for the currently supported monitoring setting (refresh interval), with create, apply and delete actions. The active profile is restored on startup.

## Measurement notes and limitations

- Windows effective frequency is an estimate based on the Windows Processor Performance counter and a reference frequency. It is not a direct instantaneous hardware-register reading.
- Windows per-logical-processor load is calculated from deltas between processor performance counter samples. The first sample establishes a baseline.
- Windows CPU temperature is not currently reported by the built-in backend.
- Linux `scaling_cur_freq` is a scaling-driver value and may differ from instantaneous hardware frequency. `cpuinfo_cur_freq` is preferred when available.
- Linux temperature and frequency availability depend on the active kernel driver and exposed sysfs/hwmon interfaces.
- GTS remains read-only. It does not write MSRs, change voltage, set CPU frequency, change power limits, or install a kernel driver.
- Hardware control is intentionally not advertised until platform-specific mechanisms, capability checks, state capture, validation, timeouts and rollback are implemented.

## Build and test

Requirements: Rust toolchain with Cargo.

```bash
cargo build --release
cargo test
```

See [BUILDING.md](BUILDING.md).

## Roadmap

1. Read-only monitoring and CPU identification.
2. More complete CPU topology and capability detection.
3. Read-only power and thermal telemetry where supported.
4. Separately reviewed, capability-gated control backends with state capture, validation, timeouts and rollback.

Features are not advertised as supported until implemented and verified.
