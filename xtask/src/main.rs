/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

mod cryomancer_audio;

use std::env;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use supren_build::{
    DynError, analyze, build, build_diagnostics, build_diagnostics_usb, build_gui, check_gui,
    check_licenses, clean, clean_firmware, clippy, deploy, fmt, run_diagnostics, run_gui,
    run_probe, test,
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
    test(root)?;

    // Clean firmware only, then do one optimized firmware build as the size/link check.
    clean_firmware(root)?;
    build(root, true, "board-feather-rp2350")?;
    analyze(root)?;

    // Clippy already typechecks GUI; pre-commit only needs a fast non-linking check here.
    check_gui(root)?;

    // check licenses are correctly applied to each file
    check_licenses(root)?;
    Ok(())
}

fn extract_cryomancer_audio(root: &Path) -> Result<(), DynError> {
    cryomancer_audio::extract(root)
}

const TASKS: &[Task] = &[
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
        command: "pre-commit",
        label: "Pre-Commit",
        handler: pre_commit,
    },
    Task {
        command: "extract-cryomancer-audio",
        label: "Extract Cryomancer audio assets",
        handler: extract_cryomancer_audio,
    },
    Task {
        command: "extract-fissure-blade-audio",
        label: "Extract Fissure Blade audio assets",
        handler: cryomancer_audio::extract_fissure_blade,
    },
    Task {
        command: "extract-hot-wax-audio",
        label: "Extract Hot Wax audio assets",
        handler: cryomancer_audio::extract_hot_wax,
    },
    Task {
        command: "extract-just-one-boss-audio",
        label: "Extract Just One Boss audio assets",
        handler: cryomancer_audio::extract_just_one_boss,
    },
    Task {
        command: "extract-cursed-flail-audio",
        label: "Extract Cursed Flail audio assets",
        handler: cryomancer_audio::extract_cursed_flail,
    },
    Task {
        command: "extract-picozelda-audio",
        label: "Extract PicoZelda audio assets",
        handler: cryomancer_audio::extract_picozelda,
    },
    Task {
        command: "extract-blood-moon-audio",
        label: "Extract Blood Moon audio assets",
        handler: cryomancer_audio::extract_blood_moon,
    },
    Task {
        command: "extract-2048-audio",
        label: "Extract 2048 audio assets",
        handler: cryomancer_audio::extract_pico2048,
    },
    Task {
        command: "extract-pico-checkmate-audio",
        label: "Extract Pico Checkmate audio assets",
        handler: cryomancer_audio::extract_pico_checkmate,
    },
    Task {
        command: "extract-celeste2-audio",
        label: "Extract Celeste 2 audio assets",
        handler: cryomancer_audio::extract_celeste2,
    },
    Task {
        command: "extract-celeste-audio",
        label: "Extract Celeste audio assets",
        handler: cryomancer_audio::extract_celeste,
    },
    Task {
        command: "extract-arduventure-audio",
        label: "Extract Arduventure audio scores",
        handler: cryomancer_audio::extract_arduventure,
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
