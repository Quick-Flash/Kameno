/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::env;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use supren_build::{
    DynError, analyze, build, build_gui, check_licenses, clean, clippy, deploy, fmt, run_gui, test,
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

fn build_controller_wiring(root: &Path) -> Result<(), DynError> {
    build(root, false, "board-controller-wiring")?;
    Ok(())
}

fn build_controller_wiring_release(root: &Path) -> Result<(), DynError> {
    build(root, true, "board-controller-wiring")?;
    Ok(())
}

fn build_controller_wiring_deploy(root: &Path) -> Result<(), DynError> {
    build(root, false, "board-controller-wiring")?;
    deploy(root)?;
    Ok(())
}

fn build_controller_wiring_release_deploy(root: &Path) -> Result<(), DynError> {
    build(root, true, "board-controller-wiring")?;
    deploy(root)?;
    Ok(())
}

fn clean_build_controller_wiring(root: &Path) -> Result<(), DynError> {
    clean(root)?;
    build(root, false, "board-controller-wiring")?;
    Ok(())
}

fn clean_build_controller_wiring_release(root: &Path) -> Result<(), DynError> {
    clean(root)?;
    build(root, true, "board-controller-wiring")?;
    Ok(())
}

fn clean_build_controller_wiring_deploy(root: &Path) -> Result<(), DynError> {
    clean_build_controller_wiring(root)?;
    deploy(root)?;
    Ok(())
}

fn clean_build_controller_wiring_release_deploy(root: &Path) -> Result<(), DynError> {
    clean_build_controller_wiring_release(root)?;
    deploy(root)?;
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

    // clean once at the start to ensure fresh build
    clean(root)?;

    // build firmware debug (no logger + USB logger)
    build(root, false, "board-feather-rp2350")?;
    analyze(root)?;
    build(root, false, "board-feather-rp2350,defmt-over-usb")?;

    // build firmware release (no logger + USB logger)
    build(root, true, "board-feather-rp2350")?;
    analyze(root)?;
    build(root, true, "board-feather-rp2350,defmt-over-usb")?;

    // build GUI debug
    build_gui(root, false)?;

    // check licenses are correctly applied to each file
    check_licenses(root)?;
    Ok(())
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
        command: "build-controller-wiring",
        label: "Build controller wiring target (debug)",
        handler: build_controller_wiring,
    },
    Task {
        command: "build-controller-wiring-release",
        label: "Build controller wiring target (release)",
        handler: build_controller_wiring_release,
    },
    Task {
        command: "build-controller-wiring-deploy",
        label: "Build + deploy controller wiring target (debug)",
        handler: build_controller_wiring_deploy,
    },
    Task {
        command: "build-controller-wiring-release-deploy",
        label: "Build + deploy controller wiring target (release)",
        handler: build_controller_wiring_release_deploy,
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
        command: "clean-build-controller-wiring",
        label: "Clean + Build controller wiring target (debug)",
        handler: clean_build_controller_wiring,
    },
    Task {
        command: "clean-build-controller-wiring-release",
        label: "Clean + Build controller wiring target (release)",
        handler: clean_build_controller_wiring_release,
    },
    Task {
        command: "clean-build-controller-wiring-deploy",
        label: "Clean + Build + Deploy controller wiring target (debug)",
        handler: clean_build_controller_wiring_deploy,
    },
    Task {
        command: "clean-build-controller-wiring-release-deploy",
        label: "Clean + Build + Deploy controller wiring target (release)",
        handler: clean_build_controller_wiring_release_deploy,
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
