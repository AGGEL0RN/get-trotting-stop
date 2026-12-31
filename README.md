# Get Trotting Stop (GTS)

Cross-platform Rust project for CPU monitoring and, where explicitly supported,
hardware configuration.

## Project status

This repository is an early architecture scaffold. It does **not** currently
provide real voltage/frequency writes or a production kernel driver. Reported
capabilities must come from a concrete backend and must never be inferred from
CPU model alone.

## Build

```bash
cargo check
cargo test
cargo run
```

## Current scope

- Common hardware abstraction layer (HAL).
- CPU vendor/brand detection through CPUID.
- Platform backend selection.
- Linux read-only CPUFreq snapshot scaffold.
- Windows backend scaffold.
- Explicit capability reporting and safety policy types.

Hardware control is intentionally unavailable until a backend has a documented,
validated interface, permission model, and rollback behavior.

## Supported targets

The code is designed for Windows and Linux on x86/x86_64. Actual sensor and
control availability depends on the CPU, firmware, motherboard, OS, and drivers.

## Prebuilt executable

A GitHub Actions workflow is provided in `.github/workflows/build.yml`. After pushing the repository to GitHub, run **Actions → Build GTS** and download the Windows x64 artifact. See [BUILDING.md](BUILDING.md).
