# Building Get Trotting Stop

## Release builds

GitHub Actions builds GTS for Windows x64 and Linux x64.

1. Open **Actions → Build GTS**.
2. Select **Run workflow**.
3. Set the source ref to the branch or tag to build.
4. Set the release version (for example, `v0.2.0`).
5. Keep **Publish GitHub Release** disabled for validation builds. Enable it only when the source has passed both platform jobs and the release notes file exists.

The workflow runs `cargo test --all-targets`, builds both platforms, packages portable ZIP files and optionally publishes a GitHub Release.

## Local build

```bash
cargo check
cargo test --all-targets
cargo build --release
```

## Administrator permissions

- Windows builds request elevation through the standard UAC prompt at startup. If the prompt is declined, GTS continues without elevation and hardware sensors or system operations requiring administrator access may be unavailable.
- Linux builds do not automatically elevate. Hardware interfaces requiring root permissions may remain unavailable in a normal user session; avoid running the full graphical application as root unless necessary.

## Platform support and limitations

GTS targets Windows x64 and Linux x64. Read-only monitoring does not require administrator privileges. Hardware readings depend on the operating system, CPU, drivers and exposed interfaces.

- Windows: overall and per-logical-processor load, estimated effective frequency and a reported-frequency fallback. Windows CPU temperature and physical core topology are not currently guaranteed by the built-in backend.
- Linux: per-logical-processor load, frequency where CPUFreq is exposed, physical package/core IDs from sysfs, and temperature where a recognized hwmon driver exposes it.
- Linux CPU frequency limit control uses writable CPUFreq policy files and normally requires root privileges. The kernel driver may reject unsupported values; GTS validates ranges and attempts rollback after a failed multi-step update.
- Windows CPU frequency in MHz is not directly controlled. Do not interpret Windows power-plan percentage limits as a fixed MHz frequency.
- Voltage control and power-limit control are not implemented. GTS does not write MSRs or install a kernel driver.

## Updating

GTS checks the latest GitHub Release and provides the release notes and platform download link. The current portable release flow does not replace a running executable automatically; close GTS before replacing it with the downloaded package.
