/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::env;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, ExitCode};

type Result = std::result::Result<(), String>;

const TASKS: &[(&str, &str)] = &[
    ("pre-commit", "Check changes, lint, test, build and package"),
    ("build", "Build release firmware"),
    ("rescue", "Build rescue firmware"),
    ("image", "Package built firmware into firmware/dist"),
    ("flash", "Build and flash firmware to ota_0 [PORT]"),
    ("monitor", "Read serial logs [PORT]"),
    ("test", "Run firmware and companion host tests"),
    ("check", "Check firmware, rescue and desktop app"),
    ("clippy", "Lint host crates, companion and xtask"),
    ("fmt", "Format Rust workspaces in place"),
    ("app", "Run desktop companion"),
    ("android", "Package Android APK [debug|release]"),
    ("install", "Install Linux desktop companion"),
    ("upload", "Upload file to frame PORT|tcp:IP FILE"),
    ("bench", "Build emulator benchmark firmware"),
    ("emulator-check", "Run emulator core host tests"),
    ("emulator-accept", "Replay pinned Game Boy fixtures"),
    ("test-firmware", "Run firmware host tests"),
    ("test-app", "Run companion core tests"),
];

fn list() {
    println!("Kameno   cargo xtask <number or name>\n");
    for (i, (name, label)) in TASKS.iter().enumerate() {
        println!("{:2}. {name:<17} {label}", i + 1);
    }
}

fn prompt(label: &str) -> std::result::Result<String, String> {
    print!("{label}: ");
    io::stdout().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    Ok(line.trim().to_owned())
}

fn run(dir: &str, program: &str, args: &[&str]) -> Result {
    eprintln!("> [{dir}] {program} {}", args.join(" "));
    // Let rustup pick each workspace's pinned toolchain.
    let mut cmd = Command::new(program);
    cmd.current_dir(dir)
        .env_remove("RUSTUP_TOOLCHAIN")
        .args(args);
    if program == "bash" && args.first() == Some(&"package.sh") {
        // Unstripped Android libraries can exceed available space on tmpfs.
        let tmp = env::current_dir()
            .map_err(|e| e.to_string())?
            .join("companion/target/tmp");
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        cmd.env("TMPDIR", tmp);
    }
    let status = cmd.status().map_err(|e| format!("{program}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} failed ({status})"))
    }
}

fn host(command: &str, extra: &[&str]) -> Result {
    let mut args = vec![command, "--locked", "--target", "host-tuple"];
    if command == "test" {
        args.push("--quiet");
    }
    if !extra.contains(&"-p") {
        args.push("--workspace");
        // kameno-ps1: GPL, needs clang, work in progress.
        for package in ["kameno-p4", "kameno-rescue", "kameno-app", "platform-p4", "kameno-ps1"] {
            args.extend(["--exclude", package]);
        }
    }
    args.extend_from_slice(extra);
    args.extend(["--features", "kameno-snes/jit"]);
    if command == "clippy" {
        args.extend(["--", "-D", "warnings"]);
    }
    run("firmware", "cargo", &args)
}

const ELF: &str = "target/riscv32imafc-unknown-none-elf/release/kameno-p4";
const FLASH_OPTIONS: &[&str] = &[
    "--chip",
    "esp32p4",
    "--flash-mode",
    "qio",
    "--flash-freq",
    "80mhz",
    "--partition-table",
    "main/partitions.csv",
    "--target-app-partition",
    "ota_0",
];

