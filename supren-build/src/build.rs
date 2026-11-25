/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

pub type DynError = Box<dyn std::error::Error>;

pub(crate) const TARGET_TRIPLE: &str = "thumbv8m.main-none-eabihf";
/// Target for one synchronous function frame on either executor core.
///
/// This is a progress target, not executor stack size. Async future storage
/// and static game storage do not count here. Keep report non-fatal while
/// large frames are being removed incrementally.
const STACK_FRAME_GOAL_BYTES: usize = 8 * 1024;

fn report_stack_frames(elf_path: &Path) {
    let output = match Command::new("llvm-objdump")
        .args(["-d", "--demangle"])
        .arg(elf_path)
        .output()
    {
        Ok(output) if output.status.success() => output,
        _ => {
            println!("  (llvm-objdump unavailable; stack report skipped)");
            return;
        }
    };

    let text = String::from_utf8_lossy(&output.stdout);
    let mut symbol = "<unknown>";
    let mut frames = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let is_symbol_line = trimmed.split_whitespace().next().is_some_and(|word| {
            word.trim_end_matches(':')
                .chars()
                .all(|c| c.is_ascii_hexdigit())
        });
        if is_symbol_line
            && let Some(start) = line.find('<')
            && let Some(end) = line[start..].find(">:")
        {
            symbol = &line[start..start + end + 1];
        }
        let Some(marker) = line.find("sub.w") else {
            continue;
        };
        let Some(operands) = line[marker + "sub.w".len()..]
            .trim_start()
            .strip_prefix("sp, sp, #0x")
        else {
            continue;
        };
        let digits = operands;
        let hex = digits.split_whitespace().next().unwrap_or_default();
        if let Ok(bytes) = usize::from_str_radix(hex, 16) {
            let address = line.split(':').next().unwrap_or_default().trim();
            frames.push((bytes, address.to_string(), symbol.to_string()));
        }
    }
    frames.sort_by_key(|(bytes, _, _)| std::cmp::Reverse(*bytes));
    let over_goal = frames
        .iter()
        .filter(|(bytes, _, _)| *bytes > STACK_FRAME_GOAL_BYTES)
        .count();
    let max_frame = frames.first().map_or(0, |(bytes, _, _)| *bytes);
    println!(
        "Stack frame report (explicit sp reservations; goal <= {} bytes):",
        STACK_FRAME_GOAL_BYTES
    );
    println!("  max frame: {} bytes", max_frame);
    println!("  {} frames over goal", over_goal);
    for (bytes, address, symbol) in frames.into_iter().take(20) {
        let marker = if bytes > STACK_FRAME_GOAL_BYTES {
            " OVER"
        } else {
            ""
        };
        println!("  {:>6} bytes {:>10}{} {}", bytes, address, marker, symbol);
    }
}

/// Like `run_command`, but captures output and shows it only on failure.
pub fn run_command_quiet<I, S>(
    program: &str,
    args: I,
    working_dir: &Path,
    env_vars: &[(&str, &str)],
) -> Result<(), DynError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let mut cmd = Command::new(program);
    cmd.current_dir(working_dir).args(args);
    for (key, value) in env_vars {
        cmd.env(key, value);
    }
    let output = cmd.output()?;
    if !output.status.success() {
        eprintln!("{}", String::from_utf8_lossy(&output.stdout));
        eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        return Err(format!("Command `{program}` failed with status {:?}", output.status).into());
    }
    Ok(())
}

pub fn run_command<I, S>(
    program: &str,
    args: I,
    working_dir: &Path,
    env_vars: &[(&str, &str)],
) -> Result<(), DynError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr> + std::fmt::Debug,
{
    let args_vec: Vec<String> = args
        .into_iter()
        .map(|a| a.as_ref().to_string_lossy().into_owned())
        .collect();

    if !env_vars.is_empty() {
        let env_str: Vec<String> = env_vars
            .iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect();
        println!("▶ Environment: {}", env_str.join(" "));
    }
    println!("▶ Running: {} {}", program, args_vec.join(" "));

    let mut cmd = Command::new(program);
    cmd.current_dir(working_dir)
        .args(&args_vec)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());

    for (key, value) in env_vars {
        cmd.env(key, value);
    }

    let status = cmd.status()?;

    if !status.success() {
        return Err(format!("Command `{}` failed with status {:?}", program, status).into());
    }

    Ok(())
}

