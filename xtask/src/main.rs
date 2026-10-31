/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

mod cryomancer_audio;
mod drone_city;
mod emulators;

use std::env;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use supren_build::{
    DynError, analyze, build, build_diagnostics, build_diagnostics_usb, build_gui, check_gui,
    check_licenses, clean, clean_firmware, clippy, deploy, fmt, no_panic, regenerate_panic_fixture,
    run_command, run_diagnostics, run_gui, run_probe, stack_high_water, test, unused_dependencies,
};

fn main() {
    if let Err(e) = try_main() {
        eprintln!("{}", e);
        std::process::exit(1);
    }
}

fn run_task(
    label: &str,
    task: fn(&Path) -> Result<(), DynError>,
    root: &Path,
) -> Result<(), DynError> {
    println!("▶ Running: {}", label);
    let result = task(root);
    if result.is_ok() {
        println!("✓ {} completed successfully\n", label);
    }
    result
}

fn try_main() -> Result<(), DynError> {
    let task = env::args().nth(1);
    match task.as_deref() {
        Some(
            "emulator-fetch" | "emulator-check" | "emulator-sanitize" | "emulator-translate"
            | "emulator-accept" | "gb-public-coverage",
        ) => {
            emulators::run(&project_root(), task.as_deref().unwrap_or_default())?;
        }
        Some("nes-m33-bench" | "nes-build-reference") => {
            emulators::run(&project_root(), task.as_deref().unwrap_or_default())?;
        }
        Some("gb-play-device") => {
            let rom = env::args()
                .nth(2)
                .ok_or("usage: cargo xtask gb-play-device <rom in /GB> [seconds]")?;
            let seconds = env::args().nth(3).map_or(Ok(30), |s| s.parse())?;
            supren_build::gb_play_device::play(&project_root(), &rom, seconds)?;
        }
        Some("gb-upload") => {
            let files: Vec<_> = env::args_os().skip(2).map(PathBuf::from).collect();
            supren_build::gb_upload::run(&files)?;
        }
        Some("nes-upload") => {
            let files: Vec<_> = env::args_os().skip(2).map(PathBuf::from).collect();
            if files.len() == 1 && files[0] == Path::new("--help") {
                println!("usage: cargo xtask nes-upload <file>...");
                println!("Copies NES ROMs and saves to the radio SD card's /NES folder.");
            } else {
                supren_build::nes_upload::run(&files)?;
            }
        }
        Some("nes-play-device") => {
            let args: Vec<_> = env::args().skip(2).collect();
            if args.iter().any(|arg| arg == "--help" || arg == "-h") {
                println!(
                    "usage: cargo xtask nes-play-device <rom[#profile][#input]> [seconds] [--dry-run]"
                );
                println!("Builds NES diagnostic probe image, then opens ROM from /NES.");
                println!(
                    "--dry-run builds image and prints probe ELF path; does not connect to hardware."
                );
            } else {
                let dry_run = args.iter().any(|arg| arg == "--dry-run");
                let positional: Vec<_> = args
                    .iter()
                    .filter(|arg| arg.as_str() != "--dry-run")
                    .collect();
                let rom = positional
                    .first()
                    .ok_or("usage: cargo xtask nes-play-device <rom[#profile][#input]> [seconds] [--dry-run]")?;
                let seconds = positional.get(1).map_or(Ok(30), |s| s.parse())?;
                if positional.len() > 2 {
                    return Err("too many arguments: cargo xtask nes-play-device <rom> [seconds] [--dry-run]".into());
                }
                supren_build::nes_play_device::play(&project_root(), rom, seconds, dry_run)?;
            }
        }
        Some("game-play-device") => {
            let args: Vec<_> = env::args().skip(2).collect();
            let usage = "usage: cargo xtask game-play-device <game display name> [seconds]";
            let game = args.first().ok_or(usage)?;
            if game == "--help" || game == "-h" {
                println!("{usage}");
                println!("Builds the probe image, starts the game, prints PERF display lines.");
            } else {
                let seconds = args.get(1).map_or(Ok(30), |s| s.parse())?;
                supren_build::nes_play_device::play_game(&project_root(), game, seconds)?;
            }
        }
        Some("stack-high-water") => {
            let dumps: Vec<_> = env::args_os().skip(2).map(PathBuf::from).collect();
            stack_high_water(&dumps)?;
        }
        Some(command) => {
            if let Some(task) = TASKS.iter().find(|t| t.command == command) {
                run_task(
                    &format!("cargo xtask {}", command),
                    task.handler,
                    &project_root(),
                )?;
            } else {
                eprintln!("Unknown command: {}", command);
                eprintln!("Run without arguments to see the interactive menu.");
                return Err(format!("Unknown command: {}", command).into());
            }
        }
        None => interactive_menu()?,
    }

    Ok(())
}