fn image() -> Result {
    std::fs::create_dir_all("firmware/dist").map_err(|e| e.to_string())?;
    let mut args = vec!["save-image"];
    args.extend_from_slice(FLASH_OPTIONS);
    args.extend(["--flash-size", "32mb", ELF, "dist/kameno.bin"]);
    run("firmware", "espflash", &args)?;
    std::fs::copy(
        Path::new("firmware").join(ELF),
        "firmware/dist/kameno-p4.elf",
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn task(name: &str, args: &[String]) -> Result {
    let max = match name {
        "upload" => 2,
        "flash" | "monitor" | "android" => 1,
        _ => 0,
    };
    if args.len() > max {
        return Err(format!("unexpected arguments for {name}"));
    }
    match name {
        "pre-commit" => {
            run(".", "git", &["diff", "--check"])?;
            run(".", "git", &["diff", "--cached", "--check"])?;
            run("xtask", "cargo", &["fmt", "--check"])?;
            // Keep the full lint report available without flooding the menu.
            let path = "xtask/target/pre-commit-clippy.log";
            eprintln!("> Clippy (report in {path})");
            std::fs::create_dir_all("xtask/target").map_err(|e| e.to_string())?;
            let log = std::fs::File::create(path).map_err(|e| e.to_string())?;
            let status = Command::new(env::current_exe().map_err(|e| e.to_string())?)
                .arg("clippy")
                .stderr(log)
                .status()
                .map_err(|e| e.to_string())?;
            if !status.success() {
                return Err(format!("Clippy failed. See {path}"));
            }
            for step in ["test", "build", "rescue", "image"] {
                task(step, &[])?;
            }
            println!("Pre-commit passed.");
            Ok(())
        }
        "build" => run("firmware", "cargo", &["kameno", "--locked"]),
        "rescue" => run("firmware", "cargo", &["rescue", "--locked"]),
        "image" => image(),
        "bench" => run(
            "firmware",
            "cargo",
            &["kameno", "--locked", "--features", "bench"],
        ),
        "flash" | "monitor" => {
            let mut cmd = vec![name];
            if name == "flash" {
                task("build", &[])?;
                cmd.extend_from_slice(FLASH_OPTIONS);
                cmd.push(ELF);
            }
            if let Some(port) = args.first() {
                cmd.extend(["--port", port]);
            }
            run("firmware", "espflash", &cmd)
        }
        "test-firmware" => host("test", &[]),
        "test-app" => run(
            "companion",
            "cargo",
            &["test", "--locked", "--no-default-features"],
        ),
        "test" => {
            task("test-firmware", &[])?;
            run("companion", "cargo", &["test", "--locked", "--quiet"])
        }
        "check" => {
            run(
                "firmware",
                "cargo",
                &[
                    "check",
                    "--locked",
                    "--release",
                    "-Zbuild-std=core,alloc",
                    "-p",
                    "kameno-p4",
                    "-p",
                    "kameno-rescue",
                ],
            )?;
            run("companion", "cargo", &["check", "--locked"])
        }
        "clippy" => {
            run(
                "xtask",
                "cargo",
                &[
                    "clippy",
                    "--locked",
                    "--all-targets",
                    "--",
                    "-D",
                    "warnings",
                ],
            )?;
            host("clippy", &["--all-targets", "--message-format=short"])?;
            run(
                "companion",
                "cargo",
                &[
                    "clippy",
                    "--locked",
                    "--all-targets",
                    "--message-format=short",
                    "--",
                    "-D",
                    "warnings",
                ],
            )
        }
        "fmt" => {
            for dir in ["xtask", "firmware", "companion"] {
                run(dir, "cargo", &["fmt"])?;
            }
            Ok(())
        }
        "app" => run(
            "companion",
            "cargo",
            &["run", "--locked", "--bin", "kameno-companion"],
        ),
        "android" => run(
            "companion",
            "bash",
            &["package.sh", args.first().map_or("debug", String::as_str)],
        ),
        "install" => run("companion", "bash", &["install-desktop.sh"]),
        "upload" => {
            let [port, file] = args else {
                return Err("usage: cargo xtask upload PORT|tcp:IP FILE".into());
            };
            run(
                ".",
                "python3",
                &["tools/protocol/protocol_ping.py", port, "upload", file],
            )
        }
        "emulator-check" => host(
            "test",
            &[
                "-p",
                "kameno-gb",
                "-p",
                "kameno-link",
                "-p",
                "kameno-nes",
                "-p",
                "kameno-gba",
                "-p",
                "kameno-snes",
                "-p",
                "kameno-pico8",
            ],
        ),
        "emulator-accept" => {
            run(
                ".",
                "python3",
                &["tools/emulators/check.py", "emulator-fetch"],
            )?;
            run(
                ".",
                "python3",
                &["tools/emulators/gb/gb-public-coverage.py", "build"],
            )?;
            run(
                ".",
                "python3",
                &[
                    "tools/emulators/gb/gb-corrections.py",
                    "--candidate",
                    "target/emulators/gb-rust/debug/gb_reference",
                    "--candidate",
                    "target/emulators/gb-rust/release/gb_reference",
                ],
            )
        }
        _ => Err(format!("unknown task {name:?}. Run cargo xtask --help")),
    }
}

fn start() -> Result {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    env::set_current_dir(root).map_err(|e| e.to_string())?;
    let mut args = env::args().skip(1);
    let choice = args.next();
    let interactive = choice.is_none();
    let choice = match choice.as_deref() {
        Some("--help" | "-h" | "help" | "list") => {
            list();
            return Ok(());
        }
        Some(name) => name.to_owned(),
        None => {
            list();
            let input = prompt("\nSelect task (0 to quit)")?;
            if input.is_empty() || input == "0" {
                return Ok(());
            }
            input
        }
    };
    let name = match choice.parse::<usize>() {
        Ok(n) => {
            n.checked_sub(1)
                .and_then(|i| TASKS.get(i))
                .ok_or("invalid task number")?
                .0
        }
        Err(_) => &choice,
    };
    let mut args: Vec<_> = args.collect();
    if interactive && matches!(name, "flash" | "monitor") {
        let port = prompt("Serial port (Enter for espflash selection)")?;
        if !port.is_empty() {
            args.push(port);
        }
    }
    if interactive && name == "upload" {
        args.push(prompt("Port or tcp:IP")?);
        args.push(prompt("File")?);
    }
    task(name, &args)
}

fn main() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::FAILURE
        }
    }
}