/// Log environment for builds with a defmt transport. defmt 1.0 defaults to
/// Error-only when DEFMT_LOG is unset (info!/debug!/trace! compile to no-ops);
/// enable info reports without hot-path trace logging. The RTT buffer is
/// raised from defmt-rtt's 1 KB default because diagnostics builds use
/// non-blocking RTT, which drops (and can corrupt) output once a full DIAG
/// group outpaces the host's reads.
const DEFMT_ENV: &[(&str, &str)] = &[("DEFMT_LOG", "info"), ("DEFMT_RTT_BUFFER_SIZE", "8192")];

fn diagnostics_enabled() -> bool {
    std::env::var("SUPREN_DIAGNOSTICS").is_ok_and(|value| value == "1")
}

fn diagnostic_features(features: &str, enabled: bool) -> Result<String, DynError> {
    if !enabled {
        return Ok(features.to_owned());
    }
    if !features
        .split(',')
        .any(|f| matches!(f, "defmt-rtt-transport" | "defmt-over-usb"))
    {
        return Err(
            "SUPREN_DIAGNOSTICS=1 requires SUPREN_DEFMT_TRANSPORT=defmt-rtt or defmt-over-usb"
                .into(),
        );
    }
    Ok(format!("{features},diagnostics"))
}

pub fn build(project_root: &Path, release: bool, features: &str) -> Result<(), DynError> {
    let transport = std::env::var("SUPREN_DEFMT_TRANSPORT").unwrap_or_default();
    build_with_options(
        project_root,
        release,
        features,
        &transport,
        diagnostics_enabled(),
    )
}

/// Build release diagnostics for RTT without changing process environment.
pub fn build_diagnostics(project_root: &Path) -> Result<(), DynError> {
    build_with_options(
        project_root,
        true,
        "board-feather-rp2350",
        "defmt-rtt",
        true,
    )
}

/// Build release diagnostics for the existing USB log transport.
pub fn build_diagnostics_usb(project_root: &Path) -> Result<(), DynError> {
    build_with_options(
        project_root,
        true,
        "board-feather-rp2350",
        "defmt-over-usb",
        true,
    )
}

fn firmware_features(
    features: &str,
    transport: &str,
    diagnostics: bool,
) -> Result<String, DynError> {
    let features = match transport {
        "defmt-over-usb" if !features.contains("defmt-over-usb") => {
            format!("{},defmt-over-usb", features)
        }
        "defmt-rtt" if !features.contains("defmt-rtt-transport") => {
            format!("{},defmt-rtt-transport", features)
        }
        _ => features.to_string(),
    };
    let features = scheduler_features(
        &features,
        std::env::var("SUPREN_STATIC_SCHEDULER").as_deref() == Ok("1"),
    );
    let features = configured_runtime_features(&features)?;
    diagnostic_features(&features, diagnostics)
}

fn runtime_features(
    features: &str,
    notify: &str,
    finish: &str,
    startup: &str,
) -> Result<String, DynError> {
    let mut result = features.to_owned();
    for (value, baseline, optimized, feature, variable) in [
        (
            notify,
            "generic",
            "broadcast",
            "static-worker-broadcast",
            "SUPREN_STATIC_NOTIFY",
        ),
        (
            finish,
            "live",
            "direct",
            "static-direct-finish",
            "SUPREN_STATIC_FINISH",
        ),
        (
            startup,
            "static",
            "stack",
            "stack-startup",
            "SUPREN_BOOT_STORAGE",
        ),
    ] {
        if value == optimized {
            if !result.split(',').any(|known| known == feature) {
                result.push(',');
                result.push_str(feature);
            }
        } else if value != baseline {
            return Err(format!("{variable} must be {baseline} or {optimized}").into());
        }
    }
    Ok(result)
}

