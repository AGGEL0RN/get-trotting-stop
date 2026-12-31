# Get Trotting Stop (GTS)

Open-source Rust application for CPU identification, monitoring and future hardware management on Windows and Linux.

## Current status — 0.2.0

GTS 0.2 adds a read-only Hardware Abstraction Layer:

- CPU vendor, brand string and visible logical processor count.
- Linux: CPU frequency through CPUFreq sysfs where exposed, per-logical-CPU frequency readings, utilization from `/proc/stat`, and CPU temperatures from recognized hwmon drivers.
- Windows: system-wide CPU utilization using the documented `GetSystemTimes` API.
- Metric-source metadata distinguishes hardware-reported CPUFreq values from scaling-governor values.
- Capability reporting distinguishes monitoring support from hardware control.

## Limitations

- This version is monitoring-only. It does not write MSRs, change voltage, set CPU frequency, change power limits, or install a kernel driver.
- Windows CPU frequency and temperature are not reported yet.
- Linux metrics depend on the active kernel driver and exposed sysfs/hwmon interfaces. `scaling_cur_freq` is a scaling-driver value and may not equal instantaneous hardware frequency.
- CPU temperature is reported only when a recognized CPU hwmon driver is available.
- The first utilization sample initializes counters; a percentage appears after the next refresh interval.

## Build and test

Requirements: Rust toolchain with Cargo.

```bash
cargo build --release
cargo test
```

See [BUILDING.md](BUILDING.md).

## Roadmap

1. Read-only HAL and monitoring (0.2).
2. Better CPU topology and platform capability detection.
3. Read-only power/thermal telemetry where supported.
4. Separately reviewed, capability-gated control backends with state capture, validation, timeouts and rollback.

Features are not advertised as supported until implemented and verified.
