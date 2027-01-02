# Building Get Trotting Stop

## Release builds

GitHub Actions builds GTS for Windows x64 and Linux x64.

1. Open **Actions → Build GTS**.
2. Select **Run workflow**.
3. Set the source ref to the branch or tag to build.
4. Set the release version (for example, `v0.2.1`).
5. Keep **Publish GitHub Release** disabled for validation builds. Enable it only when the source has passed both platform jobs and the release notes file exists.

The workflow runs `cargo test --all-targets`, builds both platforms, packages portable ZIP files and optionally publishes a GitHub Release. Windows packaging also publishes the self-contained `GTS-SensorBridge.exe` using the .NET 8 SDK; it is bundled beside GTS in the Windows ZIP.

## Local build

```bash
cargo check
cargo test --all-targets
cargo build --release
```

### Windows CPU temperature helper

The Windows package includes `GTS-SensorBridge.exe`, a small .NET 8 process using LibreHardwareMonitorLib 0.9.6. It prefers CPU Package/Tctl/Tdie readings and falls back to the average of available CPU core temperature sensors. If no CPU temperature sensor is exposed, the UI remains at N/A rather than substituting an unrelated ACPI thermal-zone value. To build the helper manually:

```powershell
dotnet publish sensor-bridge/SensorBridge.csproj -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -o sensor-bridge/publish
```

Copy `sensor-bridge/publish/GTS-SensorBridge.exe` into the same directory as `get-trotting-stop.exe`.

## Administrator permissions

- Windows builds request elevation through the standard UAC prompt at startup. If the prompt is declined, GTS continues without elevation and hardware sensors or system operations requiring administrator access may be unavailable.
- Linux builds do not automatically elevate. Hardware interfaces requiring root permissions may remain unavailable in a normal user session; avoid running the full graphical application as root unless necessary.

## Platform support and limitations

GTS targets Windows x64 and Linux x64. Read-only monitoring does not require administrator privileges. Hardware readings depend on the operating system, CPU, drivers and exposed interfaces.

- Windows: overall and per-logical-processor load, estimated effective frequency and a reported-frequency fallback. CPU temperature is read by the bundled LibreHardwareMonitor bridge when a supported CPU sensor is accessible; availability still depends on CPU, firmware, driver and permissions.
- Linux: per-logical-processor load, frequency where CPUFreq is exposed, physical package/core IDs from sysfs, and temperature where a recognized hwmon driver exposes it.
- Linux CPU frequency limit control uses writable CPUFreq policy files and normally requires root privileges. The kernel driver may reject unsupported values; GTS validates ranges and attempts rollback after a failed multi-step update.
- Windows CPU frequency in MHz is not directly controlled. Do not interpret Windows power-plan percentage limits as a fixed MHz frequency.
- Voltage control and power-limit control are not implemented. GTS does not write MSRs or install a kernel driver.

## Updating

GTS checks the latest GitHub Release and provides the release notes and platform download link. The current portable release flow does not replace a running executable automatically; close GTS before replacing it with the downloaded package.