fn configured_runtime_features(features: &str) -> Result<String, DynError> {
    let features = runtime_features(
        features,
        &std::env::var("SUPREN_STATIC_NOTIFY").unwrap_or_else(|_| "generic".into()),
        &std::env::var("SUPREN_STATIC_FINISH").unwrap_or_else(|_| "live".into()),
        &std::env::var("SUPREN_BOOT_STORAGE").unwrap_or_else(|_| "static".into()),
    )?;
    static_task_features(
        &features,
        &std::env::var("SUPREN_STATIC_TRACE").unwrap_or_else(|_| "generic".into()),
        &std::env::var("SUPREN_TASK_STORAGE").unwrap_or_else(|_| "image".into()),
        &std::env::var("SUPREN_STATIC_SIGNALS").unwrap_or_else(|_| "generic".into()),
    )
}

fn static_task_features(
    features: &str,
    trace: &str,
    storage: &str,
    signals: &str,
) -> Result<String, DynError> {
    let mut result = features.to_owned();
    for (value, baseline, optimized, feature, variable) in [
        (
            trace,
            "generic",
            "context",
            "static-trace-context",
            "SUPREN_STATIC_TRACE",
        ),
        (
            storage,
            "image",
            "zero",
            "static-zero-init",
            "SUPREN_TASK_STORAGE",
        ),
        (
            signals,
            "generic",
            "fixed",
            "fixed-task-signals",
            "SUPREN_STATIC_SIGNALS",
        ),
    ] {
        if value == optimized {
            if !result.split(',').any(|known| known == feature) {
                result.push(',');
                result.push_str(feature);
            }
        } else if value != baseline {
            return Err(format!("{variable} must be {baseline} or {optimized}").into());
        }
    }
    Ok(result)
}

fn scheduler_features(features: &str, enabled: bool) -> String {
    if enabled
        && !features
            .split(',')
            .any(|feature| feature == "static-scheduler")
    {
        format!("{features},static-scheduler")
    } else {
        features.to_owned()
    }
}

/// Build firmware exactly as `build(.., release = true, ..)` would, honoring
/// SUPREN_DEFMT_TRANSPORT and SUPREN_DIAGNOSTICS, but in `panic-check`
/// profile: release codegen with DWARF retained. Returns ELF path.
pub fn build_panic_check_elf(
    project_root: &Path,
    features: &str,
) -> Result<std::path::PathBuf, DynError> {
    let transport = std::env::var("SUPREN_DEFMT_TRANSPORT").unwrap_or_default();
    let features = firmware_features(features, &transport, diagnostics_enabled())?;
    let env_vars: &[(&str, &str)] = if transport.is_empty() { &[] } else { DEFMT_ENV };
    run_command_quiet(
        "cargo",
        [
            "build",
            "-Z",
            "build-std=core",
            "-p",
            "supren",
            "--target",
            TARGET_TRIPLE,
            "--no-default-features",
            "--features",
            &features,
            "--profile",
            "panic-check",
        ],
        project_root,
        env_vars,
    )?;
    Ok(project_root
        .join("target")
        .join(TARGET_TRIPLE)
        .join("panic-check")
        .join("supren"))
}

fn build_with_options(
    project_root: &Path,
    release: bool,
    features: &str,
    transport: &str,
    diagnostics: bool,
) -> Result<(), DynError> {
    let features = firmware_features(features, transport, diagnostics)?;

    let mut build_args = vec![
        "build".to_string(),
        "-Z".to_string(),
        "build-std=core".to_string(),
        "-p".to_string(),
        "supren".to_string(),
        "--target".to_string(),
        TARGET_TRIPLE.to_string(),
        "--no-default-features".to_string(),
        "--features".to_string(),
        features,
    ];
    if release {
        build_args.push("--release".to_string());
        // defmt host-side decoding needs .symtab; strip=true removes it entirely.
        // Override to strip="debuginfo" (drops DWARF, keeps symbol table) only for
        // defmt builds. UF2 size is unaffected — elf2uf2-rs only copies loadable sections.
        if !transport.is_empty() {
            build_args.extend_from_slice(&[
                "--config".to_string(),
                "profile.release.strip=\"debuginfo\"".to_string(),
            ]);
        }
    }

    let env_vars: &[(&str, &str)] = if !transport.is_empty() {
        DEFMT_ENV
    } else {
        &[]
    };

    run_command("cargo", build_args, project_root, env_vars)?;
    println!("✓ Build completed successfully");

    let elf_path = project_root
        .join("target")
        .join(TARGET_TRIPLE)
        .join(if release { "release" } else { "debug" })
        .join("supren");

    let uf2_output = project_root.join("supren.uf2");

    crate::ram_code::check(&elf_path, &project_root.join("memory.map"))?;
    report_stack_frames(&elf_path);

    run_command(
        "elf2uf2-rs",
        [
            "convert",
            "-f",
            "rp2xxx-absolute",
            elf_path.to_str().unwrap(),
            uf2_output.to_str().unwrap(),
        ],
        project_root,
        &[],
    )?;
    println!("✓ elf2uf2-rs UF2 conversion completed successfully");

    Ok(())
}