struct Task {
    command: &'static str,
    label: &'static str,
    handler: fn(&Path) -> Result<(), DynError>,
}

fn build_debug(root: &Path) -> Result<(), DynError> {
    build(root, false, "board-feather-rp2350")?;
    analyze(root)?;
    Ok(())
}

fn build_release(root: &Path) -> Result<(), DynError> {
    build(root, true, "board-feather-rp2350")?;
    analyze(root)?;
    Ok(())
}

fn build_debug_deploy(root: &Path) -> Result<(), DynError> {
    build(root, false, "board-feather-rp2350")?;
    analyze(root)?;
    deploy(root)?;
    Ok(())
}

fn build_release_deploy(root: &Path) -> Result<(), DynError> {
    build(root, true, "board-feather-rp2350")?;
    analyze(root)?;
    deploy(root)?;
    Ok(())
}

fn clean_build_debug(root: &Path) -> Result<(), DynError> {
    clean(root)?;
    build(root, false, "board-feather-rp2350")?;
    analyze(root)?;
    Ok(())
}

fn clean_build_release(root: &Path) -> Result<(), DynError> {
    clean(root)?;
    build(root, true, "board-feather-rp2350")?;
    analyze(root)?;
    Ok(())
}

fn clean_build_debug_deploy(root: &Path) -> Result<(), DynError> {
    clean(root)?;
    build(root, false, "board-feather-rp2350")?;
    analyze(root)?;
    deploy(root)?;
    Ok(())
}

fn clean_build_release_deploy(root: &Path) -> Result<(), DynError> {
    clean(root)?;
    build(root, true, "board-feather-rp2350")?;
    analyze(root)?;
    deploy(root)?;
    Ok(())
}

fn run_probe_debug(root: &Path) -> Result<(), DynError> {
    run_probe(root, false)
}

fn run_probe_release(root: &Path) -> Result<(), DynError> {
    run_probe(root, true)
}

fn build_gui_debug(root: &Path) -> Result<(), DynError> {
    build_gui(root, false)?;
    Ok(())
}

fn build_gui_release(root: &Path) -> Result<(), DynError> {
    build_gui(root, true)?;
    Ok(())
}

fn run_gui_debug(root: &Path) -> Result<(), DynError> {
    run_gui(root, false)?;
    Ok(())
}

fn run_gui_release(root: &Path) -> Result<(), DynError> {
    run_gui(root, true)?;
    Ok(())
}

fn pre_commit(root: &Path) -> Result<(), DynError> {
    // quick checks first
    fmt(root)?;
    clippy(root)?;
    unused_dependencies(root)?;
    test(root)?;
    // Rebuild the no-panic detector fixture with the current toolchain. Slow
    // (build-std), so ignored by default: this catches a compiler update that
    // lowers panics in a shape the detector no longer recognizes.
    run_command(
        "cargo",
        ["test", "-p", "supren-build", "--", "--ignored"],
        root,
        &[],
    )?;

    // Clean firmware only, then do one optimized firmware build as the size/link check.
    clean_firmware(root)?;
    build(root, true, "board-feather-rp2350")?;
    analyze(root)?;
    no_panic(root)?;

    // Clippy already typechecks GUI; pre-commit only needs a fast non-linking check here.
    check_gui(root)?;

    // check licenses are correctly applied to each file
    check_licenses(root)?;
    Ok(())
}

