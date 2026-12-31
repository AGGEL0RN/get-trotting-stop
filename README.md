# Get Trotting Stop (GTS)

Open-source Rust application for CPU identification, monitoring and capability-gated CPU frequency limit control on Windows and Linux.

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
- Linux: minimum and maximum CPU frequency limits can be changed through the kernel CPUFreq interface when the driver exposes writable policy controls. Requested values are checked against hardware-reported limits.

## Measurement notes and limitations

- Windows effective frequency is an estimate based on the Windows Processor Performance counter and a reference frequency. It is not a direct instantaneous hardware-register reading.
- Windows per-logical-processor load is calculated from deltas between processor performance counter samples. The first sample establishes a baseline.
- Windows CPU temperature is not currently reported by the built-in backend.
- Linux `scaling_cur_freq` is a scaling-driver value and may differ from instantaneous hardware frequency. `cpuinfo_cur_freq` is preferred when available.
- Linux temperature and frequency availability depend on the active kernel driver and exposed sysfs/hwmon interfaces.
- Linux CPU frequency limit control requires permission to write the CPUFreq policy files (normally root/administrator privileges). The kernel driver may reject unsupported or unavailable values; GTS reports the error and attempts to restore the previous limits if a multi-step update fails.
- Windows CPU frequency limit control is not implemented yet. GTS does not write MSRs, change voltage, alter power limits or install a kernel driver.

## Build and test

Requirements: Rust toolchain with Cargo.

```bash
cargo build --release
cargo test
```

See [BUILDING.md](BUILDING.md).

## Roadmap

1. Complete cross-platform CPU monitoring and topology reporting.
2. Windows CPU frequency policy controls through a validated power-plan backend.
3. Read-only power and thermal telemetry where supported.
4. Expand profiles to include supported CPU frequency policies.

Features are not advertised as supported until implemented and verified.