fn require_probe_rs_031(project_root: &Path) -> Result<(), DynError> {
    let output = Command::new("probe-rs")
        .arg("--version")
        .current_dir(project_root)
        .output()
        .map_err(|error| {
            format!(
                "probe-rs 0.31.0 is required; install it with \
                 `cargo install probe-rs-tools --version 0.31.0 --locked`: {error}"
            )
        })?;

    let version = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() || !version.starts_with("probe-rs 0.31.0 ") {
        return Err(format!(
            "probe-rs 0.31.0 is required; found `{}`. Install it with \
             `cargo install probe-rs-tools --version 0.31.0 --locked`",
            version.trim()
        )
        .into());
    }

    Ok(())
}

/// Flashes over SWD and attaches an RTT session through probe-rs 0.31.0.
/// Version 0.32.x loses SWD partway through this 2+ MiB RP235x image.
pub fn run_probe(project_root: &Path, release: bool) -> Result<(), DynError> {
    run_probe_with_options(project_root, release, diagnostics_enabled())
}

/// Flash release diagnostic firmware and start RTT capture.
pub fn run_diagnostics(project_root: &Path) -> Result<(), DynError> {
    run_probe_with_options(project_root, true, true)
}

fn probe_args(command: &str, release: bool, diagnostics: bool) -> Result<Vec<String>, DynError> {
    let mut args = vec![
        command.to_string(),
        "-Z".to_string(),
        "build-std=core".to_string(),
        "-p".to_string(),
        "supren".to_string(),
        "--target".to_string(),
        TARGET_TRIPLE.to_string(),
        "--no-default-features".to_string(),
        "--features".to_string(),
        firmware_features("board-feather-rp2350,defmt-rtt-transport", "", diagnostics)?,
    ];
    if release {
        args.push("--profile".to_string());
        args.push("probe-release".to_string());
    }
    Ok(args)
}

/// Build probe firmware ELF (symbols + DWARF) and return its path. Release
/// variant uses `probe-release`: same codegen as `release`, debug info kept.
pub fn build_probe_elf(
    project_root: &Path,
    release: bool,
    diagnostics: bool,
) -> Result<std::path::PathBuf, DynError> {
    let build_args = probe_args("build", release, diagnostics)?;
    run_command("cargo", build_args, project_root, DEFMT_ENV)?;
    let elf = probe_elf_path(project_root, release);
    crate::ram_code::check(&elf, &project_root.join("memory.map"))?;
    Ok(elf)
}

/// Release probe ELF (RTT logging), built with cargo's output shown only on
/// failure. For tools that print their own minimal report and then detach:
/// RTT is non-blocking, so the radio keeps running without the probe.
pub fn build_probe_release_elf_quiet(project_root: &Path) -> Result<std::path::PathBuf, DynError> {
    require_probe_rs_031(project_root)?;
    let mut args = probe_args("build", true, false)?;
    if let Some(features) = args
        .iter_mut()
        .find(|arg| arg.contains("defmt-rtt-transport"))
    {
        features.push_str(",rtt-nonblocking,gb-diagnostics,nes-diagnostics");
    }
    run_command_quiet("cargo", args, project_root, DEFMT_ENV)?;
    let elf = probe_elf_path(project_root, true);
    crate::ram_code::check(&elf, &project_root.join("memory.map"))?;
    Ok(elf)
}

/// Checked-in ELF built from `supren-build/tests/fixtures/panic_fixture`.
pub const PANIC_FIXTURE_ELF: &str = "supren-build/tests/fixtures/panic_fixture.elf";

