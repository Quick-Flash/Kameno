/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::io::{BufRead, Write};
use std::process::Stdio;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui::{AppContext, Context, ScrollHandle};
use supren_build::read_memory_summary;

use super::build_options::{BuildProfile, DefmtTransport};
use super::helpers::{
    clean_log_line, is_at_bottom, is_firmware_build, parse_defmt_table, project_root,
};
use super::task_tab::{MAX_TABS, Msg, TaskStatus, TaskTab};
use super::{BuildPanel, SERIAL_BAUD_RATE};

pub fn spawn_task(
    panel: &mut BuildPanel,
    command: &str,
    label: &str,
    cx: &mut Context<BuildPanel>,
) {
    // Already running → focus it, refuse duplicate
    if let Some(idx) = panel
        .tabs
        .iter()
        .position(|t| t.command == command && matches!(t.status, TaskStatus::Running))
    {
        panel.active_tab = idx;
        cx.notify();
        return;
    }

    // Deploy command: signal monitor to send 1200-baud touch so firmware enters BOOTSEL.
    if command.contains("deploy")
        && let Some(tx) = &panel.monitor_bootloader_tx
    {
        let _ = tx.try_send(());
    }

    // Finished run of same command → overwrite that tab
    let id = if let Some(idx) = panel.tabs.iter().position(|t| t.command == command) {
        let new_id = panel.next_id;
        panel.next_id += 1;
        let tab = &mut panel.tabs[idx];
        tab.id = new_id;
        tab.label = label.to_string();
        tab.logs = vec![format!("▶ cargo xtask {}", command)];
        tab.scroll = ScrollHandle::new();
        tab.status = TaskStatus::Running;
        tab.error_count = 0;
        tab.started_at = Instant::now();
        tab.duration = None;
        tab.compile_count = 0;
        tab.memory = Vec::new();
        panel.active_tab = idx;
        new_id
    } else {
        // Auto-evict oldest finished tab when at limit
        if panel.tabs.len() >= MAX_TABS
            && let Some(evict) = panel
                .tabs
                .iter()
                .position(|t| !matches!(t.status, TaskStatus::Running))
        {
            panel.tabs.remove(evict);
            if evict < panel.active_tab {
                panel.active_tab = panel.active_tab.saturating_sub(1);
            }
        }
        let id = panel.next_id;
        panel.next_id += 1;
        panel.tabs.push(TaskTab {
            id,
            command: command.to_string(),
            label: label.to_string(),
            status: TaskStatus::Running,
            logs: vec![format!("▶ cargo xtask {}", command)],
            scroll: ScrollHandle::new(),
            error_count: 0,
            started_at: Instant::now(),
            duration: None,
            compile_count: 0,
            memory: Vec::new(),
        });
        panel.active_tab = panel.tabs.len() - 1;
        id
    };
    cx.notify();

    let root = project_root();
    let root2 = root.clone();
    let command_owned = command.to_string();
    let defmt_transport = panel.options.defmt;
    let profile = panel.options.profile;
    let (tx, rx) = mpsc::channel::<Msg>();

    let command_for_thread = command_owned.clone();
    let root_for_thread = root.clone();
    std::thread::spawn(move || {
        let mut cmd = if cfg!(target_os = "windows") {
            let mut c = std::process::Command::new("cargo");
            c.args(["xtask", &command_for_thread]);
            c
        } else {
            let sh_cmd = format!("cargo xtask {} 2>&1", command_for_thread);
            let mut c = std::process::Command::new("sh");
            c.args(["-c", &sh_cmd]);
            c
        };
        cmd.current_dir(&root_for_thread)
            .env("CARGO_TERM_COLOR", "never")
            .env("CARGO_TERM_PROGRESS_WHEN", "never")
            .stdout(Stdio::piped());

        if cfg!(target_os = "windows") {
            cmd.stderr(Stdio::piped());
        }
        match defmt_transport {
            DefmtTransport::Usb => {
                cmd.env("SUPREN_DEFMT_TRANSPORT", "defmt-over-usb");
            }
            DefmtTransport::Rtt => {
                cmd.env("SUPREN_DEFMT_TRANSPORT", "defmt-rtt");
            }
            DefmtTransport::None => {}
        }
        match cmd.spawn() {
            Err(e) => {
                let _ = tx.send(Msg::Line(format!("Error: {}", e)));
                let _ = tx.send(Msg::Done(false));
            }
            Ok(mut child) => {
                let stdout = child.stdout.take().unwrap();
                let stderr = child.stderr.take();

                if let Some(stderr) = stderr {
                    let tx2 = tx.clone();
                    std::thread::spawn(move || {
                        for line in std::io::BufReader::new(stderr)
                            .lines()
                            .map_while(Result::ok)
                        {
                            let clean = clean_log_line(&line);
                            if !clean.is_empty() && tx2.send(Msg::Line(clean)).is_err() {
                                break;
                            }
                        }
                    });
                }

                for line in std::io::BufReader::new(stdout).lines() {
                    match line {
                        Ok(l) => {
                            let clean = clean_log_line(&l);
                            if !clean.is_empty() && tx.send(Msg::Line(clean)).is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let success = child.wait().map(|s| s.success()).unwrap_or(false);
                let _ = tx.send(Msg::Done(success));
            }
        }
    });

    cx.spawn(async move |this, cx| {
        loop {
            match rx.try_recv() {
                Ok(Msg::Line(line)) => {
                    this.update(cx, |panel, cx| {
                        if let Some(tab) = panel.tabs.iter_mut().find(|t| t.id == id) {
                            if line.starts_with("error") || line.contains("error[E") {
                                tab.error_count += 1;
                            }
                            if line.trim_start().starts_with("Compiling ") {
                                tab.compile_count += 1;
                            }
                            tab.logs.push(line);
                            if is_at_bottom(&tab.scroll) {
                                tab.scroll.scroll_to_bottom();
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
                Ok(Msg::Done(success)) => {
                    while let Ok(Msg::Line(line)) = rx.try_recv() {
                        this.update(cx, |panel, cx| {
                            if let Some(tab) = panel.tabs.iter_mut().find(|t| t.id == id) {
                                if line.starts_with("error") || line.contains("error[E") {
                                    tab.error_count += 1;
                                }
                                if line.trim_start().starts_with("Compiling ") {
                                    tab.compile_count += 1;
                                }
                                tab.logs.push(line);
                                tab.scroll.scroll_to_bottom();
                            }
                            cx.notify();
                        })
                        .ok();
                    }
                    let memory = if success && is_firmware_build(&command_owned) {
                        read_memory_summary(&root2).unwrap_or_default()
                    } else {
                        vec![]
                    };
                    let elf_path_opt = if success && is_firmware_build(&command_owned) {
                        Some(
                            root2
                                .join("target")
                                .join("thumbv8m.main-none-eabihf")
                                .join(if profile == BuildProfile::Release {
                                    "release"
                                } else {
                                    "debug"
                                })
                                .join("supren"),
                        )
                    } else {
                        None
                    };
                    this.update(cx, |panel, cx| {
                        if let Some(tab) = panel.tabs.iter_mut().find(|t| t.id == id) {
                            tab.duration = Some(tab.started_at.elapsed());
                            tab.memory = memory;
                            tab.status = if success {
                                TaskStatus::Success
                            } else {
                                TaskStatus::Failed
                            };
                        }
                        if let Some(elf) = elf_path_opt {
                            panel.last_firmware_elf = Some(elf);
                            panel.last_firmware_defmt = defmt_transport;
                        }
                        cx.notify();
                    })
                    .ok();
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    cx.background_spawn(async {
                        std::thread::sleep(Duration::from_millis(16));
                    })
                    .await;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    this.update(cx, |panel, cx| {
                        if let Some(tab) = panel.tabs.iter_mut().find(|t| t.id == id) {
                            tab.duration = Some(tab.started_at.elapsed());
                            tab.status = TaskStatus::Failed;
                        }
                        cx.notify();
                    })
                    .ok();
                    break;
                }
            }
        }
    })
    .detach();
}

pub fn open_serial_monitor(panel: &mut BuildPanel, cx: &mut Context<BuildPanel>) {
    let port_name = match &panel.device_status {
        super::DeviceStatus::Connected(p) => p.clone(),
        _ => return,
    };

    // Already monitoring → focus it
    if let Some(idx) = panel
        .tabs
        .iter()
        .position(|t| t.command == "serial-monitor" && matches!(t.status, TaskStatus::Running))
    {
        panel.active_tab = idx;
        cx.notify();
        return;
    }

    // See settings::panel::open_settings_panel's identical check: avoids
    // racing the background telemetry poller's actual serial I/O with a
    // brand new connection on the same physical USB port.
    if panel.telemetry_poll_in_flight {
        return;
    }
    // Release any other port owner before opening the monitor — in
    // particular `panel.settings`, whose background thread otherwise keeps
    // the port open indefinitely and would read/write it concurrently with
    // this new connection, corrupting both sides' framing.
    panel.settings = None;
    crate::build_panel::telemetry_panel::close_telemetry_panel(panel);
    crate::build_panel::files_panel::close_files_panel(panel);

    // Use the current UI toggle — don't require a prior GUI build to activate defmt.
    let defmt_transport = panel.options.defmt;
    // Prefer a known ELF from the last build; fall back to the standard output path.
    let elf_path = panel.last_firmware_elf.clone().or_else(|| {
        Some(
            project_root()
                .join("target")
                .join("thumbv8m.main-none-eabihf")
                .join(if panel.options.profile == BuildProfile::Release {
                    "release"
                } else {
                    "debug"
                })
                .join("supren"),
        )
    });

    if defmt_transport == DefmtTransport::Rtt {
        // RTT requires an external debug probe tool — we can't decode it here
        let id = panel.next_id;
        panel.next_id += 1;
        panel.tabs.push(TaskTab {
            id,
            command: "serial-monitor".to_string(),
            label: "Monitor".to_string(),
            status: TaskStatus::Failed,
            logs: vec![
                "⚠ defmt-rtt decoding requires an external tool.".to_string(),
                "  Use probe-run or probe-rs RTT viewer to read the log stream.".to_string(),
            ],
            scroll: ScrollHandle::new(),
            error_count: 0,
            started_at: Instant::now(),
            duration: Some(Duration::ZERO),
            compile_count: 0,
            memory: vec![],
        });
        panel.active_tab = panel.tabs.len() - 1;
        cx.notify();
        return;
    }

    let id = panel.next_id;
    panel.next_id += 1;
    panel.tabs.push(TaskTab {
        id,
        command: "serial-monitor".to_string(),
        label: "Monitor".to_string(),
        status: TaskStatus::Running,
        logs: vec![format!("▶ Serial monitor — {}", port_name)],
        scroll: ScrollHandle::new(),
        error_count: 0,
        started_at: Instant::now(),
        duration: None,
        compile_count: 0,
        memory: vec![],
    });
    panel.active_tab = panel.tabs.len() - 1;
    cx.notify();

    let (tx, rx) = mpsc::channel::<Msg>();
    let (bootloader_tx, bootloader_rx) = std::sync::mpsc::sync_channel::<()>(1);
    let (stop_tx, stop_rx) = mpsc::sync_channel::<()>(1);
    panel.monitor_bootloader_tx = Some(bootloader_tx);
    panel.monitor_stop_tx = Some(stop_tx);

    std::thread::spawn(move || {
        // Try to load defmt table when transport is USB
        let defmt_table: Option<defmt_decoder::Table> = if defmt_transport == DefmtTransport::Usb {
            match elf_path {
                None => {
                    let _ = tx.send(Msg::Line(
                        "⚠ No firmware ELF — build firmware with +defmt-usb first.".to_string(),
                    ));
                    None
                }
                Some(ref path) => match std::fs::read(path) {
                    Err(e) => {
                        let _ = tx.send(Msg::Line(format!(
                            "⚠ Cannot read ELF: {} — raw bytes shown",
                            e
                        )));
                        None
                    }
                    Ok(bytes) => parse_defmt_table(&bytes, &tx),
                },
            }
        } else {
            None
        };

        let port = match serialport::new(&port_name, SERIAL_BAUD_RATE)
            .timeout(Duration::from_millis(20))
            .open()
        {
            Ok(p) => p,
            Err(e) => {
                let _ = tx.send(Msg::Line(format!("Error opening port: {}", e)));
                let _ = tx.send(Msg::Done(false));
                return;
            }
        };

        if let Some(ref table) = defmt_table {
            use supren_protocol::frame::{
                CobsDecoder, Frame, MAX_FRAME_SIZE, decode_frame, encode_frame,
            };
            use supren_protocol::messages::MessageType;
            let mut defmt_decoder = table.new_stream_decoder();
            let mut cobs = CobsDecoder::new();
            let mut buf = [0u8; 1024];
            let mut port = port;
            let mut stopped = false;
            // Send a HelloReq to kick the firmware's USB event loop.
            {
                let mut out = [0u8; MAX_FRAME_SIZE];
                let frame = Frame::new(MessageType::HelloReq as u8, 0, &[]);
                if let Ok(n) = encode_frame(frame, &mut out) {
                    let _ = port.write_all(&out[..n]);
                }
            }

            loop {
                if stop_rx.try_recv().is_ok() {
                    stopped = true;
                    break;
                }
                if bootloader_rx.try_recv().is_ok() {
                    let _ = port.set_baud_rate(1200);
                    // Firmware sees 1200 baud on next 50ms tick and reboots.
                    // Continue looping — next read will error on disconnect and break.
                }
                match port.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        for &byte in &buf[..n] {
                            if let Some(_frame_len) = cobs.feed(byte) {
                                let frame_buf = cobs.buffer_mut();
                                if let Ok(frame) = decode_frame(frame_buf)
                                    && frame.msg_type == MessageType::LogMessage as u8
                                {
                                    defmt_decoder.received(frame.payload);
                                    loop {
                                        match defmt_decoder.decode() {
                                            Ok(df) => {
                                                let msg = df.display(false).to_string();
                                                if tx.send(Msg::Line(msg)).is_err() {
                                                    return;
                                                }
                                            }
                                            Err(defmt_decoder::DecodeError::UnexpectedEof) => {
                                                break;
                                            }
                                            Err(defmt_decoder::DecodeError::Malformed) => {
                                                break;
                                            }
                                        }
                                    }
                                }
                                cobs.clear();
                            }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::TimedOut => continue,
                    Err(e) => {
                        let _ = tx.send(Msg::Line(format!("Port error: {}", e)));
                        break;
                    }
                }
            }
            if stopped {
                let _ = tx.send(Msg::Done(true));
                return;
            }
        } else {
            // Raw text mode
            let mut reader = std::io::BufReader::new(port);
            let mut stopped = false;
            loop {
                if stop_rx.try_recv().is_ok() {
                    stopped = true;
                    break;
                }
                if bootloader_rx.try_recv().is_ok() {
                    let _ = reader.get_mut().set_baud_rate(1200);
                }
                let mut line = String::new();
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        let s = line.trim_end_matches(['\r', '\n']).to_string();
                        if tx.send(Msg::Line(s)).is_err() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::TimedOut => continue,
                    Err(e) => {
                        let _ = tx.send(Msg::Line(format!("Port error: {}", e)));
                        break;
                    }
                }
            }
            if stopped {
                let _ = tx.send(Msg::Done(true));
                return;
            }
        }
        let _ = tx.send(Msg::Done(false));
    });

    cx.spawn(async move |this, cx| {
        loop {
            match rx.try_recv() {
                Ok(Msg::Line(line)) => {
                    this.update(cx, |panel, cx| {
                        if let Some(tab) = panel.tabs.iter_mut().find(|t| t.id == id) {
                            tab.logs.push(line);
                            if is_at_bottom(&tab.scroll) {
                                tab.scroll.scroll_to_bottom();
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
                Ok(Msg::Done(success)) => {
                    this.update(cx, |panel, cx| {
                        panel.monitor_stop_tx = None;
                        if let Some(tab) = panel.tabs.iter_mut().find(|t| t.id == id) {
                            tab.duration = Some(tab.started_at.elapsed());
                            tab.status = if success {
                                TaskStatus::Success
                            } else {
                                TaskStatus::Failed
                            };
                            tab.logs.push(if success {
                                "── Stopped ──".to_string()
                            } else {
                                "── Disconnected ──".to_string()
                            });
                        }
                        cx.notify();
                    })
                    .ok();
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    cx.background_spawn(async {
                        std::thread::sleep(Duration::from_millis(16));
                    })
                    .await;
                }
                Err(mpsc::TryRecvError::Disconnected) => break,
            }
        }
    })
    .detach();
}
