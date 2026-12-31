# Building Get Trotting Stop

## Portable Windows executable

The repository includes a GitHub Actions workflow at
`.github/workflows/build.yml`.

1. Push the repository to GitHub.
2. Open **Actions → Build GTS**.
3. Select **Run workflow**, or push to `main`/`master`.
4. When the workflow finishes, download the
   `get-trotting-stop-windows-x64` artifact.

The artifact contains `get-trotting-stop.exe` and a portable ZIP package.
Rust and Cargo are needed only on the build runner, not on the user's PC.

## Build locally (optional)

Install Rust, then run:

```powershell
cargo check
cargo build --release
```

The Windows executable is written to:

```text
target\release\get-trotting-stop.exe
```

## Important

This scaffold currently builds the application shell only. It does not yet
implement real CPU voltage/frequency control or a production hardware driver.
The executable is not a driver and should not require administrator privileges
for its current placeholder UI.

The workflow currently targets Windows x64 and Linux x64. Windows 8.1 support
needs a separately tested compatibility target and dependency/runtime review;
it is not claimed by this initial workflow.