/// Build the `no-panic` detector fixture the way the firmware is built:
/// `-Z build-std=core`, `panic = "immediate-abort"`, release codegen, function
/// merging off, DWARF kept. Returns the ELF path. Tests need genuine
/// immediate-abort codegen: prebuilt `core` panics through a handler instead
/// of lowering to traps, which is not the shape the detector must recognize.
pub fn build_panic_fixture(project_root: &Path) -> Result<std::path::PathBuf, DynError> {
    let fixture = project_root.join("supren-build/tests/fixtures/panic_fixture");
    let target_dir = project_root.join("target").join("panic_fixture");
    // RUSTFLAGS replaces the firmware's flags from .cargo/config.toml, which
    // would otherwise demand its linker scripts.
    let rustflags = format!(
        "-C linker=rust-lld -C linker-flavor=ld.lld -C link-arg=-Ttext=0x10000000 \
         -C link-arg=--entry=_start -C link-arg=--gc-sections -C relocation-model=static \
         -Zmerge-functions=disabled --remap-path-prefix={}=/panic_fixture",
        fixture.display()
    );
    run_command_quiet(
        "cargo",
        [
            "build",
            "-Z",
            "build-std=core",
            "--target",
            TARGET_TRIPLE,
            "--release",
            "--target-dir",
            &target_dir.display().to_string(),
        ],
        &fixture,
        &[("RUSTFLAGS", &rustflags)],
    )?;
    Ok(target_dir
        .join(TARGET_TRIPLE)
        .join("release")
        .join("panic_fixture"))
}

/// Rebuild the checked-in detector fixture ELF. Run after editing the
/// fixture source, then commit the result.
pub fn regenerate_panic_fixture(project_root: &Path) -> Result<(), DynError> {
    let built = build_panic_fixture(project_root)?;
    let destination = project_root.join(PANIC_FIXTURE_ELF);
    fs::copy(&built, &destination)?;
    println!(
        "✓ Wrote {} ({} bytes)",
        destination.display(),
        fs::metadata(&destination)?.len()
    );
    Ok(())
}

/// The `cargo xtask diagnostics` firmware (RTT logging, task diagnostics) in
/// the `panic-check-diagnostics` profile, for `no-panic`. Returns ELF path.
pub fn build_panic_check_diagnostics_elf(
    project_root: &Path,
) -> Result<std::path::PathBuf, DynError> {
    let mut build_args = probe_args("build", false, true)?;
    build_args.extend([
        "--profile".to_string(),
        "panic-check-diagnostics".to_string(),
    ]);
    run_command_quiet("cargo", build_args, project_root, DEFMT_ENV)?;
    Ok(project_root
        .join("target")
        .join(TARGET_TRIPLE)
        .join("panic-check-diagnostics")
        .join("supren"))
}

fn probe_elf_path(project_root: &Path, release: bool) -> std::path::PathBuf {
    project_root
        .join("target")
        .join(TARGET_TRIPLE)
        .join(if release { "probe-release" } else { "debug" })
        .join("supren")
}

fn run_probe_with_options(
    project_root: &Path,
    release: bool,
    diagnostics: bool,
) -> Result<(), DynError> {
    require_probe_rs_031(project_root)?;

    let run_args = probe_args("run", release, diagnostics)?;

    // Build separately so memory usage is visible before the long-running
    // RTT session. Keep cargo run afterward to preserve the configured runner.
    let elf_path = build_probe_elf(project_root, release, diagnostics)?;
    crate::analyze::analyze(project_root)?;
    report_stack_frames(&elf_path);

    // Same arguments/environment reuse the build above without recompiling.
    run_command("cargo", run_args, project_root, DEFMT_ENV)?;
    println!("✓ Flashed via probe-rs 0.31.0, RTT session ended");

    Ok(())
}

pub fn build_gui(project_root: &Path, release: bool) -> Result<(), DynError> {
    let mut build_args = vec!["build", "-p", "supren-gui"];
    if release {
        build_args.extend_from_slice(&["--profile", "gui-release"]);
    } else {
        build_args.extend_from_slice(&["--profile", "gui-debug"]);
    }

    run_command("cargo", build_args, project_root, &[])?;
    println!("✓ GUI build completed successfully");

    Ok(())
}

pub fn check_gui(project_root: &Path) -> Result<(), DynError> {
    run_command(
        "cargo",
        ["check", "-p", "supren-gui", "--profile", "gui-debug"],
        project_root,
        &[],
    )?;
    println!("✓ GUI check completed successfully");

    Ok(())
}

