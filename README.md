# WeMod Pro Unlocker

A Windows utility that patches a local Wand or WeMod installation to enable Pro features. It ships as a single small executable that locates the installation, applies the patches, and repacks the application resources.

## Requirements

- Windows 10 or later (x64)
- Wand or WeMod installed from the official source: [wand.com](https://wand.com)
- The application started and signed in at least once

## Usage

1. Install Wand or WeMod from the official website and sign in.
2. Download `wemod-pro-unlocker-windows-x64.zip` from the [latest release](https://github.com/Allain-afk/wemod-pro-unlocker/releases/latest).
3. Extract the archive and run `wemod-pro-unlocker.exe`.
4. Start Wand or WeMod again. Pro features are enabled.

The tool stops any running Wand/WeMod processes, selects the newest complete installation, backs up the original `app.asar`, applies the patches, and repacks the resources. Progress and errors are printed to the console.

The original bundle is preserved as `app.asar.old` in the application's `resources` folder.

### Keeping it patched

Wand and WeMod install updates in a new `app-<version>` folder, which is unpatched. Run `wemod-pro-unlocker.exe` again after every application update; it automatically targets the newest installed version.

On startup the tool also checks GitHub for a newer unlocker release and replaces itself if one is available. Use `--offline` or `--no-update` to skip this check.

## Command-line options

| Option | Description | Example |
|---|---|---|
| `--wemod-dir <path>` | Wand/WeMod installation directory. By default `%LOCALAPPDATA%\Wand` is checked first, then `%LOCALAPPDATA%\WeMod`; a folder is only used when it contains a complete `app-*\resources\app.asar` installation. | `--wemod-dir "D:\Games\Wand"` |
| `--wemod-version <version>` | Patch a specific installed version instead of the newest one. | `--wemod-version "12.41.1"` |
| `--account <json>` | Override the account metadata written by the patch. | `--account "username:'pro',email:'test@test.com'"` |
| `--creator` | Also enable creator mode. | `--creator` |
| `--no-update`, `--offline` | Skip the unlocker update check. | `--offline` |
| `--pause` | Always wait for Enter before exiting. | `--pause` |
| `--no-pause` | Never wait for Enter before exiting, for use in scripts. | `--no-pause` |
| `-v`, `--version` | Print the unlocker version and exit. | `--version` |
| `-h`, `--help` | Print usage and exit. | `--help` |

When launched by double-clicking, the tool keeps its console window open so the output can be read; when run from an existing terminal it exits normally. A self-update exits immediately so the updater can replace the executable.

## Repository layout

- `cli/` - Rust CLI that patches the application files and assets.
- `updater/` - Go updater embedded into the CLI; it downloads a newer unlocker from GitHub Releases and replaces the running executable.
- `build.ps1`, `build.bat` - local build scripts producing the release archive in `dist/`.
- `.github/workflows/release.yml` - CI pipeline that builds and publishes releases.

## Building from source

### Prerequisites

- Rust toolchain (stable, 1.65 or newer) via [rustup.rs](https://rustup.rs)
- Go 1.19 or newer via [go.dev](https://go.dev/dl)
- PowerShell 5.1 or newer (or PowerShell 7)

### Automated build

From the repository root:

```powershell
.\build.ps1
```

or, from Command Prompt:

```cmd
build.bat
```

The output is `dist/wemod-pro-unlocker-windows-x64.zip`, containing `wemod-pro-unlocker.exe` and `updater.exe`.

`build.ps1` builds the Go updater first and copies it to `cli/bin/wemod-pro-unlocker-updater.exe`, which the CLI embeds via `include_bytes!`. Two switches are available:

- `-NoUpdaterSync` - keep the committed embedded updater instead of rebuilding it.
- `-RunTests` - run both test suites before building.

### Manual build

Build the updater first so the CLI embeds the current version:

```cmd
cd updater
go build -trimpath -ldflags="-s -w" -o ..\dist\updater.exe .
copy ..\dist\updater.exe ..\cli\bin\wemod-pro-unlocker-updater.exe
```

Then build the CLI:

```cmd
cd cli
cargo build --release
```

The binary is written to `cli/target/release/wemod-pro-unlocker.exe`.

### Tests

```cmd
cargo test --manifest-path cli/Cargo.toml
cd updater && go test ./...
```

## Releases

The workflow in [`.github/workflows/release.yml`](.github/workflows/release.yml) runs on a version tag or manually from the Actions tab.

```cmd
git tag v1.0.4
git push origin v1.0.4
```

The pipeline runs both test suites, builds the updater and CLI, packages the ZIP archive, and publishes it as a GitHub Release together with the individual executables.

## License

Distributed under the MIT License. See [LICENSE](LICENSE) for details.
