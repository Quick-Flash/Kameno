# supren-build

Build system library for the Supren RP2350 project. This crate contains all the build, deploy, test, and analysis functionality extracted from `xtask` to enable code reuse in both CLI and GUI tools.

## Purpose

This crate was created to:
- **Share build logic** between the `xtask` CLI tool and future GUI applications
- **Centralize device management** (USB bootloader triggering, device detection)
- **Enable programmatic builds** without shelling out to cargo xtask

## Modules

### `build`
Core build operations for the embedded firmware.

**Functions:**
- `build(project_root: &Path, release: bool)` - Build firmware in debug or release mode
- `clean(project_root: &Path)` - Clean build artifacts
- `clippy(project_root: &Path)` - Run clippy on all packages
- `test(project_root: &Path)` - Run tests on testable packages
- `fmt(project_root: &Path)` - Run cargo fmt
- `run_command(...)` - Low-level command execution helper

### `deploy`
Firmware deployment to RP2350 devices.

**Functions:**
- `deploy(project_root: &Path)` - Deploy UF2 to connected device
  - Automatically detects device in BOOTSEL mode
  - Attempts USB bootloader trigger if device is running
  - Waits up to 30 seconds for device to appear

### `device`
Device detection and bootloader management.

**Functions:**
- `find_rp2350_mount()` - Find mounted RP2350 device (cross-platform)
- `try_usb_bootloader()` - Trigger bootloader via 1200-baud USB CDC trick

### `analyze`
Memory usage analysis and reporting.

**Functions:**
- `analyze(project_root: &Path)` - Parse memory.x and memory.map, print summary

### `license_checker`
Verify all .rs files contain the correct MPL-2.0 license header.

**Functions:**
- `check_licenses(project_root: &Path)` - Scan all Rust files for proper license headers

## Usage Example

```rust
use supren_build::{build, deploy, analyze, DynError};
use std::path::Path;

fn build_and_deploy(project_root: &Path) -> Result<(), DynError> {
    // Build release firmware
    build(project_root, true)?;
    
    // Analyze memory usage
    analyze(project_root)?;
    
    // Deploy to device
    deploy(project_root)?;
    
    Ok(())
}
```

## Future GUI Integration

When building a GUI application:

1. Add `supren-build` as a dependency
2. Add `supren-protocol` for device communication
3. Call build/deploy functions from GUI event handlers
4. Use protocol to communicate with running device

```toml
[dependencies]
supren-build = { path = "../supren-build" }
supren-protocol = { path = "../supren/crates/supren-protocol" }
```

## Platform Support

- **Windows**: Drive letter scanning for device detection
- **macOS**: /Volumes scanning for device detection
- **Linux**: /proc/mounts parsing + udisksctl integration

## Testing

The crate includes comprehensive unit tests covering:
- **build**: Error handling, target triple validation
- **analyze**: Memory size formatting and address parsing
- **deploy**: Deployment timing constants
- **device**: USB constants and device detection logic
- **license_checker**: Path filtering and license header validation

Run tests:
```bash
cargo test -p supren-build
```

Or via xtask (tests all packages including supren-build):
```bash
cargo xtask test
```

## License

MPL-2.0