pub fn run_gui(project_root: &Path, release: bool) -> Result<(), DynError> {
    let mut run_args = vec!["run", "-p", "supren-gui"];
    if release {
        run_args.extend_from_slice(&["--profile", "gui-release"]);
    } else {
        run_args.extend_from_slice(&["--profile", "gui-debug"]);
    }

    run_command("cargo", run_args, project_root, &[])?;

    Ok(())
}

pub fn clean_firmware(project_root: &Path) -> Result<(), DynError> {
    println!("🧹 Cleaning firmware build artifacts...");
    let embedded_dir = project_root.join("target").join(TARGET_TRIPLE);
    if embedded_dir.exists() {
        fs::remove_dir_all(&embedded_dir)?;
        println!("✓ Removed embedded target directory");
    } else {
        println!("  (embedded target directory not found, skipping)");
    }
    let uf2_file = project_root.join("supren.uf2");
    if uf2_file.exists() {
        fs::remove_file(&uf2_file)?;
        println!("✓ Removed supren.uf2");
    }
    let map_file = project_root.join("memory.map");
    if map_file.exists() {
        fs::remove_file(&map_file)?;
        println!("✓ Removed memory.map");
    }
    println!("✓ Firmware clean completed");
    Ok(())
}

pub fn clean(project_root: &Path) -> Result<(), DynError> {
    println!("🧹 Cleaning build artifacts...");

    let embedded_dir = project_root.join("target").join(TARGET_TRIPLE);
    if embedded_dir.exists() {
        fs::remove_dir_all(&embedded_dir)?;
        println!("✓ Removed embedded target directory");
    } else {
        println!("  (embedded target directory not found, skipping)");
    }

    // Clean specific build artifacts from host target directories
    // We can't remove the entire debug/release directories because xtask.exe is running from there
    for profile in &["debug", "release"] {
        let host_dir = project_root.join("target").join(profile);
        if host_dir.exists() {
            // Remove .d, .rlib, and other build artifacts, but leave executables alone
            let build_dir = host_dir.join("build");
            let deps_dir = host_dir.join("deps");
            let examples_dir = host_dir.join("examples");
            let incremental_dir = host_dir.join("incremental");
            // Must delete .fingerprint alongside deps — if deps is gone but fingerprints
            // remain, Cargo sees "already built" but can't find the rlibs → compile error.
            let fingerprint_dir = host_dir.join(".fingerprint");

            let mut removed_any = false;

            if build_dir.exists() {
                fs::remove_dir_all(&build_dir).ok();
                removed_any = true;
            }
            if deps_dir.exists() {
                fs::remove_dir_all(&deps_dir).ok();
                removed_any = true;
            }
            if examples_dir.exists() {
                fs::remove_dir_all(&examples_dir).ok();
                removed_any = true;
            }
            if incremental_dir.exists() {
                fs::remove_dir_all(&incremental_dir).ok();
                removed_any = true;
            }
            if fingerprint_dir.exists() {
                fs::remove_dir_all(&fingerprint_dir).ok();
                removed_any = true;
            }

            if removed_any {
                println!("✓ Cleaned target/{} (keeping xtask executable)", profile);
            }
        }
    }

    // Clean GUI profile directories (can safely remove entire directories)
    for profile in &["gui-debug", "gui-release"] {
        let gui_dir = project_root.join("target").join(profile);
        if gui_dir.exists() {
            fs::remove_dir_all(&gui_dir)?;
            println!("✓ Removed target/{}", profile);
        }
    }

    let uf2_file = project_root.join("supren.uf2");
    if uf2_file.exists() {
        fs::remove_file(&uf2_file)?;
        println!("✓ Removed supren.uf2");
    } else {
        println!("  (supren.uf2 not found, skipping)");
    }

    let map_file = project_root.join("memory.map");
    if map_file.exists() {
        fs::remove_file(&map_file)?;
        println!("✓ Removed memory.map");
    } else {
        println!("  (memory.map not found, skipping)");
    }

    println!("✓ Clean completed successfully!");

    Ok(())
}