const TASKS: &[Task] = &[
    Task {
        command: "scheduler-compare",
        label: "Compare scheduler compile-time options (build only)",
        handler: supren_build::scheduler_compare::compare,
    },
    Task {
        command: "build-debug",
        label: "Build (debug)",
        handler: build_debug,
    },
    Task {
        command: "build-release",
        label: "Build (release)",
        handler: build_release,
    },
    Task {
        command: "build-debug-deploy",
        label: "Build + Deploy (debug)",
        handler: build_debug_deploy,
    },
    Task {
        command: "build-release-deploy",
        label: "Build + Deploy (release)",
        handler: build_release_deploy,
    },
    Task {
        command: "deploy",
        label: "Deploy only",
        handler: deploy,
    },
    Task {
        command: "diagnostics",
        label: "Diagnostics: flash release + capture RTT",
        handler: run_diagnostics,
    },
    Task {
        command: "build-diagnostics",
        label: "Diagnostics: build release for RTT (no flash)",
        handler: build_diagnostics,
    },
    Task {
        command: "build-diagnostics-usb",
        label: "Diagnostics: build release for USB logging (no flash)",
        handler: build_diagnostics_usb,
    },
    Task {
        command: "run-probe-debug",
        label: "Flash + RTT via probe-rs 0.31.0 (debug)",
        handler: run_probe_debug,
    },
    Task {
        command: "run-probe-release",
        label: "Flash + RTT via probe-rs 0.31.0 (release)",
        handler: run_probe_release,
    },
    Task {
        command: "clean",
        label: "Clean",
        handler: clean,
    },
    Task {
        command: "clean-build-debug",
        label: "Clean + Build (debug)",
        handler: clean_build_debug,
    },
    Task {
        command: "clean-build-release",
        label: "Clean + Build (release)",
        handler: clean_build_release,
    },
    Task {
        command: "clean-build-debug-deploy",
        label: "Clean + Build + Deploy (debug)",
        handler: clean_build_debug_deploy,
    },
    Task {
        command: "clean-build-release-deploy",
        label: "Clean + Build + Deploy (release)",
        handler: clean_build_release_deploy,
    },
    Task {
        command: "build-gui-debug",
        label: "Build GUI (debug)",
        handler: build_gui_debug,
    },
    Task {
        command: "build-gui-release",
        label: "Build GUI (release)",
        handler: build_gui_release,
    },
    Task {
        command: "run-gui-debug",
        label: "Run GUI (debug)",
        handler: run_gui_debug,
    },
    Task {
        command: "run-gui-release",
        label: "Run GUI (release)",
        handler: run_gui_release,
    },
    Task {
        command: "fmt",
        label: "Format",
        handler: fmt,
    },
    Task {
        command: "clippy",
        label: "Clippy",
        handler: clippy,
    },
    Task {
        command: "test",
        label: "Test",
        handler: test,
    },
    Task {
        command: "check-licenses",
        label: "Check Licenses",
        handler: check_licenses,
    },
    Task {
        command: "no-panic",
        label: "Check #[no_panic] functions against firmware",
        handler: no_panic,
    },
    Task {
        command: "pre-commit",
        label: "Pre-Commit",
        handler: pre_commit,
    },
    Task {
        command: "unused-deps",
        label: "Fail on dependencies no build uses",
        handler: unused_dependencies,
    },
    Task {
        command: "regen-panic-fixture",
        label: "Rebuild the no-panic detector test fixture ELF",
        handler: regenerate_panic_fixture,
    },
    Task {
        command: "drone-city",
        label: "Convert assets/drone_city into Drone City's city.rs",
        handler: drone_city::convert,
    },
    Task {
        command: "extract-game-audio",
        label: "Extract all game audio assets",
        handler: cryomancer_audio::extract_all,
    },
];

fn interactive_menu() -> Result<(), DynError> {
    println!("\n┌─────────────────────────────────────┐");
    println!("│         Supren Build Menu           │");
    println!("└─────────────────────────────────────┘");
    println!();

    for (i, task) in TASKS.iter().enumerate() {
        println!("  {:2}) {}", i + 1, task.label);
    }

    println!();
    print!("Select option [1-{}]: ", TASKS.len());
    io::stdout().flush()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let choice = input.trim();

    println!();

    match choice.parse::<usize>() {
        Ok(index) if index >= 1 && index <= TASKS.len() => {
            let task = &TASKS[index - 1];
            let task_name = format!("cargo xtask {}", task.command);
            run_task(&task_name, task.handler, &project_root())?;
        }
        _ => {
            eprintln!("Invalid option. Please select 1-{}.", TASKS.len());
            std::process::exit(1);
        }
    }

    Ok(())
}

fn project_root() -> PathBuf {
    Path::new(&env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(1)
        .unwrap()
        .to_path_buf()
}