pub fn clippy(project_root: &Path) -> Result<(), DynError> {
    let deny_warnings = &[("RUSTFLAGS", "-D warnings")];

    for (label, features) in &[
        (
            "defmt-rtt-transport",
            "board-feather-rp2350,defmt-rtt-transport,diagnostics",
        ),
        (
            "defmt-over-usb",
            "board-feather-rp2350,defmt-over-usb,diagnostics",
        ),
    ] {
        let features = scheduler_features(
            features,
            std::env::var("SUPREN_STATIC_SCHEDULER").as_deref() == Ok("1"),
        );
        let features = configured_runtime_features(&features)?;
        println!("🧹 Running Clippy on supren (embedded) with {}...", label);
        run_command(
            "cargo",
            [
                "clippy",
                "-p",
                "supren",
                "--target",
                TARGET_TRIPLE,
                "--no-default-features",
                "--features",
                &features,
                "--no-deps",
                "--",
                "-D",
                "warnings",
            ],
            project_root,
            deny_warnings,
        )?;
    }

    for pkg in &[
        "supren-build",
        "supren-core",
        "supren-games",
        "supren-protocol",
        "supren-settings-macros",
        "supren-settings-model",
        "supren-render",
        "supren-gui",
        "xtask",
    ] {
        println!("🧹 Running Clippy on {} (host)...", pkg);
        run_command(
            "cargo",
            [
                "clippy",
                "-p",
                pkg,
                "--all-features",
                "--no-deps",
                "--",
                "-D",
                "warnings",
            ],
            project_root,
            deny_warnings,
        )?;
    }
    Ok(())
}

pub fn test(project_root: &Path) -> Result<(), DynError> {
    println!("▶ Running CYW43 Bluetooth-only queue regressions...");
    run_command(
        "cargo",
        ["test", "-p", "cyw43", "--features", "bluetooth", "--lib"],
        project_root,
        &[],
    )?;
    println!("▶ Running tests on embassy-executor...");
    // Unit tests need a platform pender on Windows; SMP integration tests
    // supply their own pender and must not link the thread executor's version.
    run_command(
        "cargo",
        [
            "test",
            "--manifest-path",
            "vendor/embassy-executor/Cargo.toml",
            "--features",
            "platform-std,executor-thread",
            "--lib",
        ],
        project_root,
        &[],
    )?;
    run_command(
        "cargo",
        [
            "test",
            "--manifest-path",
            "vendor/embassy-executor/Cargo.toml",
            "--features",
            "platform-std",
            "--test",
            "smp",
            "--test",
            "smp_concurrent",
        ],
        project_root,
        &[],
    )?;
    println!("▶ Running static worker scheduler tests...");
    run_command(
        "cargo",
        [
            "test",
            "--manifest-path",
            "vendor/embassy-executor/Cargo.toml",
            "--features",
            "platform-std,scheduler-static",
            "--test",
            "static_smp",
        ],
        project_root,
        &[],
    )?;
    println!("▶ Running tests on supren-build...");
    run_command("cargo", ["test", "-p", "supren-build"], project_root, &[])?;

    for cores in ["2", "4"] {
        println!("▶ Running task-runtime tests with {cores}-core telemetry capacity...");
        run_command(
            "cargo",
            [
                "test",
                "-p",
                "task-runtime",
                "--features",
                "embassy-executor/platform-std,embassy-executor/executor-thread,embassy-time/mock-driver",
            ],
            project_root,
            &[("SUPREN_TELEMETRY_CORES", cores)],
        )?;
    }

    println!("▶ Running compact manifest storage/timer/tracing tests...");
    run_command(
        "cargo",
        [
            "test",
            "-p",
            "task-runtime",
            "--features",
            "static-tasks,embassy-executor/trace",
            "--test",
            "static_manifest",
        ],
        project_root,
        &[],
    )?;
    println!("▶ Running startup storage and optimized scheduler tests...");
    run_command(
        "cargo",
        [
            "test",
            "-p",
            "task-runtime",
            "--features",
            "stack-startup,static-zero-init,static-trace-context,fixed-signals,embassy-executor/trace,embassy-executor/scheduler-static-direct-finish,embassy-executor/scheduler-static-broadcast",
        ],
        project_root,
        &[],
    )?;
    println!("▶ Running tests on supren-core...");
    run_command("cargo", ["test", "-p", "supren-core"], project_root, &[])?;

    println!("▶ Running tests on supren-games...");
    run_command("cargo", ["test", "-p", "supren-games"], project_root, &[])?;

    println!("▶ Running tests on supren-render...");
    run_command("cargo", ["test", "-p", "supren-render"], project_root, &[])?;

    println!("▶ Running tests on supren-protocol...");
    run_command(
        "cargo",
        ["test", "-p", "supren-protocol"],
        project_root,
        &[],
    )?;

    println!("▶ Running tests on supren-settings-model...");
    run_command(
        "cargo",
        ["test", "-p", "supren-settings-model"],
        project_root,
        &[],
    )?;

    Ok(())
}

pub fn fmt(project_root: &Path) -> Result<(), DynError> {
    println!("▶ Running cargo fmt...");
    run_command("cargo", ["fmt"], project_root, &[])?;
    // supren-nes declares its mapper modules inside a macro (`mappers.rs`),
    // where `cargo fmt` doesn't follow them, so format those files directly.
    let mapper_dir = project_root.join("supren/crates/supren-nes/src/nes_mapper");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&mapper_dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    files.sort();
    let mut args = vec!["--edition".into(), "2024".into()];
    args.extend(files.into_iter().map(std::ffi::OsString::from));
    run_command("rustfmt", args, project_root, &[])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_task_experiments_select_independently_and_validate_values() {
        assert_eq!(
            static_task_features("board", "generic", "image", "generic").unwrap(),
            "board"
        );
        assert_eq!(
            static_task_features("board", "context", "zero", "fixed").unwrap(),
            "board,static-trace-context,static-zero-init,fixed-task-signals"
        );
        assert_eq!(
            static_task_features("board,static-zero-init", "generic", "zero", "generic").unwrap(),
            "board,static-zero-init"
        );
        for args in [
            ("bad", "image", "generic"),
            ("generic", "bad", "generic"),
            ("generic", "image", "bad"),
        ] {
            assert!(static_task_features("board", args.0, args.1, args.2).is_err());
        }
    }

    #[test]
    fn runtime_experiment_selection_is_independent_and_rejects_typos() {
        assert_eq!(
            runtime_features("board", "generic", "live", "static").unwrap(),
            "board"
        );
        assert_eq!(
            runtime_features("board", "broadcast", "direct", "stack").unwrap(),
            "board,static-worker-broadcast,static-direct-finish,stack-startup"
        );
        assert_eq!(
            runtime_features("board,stack-startup", "generic", "live", "stack").unwrap(),
            "board,stack-startup"
        );
        for values in [
            ("bad", "live", "static"),
            ("generic", "bad", "static"),
            ("generic", "live", "bad"),
        ] {
            assert!(runtime_features("board", values.0, values.1, values.2).is_err());
        }
    }

    #[test]
    fn static_scheduler_selection_preserves_and_deduplicates_features() {
        assert_eq!(
            scheduler_features("board-feather-rp2350", false),
            "board-feather-rp2350"
        );
        assert_eq!(
            scheduler_features("board-feather-rp2350", true),
            "board-feather-rp2350,static-scheduler"
        );
        assert_eq!(
            scheduler_features("static-scheduler,diagnostics", true),
            "static-scheduler,diagnostics"
        );
    }

    #[test]
    fn diagnostics_are_opt_in_and_require_a_transport() {
        assert_eq!(
            diagnostic_features("board-feather-rp2350", false).unwrap(),
            "board-feather-rp2350"
        );
        assert!(diagnostic_features("board-feather-rp2350", true).is_err());
        assert_eq!(
            diagnostic_features("board-feather-rp2350,defmt-rtt-transport", true).unwrap(),
            "board-feather-rp2350,defmt-rtt-transport,diagnostics"
        );
        assert!(
            diagnostic_features("defmt-over-usb", true)
                .unwrap()
                .ends_with(",diagnostics")
        );
    }

    #[test]
    fn test_target_triple_constant() {
        assert_eq!(TARGET_TRIPLE, "thumbv8m.main-none-eabihf");
    }

    #[test]
    fn test_dyn_error_from_string() {
        let error: DynError = "test error".into();
        assert_eq!(error.to_string(), "test error");
    }

    #[test]
    fn test_dyn_error_from_io_error() {
        let io_error = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let error: DynError = Box::new(io_error);
        assert!(error.to_string().contains("file not found"));
    }
}
