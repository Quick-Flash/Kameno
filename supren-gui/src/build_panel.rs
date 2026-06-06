/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder;
use gpui::{ClipboardItem, *};
use ui::{
    Sizable as _, Size,
    input::{InputEvent, InputState, SelectAll, TextInput},
    switch::Switch,
};

use supren_build::{MemoryInfo, find_supren_port, is_bootsel_mode, read_memory_summary};

use crate::scrollbar::{Scrollbar, ScrollbarShow};

const MAX_TABS: usize = 8;

#[derive(Clone, PartialEq)]
enum DeviceStatus {
    NotFound,
    Bootsel,
    Connected(String),
}

fn check_device_status() -> DeviceStatus {
    if is_bootsel_mode() {
        return DeviceStatus::Bootsel;
    }
    if let Some(port) = find_supren_port() {
        return DeviceStatus::Connected(port);
    }
    DeviceStatus::NotFound
}

// ── Build options ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
enum BuildProfile {
    Debug,
    Release,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DefmtTransport {
    None,
    Usb,
    Rtt,
}

struct BuildOptions {
    profile: BuildProfile,
    flash: bool,
    clean: bool,
    defmt: DefmtTransport,
}

impl BuildOptions {
    fn xtask_command(&self) -> &'static str {
        match (self.clean, self.profile, self.flash) {
            (false, BuildProfile::Debug, false) => "build-debug",
            (false, BuildProfile::Release, false) => "build-release",
            (false, BuildProfile::Debug, true) => "build-debug-deploy",
            (false, BuildProfile::Release, true) => "build-release-deploy",
            (true, BuildProfile::Debug, false) => "clean-build-debug",
            (true, BuildProfile::Release, false) => "clean-build-release",
            (true, BuildProfile::Debug, true) => "clean-build-debug-deploy",
            (true, BuildProfile::Release, true) => "clean-build-release-deploy",
        }
    }

    fn label(&self) -> String {
        let profile = match self.profile {
            BuildProfile::Debug => "Debug",
            BuildProfile::Release => "Release",
        };
        let defmt_suffix = match self.defmt {
            DefmtTransport::Usb => " +defmt-usb",
            DefmtTransport::Rtt => " +defmt-rtt",
            DefmtTransport::None => "",
        };
        let mut parts: Vec<&str> = Vec::new();
        if self.clean {
            parts.push("Clean");
        }
        parts.push("Build");
        if self.flash {
            parts.push("Flash");
        }
        format!("{} ({}{})", parts.join(" + "), profile, defmt_suffix)
    }
}

// ── Task tab ─────────────────────────────────────────────────────────────────

#[derive(Clone)]
enum TaskStatus {
    Running,
    Success,
    Failed,
}

enum Msg {
    Line(String),
    Done(bool),
}

struct TaskTab {
    id: usize,
    command: String,
    label: String,
    status: TaskStatus,
    logs: Vec<String>,
    scroll: ScrollHandle,
    error_count: usize,
    started_at: Instant,
    duration: Option<Duration>,
    compile_count: usize,
    memory: Vec<MemoryInfo>,
}

// ── Quick tasks (sidebar buttons) ────────────────────────────────────────────

const QUICK_TASKS: &[(&str, &str)] = &[
    ("fmt", "Format"),
    ("clippy", "Clippy"),
    ("test", "Test"),
    ("pre-commit", "Pre-Commit"),
    ("check-licenses", "Licenses"),
    ("deploy", "Deploy"),
    ("clean", "Clean"),
    ("build-gui-debug", "GUI (debug)"),
    ("build-gui-release", "GUI (release)"),
];

// ── Settings panel types ──────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct SchemaEntry {
    id: u16,
    name: String,
    entity_group: u8,
    flags: u8,
    constraints: [u8; 16],
    variants: Vec<(u8, String)>,
}

impl SchemaEntry {
    fn data_type(&self) -> u8 {
        (self.flags >> 4) & 0x0F
    }
    fn is_readonly(&self) -> bool {
        (self.flags & 0x02) != 0
    }
    fn is_utf8(&self) -> bool {
        (self.flags & 0x01) != 0
    }
}

#[derive(Clone, PartialEq)]
enum SettingsStatus {
    Connecting,
    LoadingSchema,
    LoadingValues,
    Ready,
    Error(String),
}

enum SettingsMsg {
    Connected,
    Schema(Vec<SchemaEntry>, HashMap<u8, String>),
    Values(Vec<(u16, Vec<u8>)>),
    ValuesDone,
    SetOk(u16),
    SetErr(u16, String),
    /// Values for one (entity_group, instance_idx) received while loading all instances.
    InstanceBatch(u8, u8, Vec<(u16, Vec<u8>)>),
    AllInstancesDone,
    SetInstanceOk(u8, u16),
    SetInstanceErr(u8, u16, String),
    Error(String),
    Done,
}

enum SettingsCmd {
    Set(u16, Vec<u8>),
    /// Write directly to a specific instance slot without changing the active selection.
    SetInstance(u8, u16, Vec<u8>),
}

/// Isolated GPUI view wrapping a TextInput.
///
/// Putting TextInput in its own view means InputState cursor-blink notifications
/// only re-render this small widget, not the entire settings list in BuildPanel.
struct InlineEditor {
    state: gpui::Entity<InputState>,
    /// Use compact (Small) sizing — for narrow contexts like the profile number selector.
    small: bool,
}

impl gpui::Render for InlineEditor {
    fn render(&mut self, window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        // `capture_key_down` fires before TextInput's `on_key_down` (capture phase = outermost
        // first). TextInput's on_key_down inserts at cursor position, ignoring any active
        // selection. `window.listener_for` gives us (&mut InputState, &mut Window, &mut
        // Context<InputState>) directly, so we can call EntityInputHandler::replace_text_in_range
        // with range=None which correctly replaces selected text.
        // Non-printable / control keys pass through so the library handles Enter, Delete, etc.
        div()
            .px_1()
            .rounded_sm()
            .bg(rgb(0x0d1117))
            .border_1()
            .border_color(rgb(0x30363d))
            .capture_key_down(window.listener_for(
                &self.state,
                |state, event: &KeyDownEvent, window, cx| {
                    let Some(text) = event.keystroke.key_char.clone() else {
                        return;
                    };
                    if text.is_empty() || text.chars().any(|c| c.is_control()) {
                        return;
                    }
                    EntityInputHandler::replace_text_in_range(state, None, &text, window, cx);
                    cx.stop_propagation();
                },
            ))
            .child(if self.small {
                TextInput::new(&self.state)
                    .with_size(Size::Small)
                    .appearance(false)
            } else {
                TextInput::new(&self.state).appearance(false)
            })
    }
}

struct SettingsState {
    status: SettingsStatus,
    schema: Vec<SchemaEntry>,
    values: HashMap<u16, Vec<u8>>,
    pending: HashMap<u16, Vec<u8>>,
    last_error: Option<String>,
    cmd_tx: mpsc::SyncSender<SettingsCmd>,
    scroll: ScrollHandle,
    /// Active inline text editor: (setting id, InlineEditor entity).
    editing: Option<(u16, gpui::Entity<InlineEditor>)>,
    /// Setting ID of `active_profile` in GlobalSettings, if found in schema.
    active_profile_id: Option<u16>,
    /// Maximum valid profile index (from active_profile constraints).
    active_profile_max: u8,
    /// Profile index when settings panel first opened, for "restore" affordance.
    original_profile: Option<u8>,
    /// Inline editor for typing a profile number directly.
    profile_editing: Option<gpui::Entity<InlineEditor>>,
    /// All instance data loaded from the device. Key = (entity_group, instance_idx).
    all_instances: HashMap<(u8, u8), HashMap<u16, Vec<u8>>>,
    /// Which profile slot (entity_group=1) the user is currently viewing.
    viewed_profile: u8,
    /// True once GetAllInstancesReq has completed.
    all_instances_loaded: bool,
    /// Pending writes to non-active instance slots. Key = (instance_idx, setting_id).
    pending_instance: HashMap<(u8, u16), Vec<u8>>,
    /// Group names received from the device: entity_group → raw protocol name.
    group_names: HashMap<u8, String>,
}

// ── BuildPanel ───────────────────────────────────────────────────────────────

pub struct BuildPanel {
    options: BuildOptions,
    tabs: Vec<TaskTab>,
    active_tab: usize,
    next_id: usize,
    tasks_scroll: ScrollHandle,
    show_errors_only: bool,
    device_status: DeviceStatus,
    last_firmware_elf: Option<PathBuf>,
    last_firmware_defmt: DefmtTransport,
    monitor_bootloader_tx: Option<std::sync::mpsc::SyncSender<()>>,
    monitor_stop_tx: Option<mpsc::SyncSender<()>>,
    settings: Option<SettingsState>,
    /// Collapsed state for each settings section key. True = collapsed.
    section_collapsed: HashMap<String, bool>,
}

impl BuildPanel {
    pub fn new() -> Self {
        Self {
            options: BuildOptions {
                profile: BuildProfile::Debug,
                flash: false,
                clean: false,
                defmt: DefmtTransport::None,
            },
            tabs: Vec::new(),
            active_tab: 0,
            next_id: 0,
            tasks_scroll: ScrollHandle::new(),
            show_errors_only: false,
            device_status: DeviceStatus::NotFound,
            last_firmware_elf: None,
            last_firmware_defmt: DefmtTransport::None,
            monitor_bootloader_tx: None,
            monitor_stop_tx: None,
            settings: None,
            section_collapsed: HashMap::new(),
        }
    }

    pub fn init(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                let status = check_device_status();
                this.update(cx, |panel, cx| {
                    if panel.device_status != status {
                        panel.device_status = status;
                        cx.notify();
                    }
                })
                .ok();
                cx.background_spawn(async {
                    std::thread::sleep(Duration::from_secs(2));
                })
                .await;
            }
        })
        .detach();
    }

    fn close_tab(&mut self, id: usize) {
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        if self.tabs[idx].command == "serial-monitor"
            && let Some(tx) = self.monitor_stop_tx.take()
        {
            let _ = tx.try_send(());
        }
        self.tabs.remove(idx);
        if self.tabs.is_empty() {
            self.active_tab = 0;
        } else {
            if idx < self.active_tab {
                self.active_tab -= 1;
            }
            self.active_tab = self.active_tab.min(self.tabs.len() - 1);
        }
    }

    fn monitor_is_running(&self) -> bool {
        self.monitor_stop_tx.is_some()
    }

    fn open_settings_panel(&mut self, cx: &mut Context<Self>) {
        if self.settings.is_some() {
            return;
        }
        // Signal monitor thread to release port; settings will retry port open.
        if let Some(tx) = self.monitor_stop_tx.take() {
            let _ = tx.try_send(());
        }
        let port_name = match &self.device_status {
            DeviceStatus::Connected(p) => p.clone(),
            _ => return,
        };

        let (msg_tx, msg_rx) = mpsc::channel::<SettingsMsg>();
        let (cmd_tx, cmd_rx) = mpsc::sync_channel::<SettingsCmd>(8);
        let msg_rx = std::sync::Arc::new(std::sync::Mutex::new(msg_rx));

        self.settings = Some(SettingsState {
            status: SettingsStatus::Connecting,
            schema: Vec::new(),
            values: HashMap::new(),
            pending: HashMap::new(),
            last_error: None,
            cmd_tx,
            scroll: ScrollHandle::new(),
            editing: None,
            active_profile_id: None,
            active_profile_max: 63,
            original_profile: None,
            profile_editing: None,
            all_instances: HashMap::new(),
            viewed_profile: 0,
            all_instances_loaded: false,
            pending_instance: HashMap::new(),
            group_names: HashMap::new(),
        });
        cx.notify();

        std::thread::spawn(move || {
            run_settings_protocol(port_name, msg_tx, cmd_rx);
        });

        cx.spawn(async move |this, cx| {
            loop {
                // Block the background thread on the channel rather than busy-polling.
                // recv_timeout returns as soon as a message arrives or after 100ms,
                // so the GUI thread is never woken needlessly.
                let rx = msg_rx.clone();
                let result = cx
                    .background_spawn(async move {
                        rx.lock().unwrap().recv_timeout(Duration::from_millis(100))
                    })
                    .await;

                let msg = match result {
                    Ok(msg) => msg,
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                };

                let done = this
                    .update(cx, |panel, cx| {
                        let Some(state) = &mut panel.settings else {
                            return true;
                        };
                        match msg {
                            SettingsMsg::Connected => {
                                state.status = SettingsStatus::LoadingSchema;
                            }
                            SettingsMsg::Schema(entries, names) => {
                                // Find the active-index selector for profiles.
                                // It's the "profiles" field in a group whose name starts with '_'.
                                let hidden_groups: std::collections::HashSet<u8> = names
                                    .iter()
                                    .filter(|(_, n)| n.starts_with('_'))
                                    .map(|(id, _)| *id)
                                    .collect();
                                if let Some(e) = entries.iter().find(|e| {
                                    e.name == "profiles" && hidden_groups.contains(&e.entity_group)
                                }) {
                                    state.active_profile_id = Some(e.id);
                                    state.active_profile_max = if (e.flags & 0x08) != 0 {
                                        e.constraints[1]
                                    } else {
                                        63
                                    };
                                }
                                state.group_names = names;
                                state.schema = entries;
                                state.status = SettingsStatus::LoadingValues;
                            }
                            SettingsMsg::Values(vals) => {
                                for (id, bytes) in vals {
                                    state.values.insert(id, bytes);
                                }
                            }
                            SettingsMsg::ValuesDone => {
                                // Record the profile that was active when settings first opened
                                // and initialise viewed_profile to match.
                                if state.original_profile.is_none()
                                    && let Some(id) = state.active_profile_id
                                {
                                    let cur = state
                                        .values
                                        .get(&id)
                                        .and_then(|b| b.first().copied())
                                        .unwrap_or(0);
                                    state.original_profile = Some(cur);
                                    state.viewed_profile = cur;
                                }
                                state.status = SettingsStatus::Ready;
                            }
                            SettingsMsg::InstanceBatch(group, idx, vals) => {
                                let slot = state.all_instances.entry((group, idx)).or_default();
                                for (id, bytes) in vals {
                                    slot.insert(id, bytes);
                                }
                            }
                            SettingsMsg::AllInstancesDone => {
                                state.all_instances_loaded = true;
                            }
                            SettingsMsg::SetOk(id) => {
                                if let Some(v) = state.pending.remove(&id) {
                                    state.values.insert(id, v.clone());
                                    // Active-profile selector changed: seed `values` from the
                                    // new slot's snapshot so the display doesn't bleed the old
                                    // slot's data into every setting after the switch.
                                    if Some(id) == state.active_profile_id
                                        && let Some(&new_idx) = v.first()
                                    {
                                        state.viewed_profile = new_idx;
                                        if let Some(slot) = state.all_instances.get(&(1u8, new_idx))
                                        {
                                            for (&sid, bytes) in slot {
                                                state.values.insert(sid, bytes.clone());
                                            }
                                        }
                                    }
                                }
                                state.last_error = None;
                            }
                            SettingsMsg::SetErr(id, msg) => {
                                state.pending.remove(&id);
                                state.last_error = Some(msg);
                            }
                            SettingsMsg::SetInstanceOk(instance_idx, id) => {
                                if let Some(v) = state.pending_instance.remove(&(instance_idx, id))
                                {
                                    // Resolve entity_group from schema so the snapshot key is
                                    // correct for any future multi-instance entity, not just Profile.
                                    let entity_group = state
                                        .schema
                                        .iter()
                                        .find(|e| e.id == id)
                                        .map(|e| e.entity_group)
                                        .unwrap_or(1);
                                    state
                                        .all_instances
                                        .entry((entity_group, instance_idx))
                                        .or_default()
                                        .insert(id, v.clone());
                                    // Update live values only for the active profile slot.
                                    // Guard with active_profile_id so this only fires for the
                                    // entity_group that owns the profile selector.
                                    let profile_group = state
                                        .active_profile_id
                                        .and_then(|aid| state.schema.iter().find(|e| e.id == aid))
                                        .map(|e| e.entity_group);
                                    if Some(entity_group) == profile_group {
                                        let active = state
                                            .active_profile_id
                                            .and_then(|aid| state.values.get(&aid))
                                            .and_then(|b| b.first().copied())
                                            .unwrap_or(0);
                                        if instance_idx == active {
                                            state.values.insert(id, v);
                                        }
                                    }
                                }
                                state.last_error = None;
                            }
                            SettingsMsg::SetInstanceErr(instance_idx, id, msg) => {
                                state.pending_instance.remove(&(instance_idx, id));
                                state.last_error = Some(msg);
                            }
                            SettingsMsg::Error(msg) => {
                                state.status = SettingsStatus::Error(msg);
                            }
                            SettingsMsg::Done => {
                                if !matches!(state.status, SettingsStatus::Error(_)) {
                                    state.status =
                                        SettingsStatus::Error("Disconnected".to_string());
                                }
                                cx.notify();
                                return true;
                            }
                        }
                        cx.notify();
                        false
                    })
                    .unwrap_or(true);
                if done {
                    break;
                }
            }
        })
        .detach();
    }

    fn render_settings_content(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(state) = &self.settings else {
            return div().into_any_element();
        };

        let status_str = match &state.status {
            SettingsStatus::Connecting => "Connecting…".to_string(),
            SettingsStatus::LoadingSchema => {
                format!("Loading schema… ({} entries)", state.schema.len())
            }
            SettingsStatus::LoadingValues => {
                format!("Loading values… ({} settings)", state.schema.len())
            }
            SettingsStatus::Ready => format!("{} settings", state.schema.len()),
            SettingsStatus::Error(e) => format!("Error: {}", e),
        };
        let is_ready = state.status == SettingsStatus::Ready;
        let last_err = state.last_error.clone();
        let has_any_pending = !state.pending.is_empty() || !state.pending_instance.is_empty();

        let toolbar = div()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .h(px(32.))
            .bg(rgb(0x161b22))
            .border_b_1()
            .border_color(rgb(0x21262d))
            .child(div().text_sm().text_color(rgb(0xc9d1d9)).child("Settings"))
            .child(div().flex_1())
            .when_some(last_err, |el, err| {
                el.child(div().text_xs().text_color(rgb(0xf87171)).child(err))
            })
            .when(has_any_pending, |el| {
                el.child(
                    div()
                        .id("settings-apply-all")
                        .px_2()
                        .py_px()
                        .rounded_sm()
                        .text_xs()
                        .bg(rgb(0x1f6feb))
                        .text_color(rgb(0xffffff))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x388bfd)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(s) = &mut this.settings {
                                for (id, bytes) in s.pending.clone() {
                                    let _ = s.cmd_tx.try_send(SettingsCmd::Set(id, bytes));
                                }
                                for ((inst, id), bytes) in s.pending_instance.clone() {
                                    let _ = s
                                        .cmd_tx
                                        .try_send(SettingsCmd::SetInstance(inst, id, bytes));
                                }
                            }
                            cx.notify();
                        }))
                        .child("Apply All"),
                )
            })
            .child(div().text_xs().text_color(rgb(0x6b7280)).child(status_str));

        if !is_ready {
            let is_err = matches!(state.status, SettingsStatus::Error(_));
            let body_text = match &state.status {
                SettingsStatus::Connecting => "Connecting to device…".to_string(),
                SettingsStatus::LoadingSchema => "Fetching schema…".to_string(),
                SettingsStatus::LoadingValues => "Fetching current values…".to_string(),
                SettingsStatus::Error(e) => e.clone(),
                SettingsStatus::Ready => unreachable!(),
            };
            return div()
                .flex_1()
                .flex()
                .flex_col()
                .bg(rgb(0x0d1117))
                .child(toolbar)
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .text_color(if is_err { rgb(0xf87171) } else { rgb(0x6b7280) })
                        .child(body_text),
                )
                .into_any_element();
        }

        let schema = state.schema.clone();
        let values = state.values.clone();
        let pending = state.pending.clone();
        let pending_instance = state.pending_instance.clone();
        let scroll = state.scroll.clone();
        let editing_id = state.editing.as_ref().map(|(id, _)| *id);
        let editing_entity = state.editing.as_ref().map(|(_, e)| e.clone());
        let active_profile_id = state.active_profile_id;
        let active_profile_max = state.active_profile_max;
        let active_profile = active_profile_id
            .and_then(|id| pending.get(&id).or_else(|| values.get(&id)))
            .and_then(|b| b.first().copied())
            .unwrap_or(0);
        let viewed_profile = state.viewed_profile;
        let all_instances = state.all_instances.clone();
        let all_instances_loaded = state.all_instances_loaded;
        let profile_editing = state.profile_editing.clone();
        let is_editing_profile = profile_editing.is_some();
        let group_names = state.group_names.clone();

        // Groups whose name starts with '_' are internal — hide them from the rendered list.
        let hidden_groups: std::collections::HashSet<u8> = group_names
            .iter()
            .filter(|(_, n)| n.starts_with('_'))
            .map(|(id, _)| *id)
            .collect();

        let mut sorted = schema.clone();
        sorted.retain(|e| !hidden_groups.contains(&e.entity_group));
        sorted.sort_by_key(|e| (e.entity_group, e.name.clone()));

        let mut rows: Vec<AnyElement> = Vec::new();
        let mut cur_group: Option<u8> = None;
        let mut cur_path_stack: Vec<String> = Vec::new();

        for entry in &sorted {
            let group = entry.entity_group;
            let id = entry.id;
            let dtype = entry.data_type();
            let is_ro = entry.is_readonly();
            let is_utf8 = entry.is_utf8();
            let constraints = entry.constraints;
            let flags = entry.flags;

            // === Group header ===
            if cur_group != Some(group) {
                cur_group = Some(group);
                cur_path_stack.clear();

                let group_label: String = group_names
                    .get(&group)
                    .map(|n| n.replace('_', " ").trim().to_uppercase())
                    .unwrap_or_else(|| format!("GROUP {}", group));
                let gkey = format!("g:{}", group);
                let is_collapsed = *self.section_collapsed.get(&gkey).unwrap_or(&false);
                let chevron = if is_collapsed { "▶" } else { "▼" };
                let gkey2 = gkey.clone();
                let mut hdr = div()
                    .id(ElementId::Integer((9u64 << 32) | group as u64))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .pt_4()
                    .pb_1()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x0d1117)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let v = this.section_collapsed.entry(gkey2.clone()).or_insert(false);
                        *v = !*v;
                        cx.notify();
                    }))
                    .child(div().text_xs().text_color(rgb(0x484f58)).child(chevron))
                    .child(div().text_xs().text_color(rgb(0x8b949e)).child(group_label));

                // Profile selector — only for entity_group 1 when active_profile is known
                if group == 1 && active_profile_id.is_some() {
                    {
                        let cur = viewed_profile;
                        let max = active_profile_max;

                        let prev_btn = div()
                            .id(ElementId::Integer(0xB001u64))
                            .w(px(16.))
                            .h(px(16.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .text_xs()
                            .flex_shrink_0()
                            .bg(rgb(0x21262d))
                            .text_color(if cur > 0 {
                                rgb(0x8b949e)
                            } else {
                                rgb(0x3a3f48)
                            })
                            .when(cur > 0 && !is_editing_profile, |el| {
                                el.cursor_pointer()
                                    .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        if let Some(s) = &mut this.settings {
                                            s.viewed_profile = cur - 1;
                                        }
                                        cx.notify();
                                    }))
                            })
                            .child("◀");

                        let next_btn = div()
                            .id(ElementId::Integer(0xB002u64))
                            .w(px(16.))
                            .h(px(16.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .text_xs()
                            .flex_shrink_0()
                            .bg(rgb(0x21262d))
                            .text_color(if cur < max {
                                rgb(0x8b949e)
                            } else {
                                rgb(0x3a3f48)
                            })
                            .when(cur < max && !is_editing_profile, |el| {
                                el.cursor_pointer()
                                    .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        if let Some(s) = &mut this.settings {
                                            s.viewed_profile = cur + 1;
                                        }
                                        cx.notify();
                                    }))
                            })
                            .child("▶");

                        // Centre piece: either an inline editor or a clickable "N / max" label
                        let centre: AnyElement = if let Some(editor) = profile_editing.clone() {
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(div().w(px(52.)).child(editor))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(0x484f58))
                                        .child(format!("/ {}", max)),
                                )
                                .into_any_element()
                        } else {
                            let cur_str = cur.to_string();
                            div()
                                .id(ElementId::Integer(0xB003u64))
                                .flex()
                                .items_center()
                                .gap_1()
                                .cursor_pointer()
                                .px_1()
                                .rounded_sm()
                                .hover(|s| s.bg(rgb(0x1c2128)))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    let input = cx.new(|cx| {
                                        InputState::new(window, cx).default_value(cur_str.as_str())
                                    });
                                    let fh = input.read(cx).focus_handle(cx);
                                    window.focus(&fh, cx);
                                    window.dispatch_action(Box::new(SelectAll), cx);
                                    let editor = cx.new(|_| InlineEditor {
                                        state: input.clone(),
                                        small: true, // compact for narrow header context
                                    });
                                    cx.subscribe(
                                        &input,
                                        move |this: &mut BuildPanel, _, ev: &InputEvent, cx| {
                                            if matches!(ev, InputEvent::PressEnter { .. }) {
                                                if let Some(s) = &mut this.settings {
                                                    let text =
                                                        s.profile_editing.as_ref().map(|e| {
                                                            e.read(cx)
                                                                .state
                                                                .read(cx)
                                                                .value()
                                                                .to_string()
                                                        });
                                                    s.profile_editing = None;
                                                    if let Some(text) = text
                                                        && let Ok(idx) = text.trim().parse::<u8>()
                                                    {
                                                        s.viewed_profile =
                                                            idx.min(s.active_profile_max);
                                                    }
                                                }
                                                cx.notify();
                                            }
                                        },
                                    )
                                    .detach();
                                    if let Some(s) = &mut this.settings {
                                        s.profile_editing = Some(editor);
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(0xc9d1d9))
                                        .child(format!("{}", cur)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(0x484f58))
                                        .child(format!("/ {}", max)),
                                )
                                .when(!all_instances_loaded, |el| {
                                    el.child(
                                        div().text_xs().text_color(rgb(0x484f58)).child("loading…"),
                                    )
                                })
                                .when(all_instances_loaded && cur == active_profile, |el| {
                                    el.child(
                                        div().text_xs().text_color(rgb(0x34d399)).child("active"),
                                    )
                                })
                                .into_any_element()
                        };

                        // "Set Active" — makes the viewed profile the device's active profile.
                        // Only shown when viewing a non-active slot.
                        let set_active_btn: Option<AnyElement> =
                            if all_instances_loaded && cur != active_profile {
                                active_profile_id.map(|ap_id| {
                                    div()
                                        .id(ElementId::Integer(0xB005u64))
                                        .px_2()
                                        .py_px()
                                        .rounded_sm()
                                        .text_xs()
                                        .bg(rgb(0x1f6feb))
                                        .text_color(rgb(0xffffff))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(0x388bfd)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            if let Some(s) = &mut this.settings {
                                                s.pending.insert(ap_id, vec![cur]);
                                                let _ = s
                                                    .cmd_tx
                                                    .try_send(SettingsCmd::Set(ap_id, vec![cur]));
                                            }
                                            cx.notify();
                                        }))
                                        .child("Set Active")
                                        .into_any_element()
                                })
                            } else {
                                None
                            };

                        // "Go to active" — jump to whichever slot the device is running.
                        let restore_btn: Option<AnyElement> =
                            if all_instances_loaded && cur != active_profile {
                                Some(
                                    div()
                                        .id(ElementId::Integer(0xB004u64))
                                        .px_2()
                                        .py_px()
                                        .rounded_sm()
                                        .text_xs()
                                        .bg(rgb(0x21262d))
                                        .text_color(rgb(0x8b949e))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            if let Some(s) = &mut this.settings {
                                                s.viewed_profile = active_profile;
                                            }
                                            cx.notify();
                                        }))
                                        .child(format!("→ active ({})", active_profile))
                                        .into_any_element(),
                                )
                            } else {
                                None
                            };

                        hdr = hdr.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(prev_btn)
                                .child(centre)
                                .child(next_btn)
                                .when_some(set_active_btn, |el, btn| el.child(btn))
                                .when_some(restore_btn, |el, btn| el.child(btn)),
                        );
                    }
                }

                rows.push(
                    hdr.child(div().flex_1().h(px(1.)).bg(rgb(0x21262d)))
                        .into_any_element(),
                );
            }

            // Skip if group is collapsed
            let gkey = format!("g:{}", group);
            if *self.section_collapsed.get(&gkey).unwrap_or(&false) {
                continue;
            }

            // === Arbitrary-depth sub-group headers ===
            // Split name on '.': all segments but the last are hierarchy, last is the leaf.
            let segs: Vec<&str> = entry.name.split('.').collect();
            let n = segs.len();
            let prefix: Vec<&str> = segs[..n.saturating_sub(1)].to_vec();
            let leaf = *segs.last().unwrap_or(&entry.name.as_str());

            // Find where current path diverges from the previous entry's path
            let common = prefix
                .iter()
                .zip(cur_path_stack.iter())
                .take_while(|(a, b)| **a == b.as_str())
                .count();

            // Emit a collapsible header for each new prefix segment
            for depth in common..prefix.len() {
                let path_so_far = prefix[..=depth].join(".");
                let sk = format!("g:{}:{}", group, path_so_far);

                // Only show this header if all its ancestors are expanded
                let ancestors_ok = (0..depth).all(|d| {
                    let ap = prefix[..=d].join(".");
                    !*self
                        .section_collapsed
                        .get(&format!("g:{}:{}", group, ap))
                        .unwrap_or(&false)
                });
                if !ancestors_ok {
                    continue;
                }

                let seg_display = prefix[depth].to_string();
                let is_collapsed = *self.section_collapsed.get(&sk).unwrap_or(&false);
                let chevron = if is_collapsed { "▶" } else { "▼" };
                let sk2 = sk;
                let divider_col = if depth == 0 {
                    rgb(0x1c2128)
                } else {
                    rgb(0x161b22)
                };
                let eid = (20u64 + depth as u64) << 48
                    | (group as u64) << 32
                    | str_djb2(&path_so_far) as u64;

                let hdr = div()
                    .id(ElementId::Integer(eid))
                    .flex()
                    .items_center()
                    .gap_2()
                    .pr_3()
                    .py_1()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x0d1117)));

                let hdr = hdr.pl(px(24.0 + 16.0 * depth as f32));

                rows.push(
                    hdr.on_click(cx.listener(move |this, _, _, cx| {
                        let v = this.section_collapsed.entry(sk2.clone()).or_insert(false);
                        *v = !*v;
                        cx.notify();
                    }))
                    .child(div().text_xs().text_color(rgb(0x484f58)).child(chevron))
                    .child(div().text_xs().text_color(rgb(0x6b7280)).child(seg_display))
                    .child(div().flex_1().h(px(1.)).bg(divider_col))
                    .into_any_element(),
                );
            }

            // Update path stack to current entry's prefix
            cur_path_stack = prefix.iter().map(|s| s.to_string()).collect();

            // Skip leaf if any prefix level is collapsed
            let leaf_visible = prefix.iter().enumerate().all(|(d, _)| {
                let p = prefix[..=d].join(".");
                !*self
                    .section_collapsed
                    .get(&format!("g:{}:{}", group, p))
                    .unwrap_or(&false)
            });
            if !leaf_visible {
                continue;
            }

            // === Setting row ===
            // For any entity group, if all instances are loaded, prefer the locally-stored
            // instance data for the viewed slot. For entity_group=1 (Profile) the viewed slot
            // is viewed_profile; for all other groups it is always slot 0.
            let viewed_idx = if entry.entity_group == 1 {
                viewed_profile
            } else {
                0u8
            };
            let viewing_active = entry.entity_group != 1 || viewed_profile == active_profile;

            let eff_bytes = if viewing_active {
                // Active slot: pending → live values → initial snapshot fallback.
                pending.get(&id).cloned().or_else(|| {
                    values.get(&id).cloned().or_else(|| {
                        all_instances
                            .get(&(entry.entity_group, viewed_idx))
                            .and_then(|m| m.get(&id))
                            .cloned()
                    })
                })
            } else {
                // Non-active slot: instance-pending → snapshot.
                pending_instance
                    .get(&(viewed_idx, id))
                    .cloned()
                    .or_else(|| {
                        all_instances
                            .get(&(entry.entity_group, viewed_idx))
                            .and_then(|m| m.get(&id))
                            .cloned()
                    })
            };
            let has_pending = if viewing_active {
                pending.contains_key(&id)
            } else {
                pending_instance.contains_key(&(viewed_idx, id))
            };
            let display = eff_bytes
                .as_deref()
                .map(|b| format_setting_value(entry, b))
                .unwrap_or_else(|| "—".to_string());
            // True when display carries no meaningful value (loading or empty field).
            let display_is_empty = display == "—" || display == "(empty)";

            let is_editing = editing_id == Some(id);
            let this_edit_entity = if is_editing {
                editing_entity.clone()
            } else {
                None
            };

            let type_label = setting_type_label(dtype, is_utf8);
            let hint = constraint_hint(dtype, constraints, flags);

            let name_col = div()
                .w(px(200.))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_end()
                        .flex_wrap()
                        .gap_x_1()
                        .when(!prefix.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x3a4350))
                                    .child(format!("{}.", prefix.join("."))),
                            )
                        })
                        .child(
                            div()
                                .text_sm()
                                .text_color(if is_ro { rgb(0x6b7280) } else { rgb(0xc9d1d9) })
                                .child(leaf.to_string()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().text_xs().text_color(rgb(0x384050)).child(type_label))
                        .when_some(hint, |el, h| {
                            el.child(
                                div()
                                    .text_xs()
                                    .px_1()
                                    .rounded_sm()
                                    .bg(rgb(0x1c2128))
                                    .text_color(rgb(0x58a6d0))
                                    .child(h),
                            )
                        }),
                );

            // Numeric types (0..=9) handle their own editing inline so −/+ stay visible.
            // This top-level editing path only handles string/bytes (dtype 12).
            let row_content: AnyElement = if is_editing && dtype == 12 {
                let edit_entity = this_edit_entity.unwrap();
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_1()
                    .child(div().flex_1().child(edit_entity.clone()))
                    .child(
                        div()
                            .id(ElementId::Integer((6u64 << 20) | id as u64))
                            .px_2()
                            .py_px()
                            .rounded_sm()
                            .text_xs()
                            .bg(rgb(0x238636))
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x2ea043)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                commit_inline_edit(
                                    this,
                                    id,
                                    dtype,
                                    constraints,
                                    flags,
                                    is_utf8,
                                    viewing_active,
                                    viewed_idx,
                                    cx,
                                );
                            }))
                            .child("Save"),
                    )
                    .child(
                        div()
                            .id(ElementId::Integer((7u64 << 20) | id as u64))
                            .px_2()
                            .py_px()
                            .rounded_sm()
                            .text_xs()
                            .bg(rgb(0x21262d))
                            .text_color(rgb(0x8b949e))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(s) = &mut this.settings {
                                    s.editing = None;
                                }
                                cx.notify();
                            }))
                            .child("Cancel"),
                    )
                    .into_any_element()
            } else if is_ro {
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_1()
                    .child(
                        div()
                            .text_sm()
                            .font_family("monospace")
                            .text_color(if display_is_empty {
                                rgb(0x3a4350)
                            } else {
                                rgb(0x6b7280)
                            })
                            .when(display_is_empty, |el| el.italic())
                            .child(display.clone()),
                    )
                    .into_any_element()
            } else {
                match dtype {
                    11 => {
                        let cur = eff_bytes
                            .as_deref()
                            .and_then(|b| b.first().copied())
                            .unwrap_or(0);
                        let vars = entry.variants.clone();
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_1()
                            .child(div().flex().gap_1().children(vars.iter().map(|(v, name)| {
                                let v = *v;
                                let vname = name.clone();
                                let active = cur == v;
                                div()
                                    .id(ElementId::Integer(
                                        (1u64 << 20) | (id as u64) << 8 | v as u64,
                                    ))
                                    .px_2()
                                    .py_px()
                                    .rounded_sm()
                                    .text_xs()
                                    .cursor_pointer()
                                    .when(active, |el| {
                                        el.bg(rgb(0x1f6feb)).text_color(rgb(0xffffff))
                                    })
                                    .when(!active, |el| {
                                        el.bg(rgb(0x21262d)).text_color(rgb(0x8b949e)).hover(|s| {
                                            s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9))
                                        })
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(s) = &mut this.settings {
                                            if viewing_active {
                                                s.pending.insert(id, vec![v]);
                                            } else {
                                                s.pending_instance
                                                    .insert((viewed_idx, id), vec![v]);
                                            }
                                        }
                                        cx.notify();
                                    }))
                                    .child(vname)
                            })))
                            .child(apply_button(
                                id,
                                has_pending,
                                viewing_active,
                                viewed_idx,
                                cx,
                            ))
                            .into_any_element()
                    }
                    10 => {
                        let cur = eff_bytes
                            .as_deref()
                            .and_then(|b| b.first().copied())
                            .unwrap_or(0)
                            != 0;
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_1()
                            .child(
                                Switch::new(ElementId::Integer((2u64 << 20) | (id as u64)))
                                    .checked(cur)
                                    .on_click(cx.listener(move |this, is_on, _, cx| {
                                        if let Some(s) = &mut this.settings {
                                            if viewing_active {
                                                s.pending.insert(id, vec![*is_on as u8]);
                                            } else {
                                                s.pending_instance
                                                    .insert((viewed_idx, id), vec![*is_on as u8]);
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(apply_button(
                                id,
                                has_pending,
                                viewing_active,
                                viewed_idx,
                                cx,
                            ))
                            .into_any_element()
                    }
                    0..=9 => {
                        // Numeric: tight group of [editor/value] [−] [+] always together,
                        // with Save/Cancel or Apply on the right.
                        let display_clone = display.clone();
                        let edit_entity = this_edit_entity.clone();
                        let value_or_editor: AnyElement = if is_editing {
                            let edit = edit_entity.unwrap();
                            div().min_w(px(100.)).child(edit).into_any_element()
                        } else {
                            div()
                                .id(ElementId::Integer((5u64 << 20) | id as u64))
                                .px_2()
                                .py_px()
                                .rounded_sm()
                                .text_sm()
                                .font_family("monospace")
                                .cursor_pointer()
                                .text_color(if has_pending {
                                    rgb(0xfbbf24)
                                } else {
                                    rgb(0x8b949e)
                                })
                                .hover(|s| s.bg(rgb(0x1c2128)).text_color(rgb(0xc9d1d9)))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let input = cx.new(|cx| {
                                        InputState::new(window, cx)
                                            .default_value(display_clone.as_str())
                                    });
                                    let fh = input.read(cx).focus_handle(cx);
                                    window.focus(&fh, cx);
                                    window.dispatch_action(Box::new(SelectAll), cx);
                                    let editor = cx.new(|_| InlineEditor {
                                        state: input.clone(),
                                        small: false,
                                    });
                                    cx.subscribe(
                                        &input,
                                        move |this: &mut BuildPanel, _, ev: &InputEvent, cx| {
                                            if matches!(ev, InputEvent::PressEnter { .. }) {
                                                commit_inline_edit(
                                                    this,
                                                    id,
                                                    dtype,
                                                    constraints,
                                                    flags,
                                                    is_utf8,
                                                    viewing_active,
                                                    viewed_idx,
                                                    cx,
                                                );
                                            }
                                        },
                                    )
                                    .detach();
                                    if let Some(s) = &mut this.settings {
                                        s.editing = Some((id, editor));
                                    }
                                    cx.notify();
                                }))
                                .child(display.clone())
                                .into_any_element()
                        };

                        let right_btns: AnyElement = if is_editing {
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .id(ElementId::Integer((6u64 << 20) | id as u64))
                                        .px_2()
                                        .py_px()
                                        .rounded_sm()
                                        .text_xs()
                                        .bg(rgb(0x238636))
                                        .text_color(rgb(0xffffff))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(0x2ea043)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            commit_inline_edit(
                                                this,
                                                id,
                                                dtype,
                                                constraints,
                                                flags,
                                                is_utf8,
                                                viewing_active,
                                                viewed_idx,
                                                cx,
                                            );
                                        }))
                                        .child("Save"),
                                )
                                .child(
                                    div()
                                        .id(ElementId::Integer((7u64 << 20) | id as u64))
                                        .px_2()
                                        .py_px()
                                        .rounded_sm()
                                        .text_xs()
                                        .bg(rgb(0x21262d))
                                        .text_color(rgb(0x8b949e))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(s) = &mut this.settings {
                                                s.editing = None;
                                            }
                                            cx.notify();
                                        }))
                                        .child("Cancel"),
                                )
                                .into_any_element()
                        } else {
                            apply_button(id, has_pending, viewing_active, viewed_idx, cx)
                        };

                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(value_or_editor)
                                    .child(step_btn(
                                        "−",
                                        (8u64 << 20) | id as u64,
                                        StepBtnParams {
                                            id,
                                            dir: -1,
                                            dtype,
                                            constraints,
                                            flags,
                                            viewing_active,
                                            viewed_idx,
                                        },
                                        cx,
                                    ))
                                    .child(step_btn(
                                        "+",
                                        (9u64 << 20) | id as u64,
                                        StepBtnParams {
                                            id,
                                            dir: 1,
                                            dtype,
                                            constraints,
                                            flags,
                                            viewing_active,
                                            viewed_idx,
                                        },
                                        cx,
                                    )),
                            )
                            .child(div().flex_1())
                            .child(right_btns)
                            .into_any_element()
                    }
                    12 => {
                        // String/bytes: click value to open inline editor
                        let display_clone = display.clone();
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .flex_1()
                            .child(
                                div()
                                    .id(ElementId::Integer((5u64 << 20) | id as u64))
                                    .flex_1()
                                    .px_2()
                                    .py_px()
                                    .rounded_sm()
                                    .text_sm()
                                    .font_family("monospace")
                                    .cursor_pointer()
                                    .text_color(if has_pending {
                                        rgb(0xfbbf24)
                                    } else if display_is_empty {
                                        rgb(0x3a4350)
                                    } else {
                                        rgb(0x8b949e)
                                    })
                                    .when(display_is_empty, |el| el.italic())
                                    .hover(|s| s.bg(rgb(0x1c2128)).text_color(rgb(0xc9d1d9)))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let input = cx.new(|cx| {
                                            InputState::new(window, cx)
                                                .default_value(display_clone.as_str())
                                        });
                                        let fh = input.read(cx).focus_handle(cx);
                                        window.focus(&fh, cx);
                                        window.dispatch_action(Box::new(SelectAll), cx);
                                        let editor = cx.new(|_| InlineEditor {
                                            state: input.clone(),
                                            small: false,
                                        });
                                        cx.subscribe(
                                            &input,
                                            move |this: &mut BuildPanel, _, ev: &InputEvent, cx| {
                                                if matches!(ev, InputEvent::PressEnter { .. }) {
                                                    commit_inline_edit(
                                                        this,
                                                        id,
                                                        dtype,
                                                        constraints,
                                                        flags,
                                                        is_utf8,
                                                        viewing_active,
                                                        viewed_idx,
                                                        cx,
                                                    );
                                                }
                                            },
                                        )
                                        .detach();
                                        if let Some(s) = &mut this.settings {
                                            s.editing = Some((id, editor));
                                        }
                                        cx.notify();
                                    }))
                                    .child(display.clone()),
                            )
                            .child(apply_button(
                                id,
                                has_pending,
                                viewing_active,
                                viewed_idx,
                                cx,
                            ))
                            .into_any_element()
                    }
                    _ => div().flex_1().into_any_element(),
                }
            };

            let base_row = div()
                .flex()
                .items_center()
                .gap_3()
                .pr_3()
                .py_2()
                .border_b_1()
                .border_color(rgb(0x161b22))
                .when(!is_editing, |el| el.hover(|s| s.bg(rgb(0x0d1117))));

            let base_row = if prefix.is_empty() {
                base_row.px_3()
            } else {
                base_row.pl(px(24.0 + 12.0 * prefix.len() as f32)).pr_3()
            };

            rows.push(
                base_row
                    .child(name_col)
                    .child(row_content)
                    .into_any_element(),
            );
        }

        div()
            .flex_1()
            .flex()
            .flex_col()
            .bg(rgb(0x0d1117))
            .child(toolbar)
            .child(
                div()
                    .flex_1()
                    .relative()
                    .child(
                        div()
                            .id("settings-scroll")
                            .absolute()
                            .inset_0()
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .flex()
                            .flex_col()
                            .children(rows),
                    )
                    .child(Scrollbar::vertical(&scroll).show(ScrollbarShow::Always)),
            )
            .into_any_element()
    }

    fn open_serial_monitor(&mut self, cx: &mut Context<Self>) {
        let port_name = match &self.device_status {
            DeviceStatus::Connected(p) => p.clone(),
            _ => return,
        };

        // Already monitoring → focus it
        if let Some(idx) = self
            .tabs
            .iter()
            .position(|t| t.command == "serial-monitor" && matches!(t.status, TaskStatus::Running))
        {
            self.active_tab = idx;
            cx.notify();
            return;
        }

        // Use the current UI toggle — don't require a prior GUI build to activate defmt.
        let defmt_transport = self.options.defmt;
        // Prefer a known ELF from the last build; fall back to the standard output path.
        let elf_path = self.last_firmware_elf.clone().or_else(|| {
            Some(
                project_root()
                    .join("target")
                    .join("thumbv8m.main-none-eabihf")
                    .join(if self.options.profile == BuildProfile::Release {
                        "release"
                    } else {
                        "debug"
                    })
                    .join("supren"),
            )
        });

        if defmt_transport == DefmtTransport::Rtt {
            // RTT requires an external debug probe tool — we can't decode it here
            let id = self.next_id;
            self.next_id += 1;
            self.tabs.push(TaskTab {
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
            self.active_tab = self.tabs.len() - 1;
            cx.notify();
            return;
        }

        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(TaskTab {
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
        self.active_tab = self.tabs.len() - 1;
        cx.notify();

        let (tx, rx) = mpsc::channel::<Msg>();
        let (bootloader_tx, bootloader_rx) = std::sync::mpsc::sync_channel::<()>(1);
        let (stop_tx, stop_rx) = mpsc::sync_channel::<()>(1);
        self.monitor_bootloader_tx = Some(bootloader_tx);
        self.monitor_stop_tx = Some(stop_tx);

        std::thread::spawn(move || {
            // Try to load defmt table when transport is USB
            let defmt_table: Option<defmt_decoder::Table> = if defmt_transport
                == DefmtTransport::Usb
            {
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

            let port = match serialport::new(&port_name, 115200)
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
            } else {
                // Raw text mode
                let mut reader = std::io::BufReader::new(port);
                loop {
                    if stop_rx.try_recv().is_ok() {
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
                    Ok(Msg::Done(_)) => {
                        this.update(cx, |panel, cx| {
                            panel.monitor_stop_tx = None;
                            if let Some(tab) = panel.tabs.iter_mut().find(|t| t.id == id) {
                                tab.duration = Some(tab.started_at.elapsed());
                                tab.status = TaskStatus::Failed;
                                tab.logs.push("── Disconnected ──".to_string());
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

    fn spawn_task(&mut self, command: &str, label: &str, cx: &mut Context<Self>) {
        // Already running → focus it, refuse duplicate
        if let Some(idx) = self
            .tabs
            .iter()
            .position(|t| t.command == command && matches!(t.status, TaskStatus::Running))
        {
            self.active_tab = idx;
            cx.notify();
            return;
        }

        // Deploy command: signal monitor to send 1200-baud touch so firmware enters BOOTSEL.
        if command.contains("deploy")
            && let Some(tx) = &self.monitor_bootloader_tx
        {
            let _ = tx.try_send(());
        }

        // Finished run of same command → overwrite that tab
        let id = if let Some(idx) = self.tabs.iter().position(|t| t.command == command) {
            let new_id = self.next_id;
            self.next_id += 1;
            let tab = &mut self.tabs[idx];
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
            self.active_tab = idx;
            new_id
        } else {
            // Auto-evict oldest finished tab when at limit
            if self.tabs.len() >= MAX_TABS
                && let Some(evict) = self
                    .tabs
                    .iter()
                    .position(|t| !matches!(t.status, TaskStatus::Running))
            {
                self.tabs.remove(evict);
                if evict < self.active_tab {
                    self.active_tab = self.active_tab.saturating_sub(1);
                }
            }
            let id = self.next_id;
            self.next_id += 1;
            self.tabs.push(TaskTab {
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
            self.active_tab = self.tabs.len() - 1;
            id
        };
        cx.notify();

        let root = project_root();
        let root2 = root.clone();
        let command_owned = command.to_string();
        let defmt_transport = self.options.defmt;
        let profile = self.options.profile;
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
}

// ── Render ───────────────────────────────────────────────────────────────────

impl Render for BuildPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let profile = self.options.profile;
        let flash = self.options.flash;
        let clean_opt = self.options.clean;
        let defmt = self.options.defmt;
        let build_label = self.options.label();

        // Device status (computed once, used in sidebar + status bar)
        let device_status = self.device_status.clone();
        let (dev_dot, dev_label, dev_port) = match &device_status {
            DeviceStatus::NotFound => (rgb(0x484f58), "No device", None),
            DeviceStatus::Bootsel => (rgb(0xfbbf24), "BOOTSEL", None),
            DeviceStatus::Connected(p) => (rgb(0x34d399), "Connected", Some(p.clone())),
        };

        let active_tab = if self.tabs.is_empty() {
            0
        } else {
            self.active_tab.min(self.tabs.len() - 1)
        };

        // ── Sidebar ───────────────────────────────────────────────────────────
        let sidebar = div()
            .w(px(192.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(rgb(0x161b22))
            .border_r_1()
            .border_color(rgb(0x21262d))
            // ── Device section (top) ─────────────────────────────────────────
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_3()
                    .pt_3()
                    .pb_3()
                    .border_b_1()
                    .border_color(rgb(0x21262d))
                    .child(div().text_xs().text_color(rgb(0x6b7280)).child("DEVICE"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().size(px(8.)).rounded_full().bg(dev_dot))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div().text_sm().text_color(rgb(0xc9d1d9)).child(dev_label),
                                    )
                                    .when(dev_port.is_some(), |el| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(0x6b7280))
                                                .child(dev_port.clone().unwrap_or_default()),
                                        )
                                    }),
                            ),
                    )
                    // Monitor + Settings buttons — only when connected
                    .when(matches!(device_status, DeviceStatus::Connected(_)), |el| {
                        let settings_open = self.settings.is_some();
                        let monitor_running = self.monitor_is_running();
                        el.child(
                            div()
                                .id("monitor-btn")
                                .w_full()
                                .px_3()
                                .py_1p5()
                                .rounded_md()
                                .text_sm()
                                .text_color(rgb(0xffffff))
                                .bg(rgb(0x1f6feb))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(0x388bfd)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_serial_monitor(cx);
                                }))
                                .child("Monitor"),
                        )
                        .child(
                            div()
                                .id("settings-btn")
                                .w_full()
                                .px_3()
                                .py_1p5()
                                .rounded_md()
                                .text_sm()
                                .text_color(rgb(0xffffff))
                                .when(settings_open, |el| el.bg(rgb(0x6b46c1)))
                                .when(!settings_open && !monitor_running, |el| {
                                    el.bg(rgb(0x4c1d95))
                                        .hover(|s| s.bg(rgb(0x6b46c1)))
                                        .cursor_pointer()
                                })
                                .when(monitor_running, |el| {
                                    el.bg(rgb(0x2d1b4e)).text_color(rgb(0x6b4fa0))
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.monitor_is_running() {
                                        return;
                                    }
                                    if this.settings.is_some() {
                                        this.settings = None;
                                    } else {
                                        this.open_settings_panel(cx);
                                    }
                                    cx.notify();
                                }))
                                .child(if monitor_running {
                                    "Settings (close monitor)"
                                } else if settings_open {
                                    "Close Settings"
                                } else {
                                    "Settings"
                                }),
                        )
                    })
                    // Flash Now button — only in BOOTSEL mode
                    .when(matches!(device_status, DeviceStatus::Bootsel), |el| {
                        el.child(
                            div()
                                .id("flash-now-btn")
                                .w_full()
                                .px_3()
                                .py_1p5()
                                .rounded_md()
                                .text_sm()
                                .text_color(rgb(0x000000))
                                .bg(rgb(0xfbbf24))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(0xfcd34d)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.spawn_task("deploy", "Deploy", cx);
                                }))
                                .child("Flash Now"),
                        )
                    }),
            )
            // ── Firmware section ─────────────────────────────────────────────
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_3()
                    .pt_3()
                    .pb_3()
                    .border_b_1()
                    .border_color(rgb(0x21262d))
                    .child(div().text_xs().text_color(rgb(0x6b7280)).child("FIRMWARE"))
                    // Board (static — only one target)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().text_color(rgb(0x8b949e)).child("Board"))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0xc9d1d9))
                                    .child("Feather RP2350"),
                            ),
                    )
                    // defmt transport toggle
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().text_color(rgb(0x8b949e)).child("defmt"))
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(defmt_btn(
                                        cx,
                                        "defmt-none",
                                        "None",
                                        defmt,
                                        DefmtTransport::None,
                                    ))
                                    .child(defmt_btn(
                                        cx,
                                        "defmt-usb",
                                        "USB",
                                        defmt,
                                        DefmtTransport::Usb,
                                    ))
                                    .child(defmt_btn(
                                        cx,
                                        "defmt-rtt",
                                        "RTT",
                                        defmt,
                                        DefmtTransport::Rtt,
                                    )),
                            ),
                    )
                    // Profile toggle
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().text_color(rgb(0x8b949e)).child("Profile"))
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .id("profile-debug")
                                            .px_2()
                                            .py_1()
                                            .rounded_md()
                                            .text_sm()
                                            .cursor_pointer()
                                            .when(profile == BuildProfile::Debug, |el| {
                                                el.bg(rgb(0x1f6feb)).text_color(rgb(0xffffff))
                                            })
                                            .when(profile != BuildProfile::Debug, |el| {
                                                el.bg(rgb(0x21262d))
                                                    .text_color(rgb(0x8b949e))
                                                    .hover(|s| {
                                                        s.bg(rgb(0x30363d))
                                                            .text_color(rgb(0xc9d1d9))
                                                    })
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.options.profile = BuildProfile::Debug;
                                                cx.notify();
                                            }))
                                            .child("Debug"),
                                    )
                                    .child(
                                        div()
                                            .id("profile-release")
                                            .px_2()
                                            .py_1()
                                            .rounded_md()
                                            .text_sm()
                                            .cursor_pointer()
                                            .when(profile == BuildProfile::Release, |el| {
                                                el.bg(rgb(0x1f6feb)).text_color(rgb(0xffffff))
                                            })
                                            .when(profile != BuildProfile::Release, |el| {
                                                el.bg(rgb(0x21262d))
                                                    .text_color(rgb(0x8b949e))
                                                    .hover(|s| {
                                                        s.bg(rgb(0x30363d))
                                                            .text_color(rgb(0xc9d1d9))
                                                    })
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.options.profile = BuildProfile::Release;
                                                cx.notify();
                                            }))
                                            .child("Release"),
                                    ),
                            ),
                    )
                    // Flash + Clean checkboxes
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().text_color(rgb(0x8b949e)).child("Options"))
                            .child(
                                div()
                                    .id("flash-cb")
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.options.flash = !this.options.flash;
                                        cx.notify();
                                    }))
                                    .child(checkbox_box(flash))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(0xc9d1d9))
                                            .child("Flash after build"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("clean-cb")
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.options.clean = !this.options.clean;
                                        cx.notify();
                                    }))
                                    .child(checkbox_box(clean_opt))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(0xc9d1d9))
                                            .child("Clean first"),
                                    ),
                            ),
                    )
                    // Build button
                    .child(
                        div()
                            .id("build-btn")
                            .w_full()
                            .px_3()
                            .py_1p5()
                            .rounded_md()
                            .text_sm()
                            .text_color(rgb(0xffffff))
                            .bg(rgb(0x238636))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x2ea043)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let cmd = this.options.xtask_command();
                                let lbl = this.options.label();
                                this.spawn_task(cmd, &lbl, cx);
                            }))
                            .child(format!("▶  {}", build_label)),
                    ),
            )
            // ── Quick tasks section (scrollable) ─────────────────────────────
            .child(
                div()
                    .flex_1()
                    .relative()
                    .child(
                        div()
                            .id("sidebar-tasks")
                            .absolute()
                            .inset_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.tasks_scroll)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .px_3()
                            .pt_3()
                            .pb_3()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(0x6b7280))
                                    .mb_1()
                                    .child("TASKS"),
                            )
                            .children(QUICK_TASKS.iter().enumerate().map(|(i, &(cmd, label))| {
                                div()
                                    .id(ElementId::Integer((1000 + i) as u64))
                                    .px_2()
                                    .py_1p5()
                                    .rounded_md()
                                    .text_sm()
                                    .text_color(rgb(0xc9d1d9))
                                    .bg(rgb(0x21262d))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(0x30363d)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.spawn_task(cmd, label, cx);
                                    }))
                                    .child(label)
                            })),
                    )
                    .child(Scrollbar::vertical(&self.tasks_scroll).show(ScrollbarShow::Always)),
            );

        // ── Tab bar ───────────────────────────────────────────────────────────
        let mut tab_children: Vec<AnyElement> = Vec::new();
        for (i, tab) in self.tabs.iter().enumerate() {
            let is_active = i == active_tab;
            let error_count = tab.error_count;
            let (indicator, ind_color) = match tab.status {
                TaskStatus::Running => ("⟳", rgb(0xfbbf24)),
                TaskStatus::Success => ("✓", rgb(0x34d399)),
                TaskStatus::Failed => ("✗", rgb(0xf87171)),
            };
            let label = tab.label.clone();
            let display_label = truncate_label(&label, 16);
            let tab_id = tab.id;
            let close_id = ElementId::Integer(10000 + tab_id as u64);
            let clear_id = ElementId::Integer(20000 + tab_id as u64);
            let is_running = matches!(tab.status, TaskStatus::Running);
            let time_str = if let Some(dur) = tab.duration {
                format_duration(dur)
            } else {
                format_duration(tab.started_at.elapsed())
            };
            tab_children.push(
                div()
                    .id(ElementId::Integer(tab_id as u64))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .h_full()
                    .min_w(px(80.))
                    .max_w(px(180.))
                    .overflow_hidden()
                    .text_sm()
                    .cursor_pointer()
                    .border_r_1()
                    .border_color(rgb(0x21262d))
                    .when(is_active, |el| {
                        el.bg(rgb(0x0d1117)).text_color(rgb(0xf0f6fc))
                    })
                    .when(!is_active, |el| {
                        el.text_color(rgb(0x8b949e))
                            .hover(|s| s.bg(rgb(0x1c2128)).text_color(rgb(0xc9d1d9)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active_tab = i;
                        cx.notify();
                    }))
                    // Status indicator (with error count badge on failure)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(div().text_xs().text_color(ind_color).child(indicator))
                            .when(
                                matches!(tab.status, TaskStatus::Failed) && error_count > 0,
                                |el| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(0xf87171))
                                            .child(error_count.to_string()),
                                    )
                                },
                            ),
                    )
                    .child(display_label)
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x484f58))
                            .flex_shrink_0()
                            .child(time_str),
                    )
                    // Clear button (hidden while running)
                    .when(!is_running, |el| {
                        el.child(
                            div()
                                .id(clear_id)
                                .px_1()
                                .rounded_sm()
                                .text_xs()
                                .text_color(rgb(0x6b7280))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if let Some(tab) = this.tabs.iter_mut().find(|t| t.id == tab_id)
                                    {
                                        tab.logs.clear();
                                        tab.scroll = ScrollHandle::new();
                                        tab.error_count = 0;
                                    }
                                    cx.notify();
                                }))
                                .child("↺"),
                        )
                    })
                    // Close button
                    .child(
                        div()
                            .id(close_id)
                            .px_1()
                            .rounded_sm()
                            .text_xs()
                            .text_color(rgb(0x6b7280))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xf87171)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.close_tab(tab_id);
                                cx.notify();
                            }))
                            .child("×"),
                    )
                    .into_any_element(),
            );
        }

        let tab_bar = div()
            .flex()
            .items_center()
            .h(px(36.))
            .overflow_hidden()
            .bg(rgb(0x161b22))
            .border_b_1()
            .border_color(rgb(0x21262d))
            .children(tab_children);

        // ── Status counts ─────────────────────────────────────────────────────
        let (n_running, n_failed, n_ok) =
            self.tabs
                .iter()
                .fold((0usize, 0usize, 0usize), |acc, t| match t.status {
                    TaskStatus::Running => (acc.0 + 1, acc.1, acc.2),
                    TaskStatus::Failed => (acc.0, acc.1 + 1, acc.2),
                    TaskStatus::Success => (acc.0, acc.1, acc.2 + 1),
                });

        // ── Log area ──────────────────────────────────────────────────────────
        let show_errors_only = self.show_errors_only;
        let active_compile_count = if self.tabs.is_empty() {
            0
        } else {
            self.tabs[active_tab].compile_count
        };
        let active_is_running =
            !self.tabs.is_empty() && matches!(self.tabs[active_tab].status, TaskStatus::Running);
        let log_area: AnyElement = if self.settings.is_some() {
            self.render_settings_content(cx)
        } else if self.tabs.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(0x0d1117))
                .text_sm()
                .text_color(rgb(0x6b7280))
                .child("No tasks running — configure options and click ▶ Build.")
                .into_any_element()
        } else {
            let all_log_text = self.tabs[active_tab].logs.join("\n");
            let log_lines: Vec<AnyElement> = self.tabs[active_tab]
                .logs
                .iter()
                .filter(|line| !show_errors_only || is_error_filter_line(line))
                .map(|line| {
                    div()
                        .font_family("monospace")
                        .text_sm()
                        .text_color(log_color(line))
                        .child(line.clone())
                        .into_any_element()
                })
                .collect();
            let scroll = self.tabs[active_tab].scroll.clone();

            // toolbar above log
            let toolbar = div()
                .flex()
                .items_center()
                .gap_2()
                .px_2()
                .h(px(28.))
                .bg(rgb(0x161b22))
                .border_b_1()
                .border_color(rgb(0x21262d))
                // compile progress (left side, fills remaining space)
                .child(div().flex_1().text_xs().text_color(rgb(0x484f58)).when(
                    active_is_running && active_compile_count > 0,
                    |el| {
                        el.text_color(rgb(0x6b7280))
                            .child(format!("Compiling ({} crates)…", active_compile_count))
                    },
                ))
                .child(
                    div()
                        .id("toggle-errors")
                        .px_2()
                        .py_px()
                        .rounded_sm()
                        .text_xs()
                        .cursor_pointer()
                        .when(show_errors_only, |el| {
                            el.bg(rgb(0x3d1f1f)).text_color(rgb(0xf87171))
                        })
                        .when(!show_errors_only, |el| {
                            el.text_color(rgb(0x6b7280))
                                .hover(|s| s.bg(rgb(0x21262d)).text_color(rgb(0xc9d1d9)))
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_errors_only = !this.show_errors_only;
                            cx.notify();
                        }))
                        .child("Errors only"),
                )
                .child(
                    div()
                        .id("copy-log")
                        .px_2()
                        .py_px()
                        .rounded_sm()
                        .text_xs()
                        .text_color(rgb(0x6b7280))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x21262d)).text_color(rgb(0xc9d1d9)))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(all_log_text.clone()));
                        }))
                        .child("Copy"),
                );

            div()
                .flex_1()
                .flex()
                .flex_col()
                .bg(rgb(0x0d1117))
                .child(toolbar)
                .child(
                    div()
                        .flex_1()
                        .relative()
                        .child(
                            div()
                                .id("log-output")
                                .absolute()
                                .inset_0()
                                .p_3()
                                .overflow_y_scroll()
                                .track_scroll(&scroll)
                                .children(log_lines),
                        )
                        .child(Scrollbar::vertical(&scroll).show(ScrollbarShow::Always)),
                )
                .into_any_element()
        };

        // ── Status bar ────────────────────────────────────────────────────────
        let active_memory: Vec<MemoryInfo> = if self.tabs.is_empty() {
            vec![]
        } else {
            self.tabs[active_tab].memory.clone()
        };

        let status_bar = div()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .h(px(24.))
            .bg(rgb(0x010409))
            .border_t_1()
            .border_color(rgb(0x21262d))
            // USB device status (mirrors sidebar dot)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().size(px(6.)).rounded_full().bg(dev_dot))
                    .child(div().text_xs().text_color(rgb(0x6b7280)).child(dev_label)),
            )
            // Divider
            .child(div().w_px().h(px(12.)).bg(rgb(0x21262d)))
            // Task counts
            .when(n_running > 0, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().size(px(6.)).rounded_full().bg(rgb(0xfbbf24)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x8b949e))
                                .child(format!("{} running", n_running)),
                        ),
                )
            })
            .when(n_failed > 0, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().size(px(6.)).rounded_full().bg(rgb(0xf87171)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x8b949e))
                                .child(format!("{} failed", n_failed)),
                        ),
                )
            })
            .when(n_ok > 0, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().size(px(6.)).rounded_full().bg(rgb(0x34d399)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x8b949e))
                                .child(format!("{} done", n_ok)),
                        ),
                )
            })
            .when(self.tabs.is_empty(), |el| {
                el.child(div().text_xs().text_color(rgb(0x484f58)).child("Ready"))
            })
            // Spacer
            .child(div().flex_1())
            // Memory bars (right side)
            .children(active_memory.iter().map(|r| {
                let pct = (r.used as f64 / r.total as f64).clamp(0.0, 1.0);
                let pct_str = format!("{:.1}%", pct * 100.0);
                let bar_color = if pct > 0.85 {
                    rgb(0xf87171)
                } else if pct > 0.60 {
                    rgb(0xfbbf24)
                } else {
                    rgb(0x1f6feb)
                };
                let display_name: &'static str = match r.name.as_str() {
                    "PERSISTENT_FLASH" => "STORAGE",
                    "BOOT_CONFIG" => "BOOT",
                    "FLASH" => "FLASH",
                    "RAM" => "RAM",
                    _ => "MEM",
                };
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x484f58))
                            .child(display_name),
                    )
                    .child(
                        div()
                            .w(px(48.))
                            .h(px(4.))
                            .rounded_full()
                            .bg(rgb(0x21262d))
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .bg(bar_color)
                                    .w(px((48.0 * pct) as f32)),
                            ),
                    )
                    .child(div().text_xs().text_color(rgb(0x6b7280)).child(pct_str))
            }));

        // ── Root ──────────────────────────────────────────────────────────────
        div()
            .flex()
            .flex_col()
            .flex_1()
            .child(
                div().flex().flex_1().child(sidebar).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(tab_bar)
                        .child(log_area),
                ),
            )
            .child(status_bar)
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn checkbox_box(checked: bool) -> impl IntoElement {
    div()
        .size(px(14.))
        .rounded_sm()
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .when(checked, |el| {
            el.border_color(rgb(0x1f6feb))
                .bg(rgb(0x1f6feb))
                .text_color(rgb(0xffffff))
                .text_xs()
                .child("✓")
        })
        .when(!checked, |el| {
            el.border_color(rgb(0x30363d)).bg(rgb(0x0d1117))
        })
}

fn is_at_bottom(scroll: &ScrollHandle) -> bool {
    let max = scroll.max_offset();
    if max.height <= px(0.) {
        return true;
    }
    max.height + scroll.offset().y < px(50.)
}

fn clean_log_line(s: &str) -> String {
    let last = s.split('\r').next_back().unwrap_or(s);
    strip_ansi(last)
}

fn strip_ansi(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b {
            i += 1;
            if i < bytes.len() && bytes[i] == b'[' {
                i += 1;
                while i < bytes.len() && !(0x40..=0x7e).contains(&bytes[i]) {
                    i += 1;
                }
                i += 1;
            } else if i < bytes.len() {
                i += 1;
            }
        } else {
            result.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&result).into_owned()
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let end = s
            .char_indices()
            .nth(max_chars.saturating_sub(1))
            .map(|(i, _)| i)
            .unwrap_or(s.len());
        format!("{}…", &s[..end])
    }
}

fn is_error_filter_line(line: &str) -> bool {
    line.starts_with("error")
        || line.starts_with("warning")
        || line.contains("error[E")
        || line.contains("  --> ")
        || line.starts_with("   = ")
        || line.starts_with("▶")
        || line.starts_with("✓")
        || line.starts_with("✗")
}

fn log_color(line: &str) -> Rgba {
    if line.starts_with("error") || line.contains("error[E") {
        rgb(0xf87171)
    } else if line.starts_with("warning") {
        rgb(0xfbbf24)
    } else if line.starts_with("✓") || line.contains("Finished") || line.contains("completed") {
        rgb(0x34d399)
    } else if line.starts_with("▶") || line.starts_with("Compiling") {
        rgb(0x60a5fa)
    } else {
        rgb(0x9ca3af)
    }
}

fn format_duration(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        format!("{}s", s)
    } else {
        format!("{}m{}s", s / 60, s % 60)
    }
}

fn is_firmware_build(cmd: &str) -> bool {
    matches!(
        cmd,
        "build-debug"
            | "build-release"
            | "build-debug-deploy"
            | "build-release-deploy"
            | "clean-build-debug"
            | "clean-build-release"
            | "clean-build-debug-deploy"
            | "clean-build-release-deploy"
    )
}

fn project_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn defmt_btn(
    cx: &mut Context<BuildPanel>,
    id: &'static str,
    label: &'static str,
    current: DefmtTransport,
    target: DefmtTransport,
) -> impl IntoElement {
    let active = current == target;
    div()
        .id(id)
        .px_2()
        .py_1()
        .rounded_md()
        .text_sm()
        .cursor_pointer()
        .when(active, |el| el.bg(rgb(0x1f6feb)).text_color(rgb(0xffffff)))
        .when(!active, |el| {
            el.bg(rgb(0x21262d))
                .text_color(rgb(0x8b949e))
                .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.options.defmt = target;
            cx.notify();
        }))
        .child(label)
}

// Parse the defmt table from ELF bytes.
//
// Works around two common issues in projects that mix embassy (defmt 0.3.x) with
// workspace code (defmt 1.0.x):
//   1. Multiple `_defmt_version_` symbols → deduplicate in .strtab before parsing.
//   2. No version symbol despite a .defmt section → clear diagnostic, not a raw error.
fn parse_defmt_table(
    bytes: &[u8],
    tx: &std::sync::mpsc::Sender<Msg>,
) -> Option<defmt_decoder::Table> {
    use object::{Object, ObjectSymbol};

    // Pre-flight: count version symbols and check for .defmt section.
    let (has_defmt_section, version_count) = match object::File::parse(bytes) {
        Err(e) => {
            let _ = tx.send(Msg::Line(format!("⚠ Cannot parse ELF: {}", e)));
            return None;
        }
        Ok(elf) => {
            let has_defmt = elf.section_by_name(".defmt").is_some();
            let n = elf
                .symbols()
                .filter(|s| {
                    s.name()
                        .map(|n| {
                            n.starts_with("_defmt_version_ = ")
                                || n.starts_with("\"_defmt_version_ = ")
                        })
                        .unwrap_or(false)
                })
                .count();
            (has_defmt, n)
        }
    };

    if !has_defmt_section && version_count == 0 {
        let _ = tx.send(Msg::Line(
            "⚠ No defmt in ELF — build firmware with +defmt-usb selected".to_string(),
        ));
        return None;
    }

    if has_defmt_section && version_count == 0 {
        // .defmt section present but no _defmt_version_ symbol.
        // Two common causes:
        //   1. strip = true in Cargo.toml removes the entire symbol table — use strip = "debuginfo"
        //   2. The firmware was not built with +defmt-usb selected
        let _ = tx.send(Msg::Line(
            "⚠ .defmt section found but no version symbol in ELF.".to_string(),
        ));
        let _ = tx.send(Msg::Line(
            "  If release build: change strip = true → strip = \"debuginfo\" in Cargo.toml."
                .to_string(),
        ));
        let _ = tx.send(Msg::Line(
            "  Otherwise: select +defmt-usb and rebuild.".to_string(),
        ));
        return None;
    }

    // When there are multiple version symbols (e.g. embassy uses defmt 0.3.x and the
    // workspace uses defmt 1.0.x, both emitting `_defmt_version_ = 4`), deduplicate
    // within .strtab only so we don't corrupt debug sections.
    let owned;
    let src: &[u8] = if version_count > 1 {
        owned = dedup_defmt_version_strtab(bytes).unwrap_or_else(|| bytes.to_vec());
        &owned
    } else {
        bytes
    };

    match defmt_decoder::Table::parse_ignore_version(src) {
        Ok(Some(t)) => {
            let note = if version_count > 1 {
                " (multiple defmt versions merged)"
            } else {
                ""
            };
            let _ = tx.send(Msg::Line(format!("▶ defmt decoding active{}", note)));
            Some(t)
        }
        Ok(None) => {
            let _ = tx.send(Msg::Line(
                "⚠ No defmt in ELF — build firmware with +defmt-usb selected".to_string(),
            ));
            None
        }
        Err(e) => {
            let _ = tx.send(Msg::Line(format!("⚠ defmt decode error: {}", e)));
            None
        }
    }
}

// Deduplicate `_defmt_version_ = ` symbol name strings inside the ELF's .strtab section.
// Renames all but the first occurrence by changing the leading `_` to `X`, making
// defmt-decoder's symbol scanner ignore the duplicates.
//
// Scoped to .strtab only — avoids corrupting .debug_str or .debug_info which may
// contain the same string for unrelated reasons.
fn dedup_defmt_version_strtab(elf_bytes: &[u8]) -> Option<Vec<u8>> {
    use object::{Object, ObjectSection};

    let elf = object::File::parse(elf_bytes).ok()?;
    let strtab = elf.section_by_name(".strtab")?;
    let (start, len) = strtab.file_range()?;
    let start = start as usize;
    let end = start + len as usize;

    let mut out = elf_bytes.to_vec();

    for marker in [&b"_defmt_version_ = "[..], &b"\"_defmt_version_ = "[..]] {
        let mut found = false;
        let mut i = start;
        while i + marker.len() <= end {
            if out[i..i + marker.len()] == *marker {
                if found {
                    out[i] = b'X'; // e.g. `_defmt…` → `Xdefmt…`
                } else {
                    found = true;
                }
            }
            i += 1;
        }
    }

    Some(out)
}

// ── Settings protocol helpers ─────────────────────────────────────────────────

struct OwnedFrame {
    msg_type: u8,
    payload: Vec<u8>,
}

fn read_next_proto_frame(
    port: &mut Box<dyn serialport::SerialPort>,
    cobs: &mut supren_protocol::frame::CobsDecoder,
    buf: &mut [u8],
    pending: &mut VecDeque<OwnedFrame>,
    timeout: Duration,
    cancel: &mpsc::Receiver<SettingsCmd>,
) -> Option<OwnedFrame> {
    use supren_protocol::frame::decode_frame;
    use supren_protocol::messages::MessageType;
    let deadline = Instant::now() + timeout;
    loop {
        // Return any frames buffered from previous reads before touching the port.
        if let Some(f) = pending.pop_front() {
            return Some(f);
        }
        if Instant::now() >= deadline {
            return None;
        }
        // Exit immediately if the settings panel was closed (cmd_tx dropped).
        if matches!(cancel.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
            return None;
        }
        match port.read(buf) {
            Ok(n) => {
                // Process ALL bytes from this read so no frame is ever discarded.
                for &byte in &buf[..n] {
                    if cobs.feed(byte).is_some() {
                        if let Ok(f) = decode_frame(cobs.buffer_mut()) {
                            let msg_type = f.msg_type;
                            let payload = f.payload.to_vec();
                            cobs.clear();
                            if msg_type != MessageType::LogMessage as u8 {
                                pending.push_back(OwnedFrame { msg_type, payload });
                            }
                        } else {
                            cobs.clear();
                        }
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => continue,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
}

fn decode_entity_info(payload: &[u8]) -> Option<SchemaEntry> {
    if payload.len() < 23 {
        return None;
    }
    let id = u16::from_le_bytes([payload[0], payload[1]]);
    let flags = payload[2];
    let entity_group = payload[3];
    // payload[4..6] = field_offset (unused in UI)
    let mut constraints = [0u8; 16];
    constraints.copy_from_slice(&payload[6..22]);
    let name_len = payload[22] as usize;
    if payload.len() < 23 + name_len {
        return None;
    }
    let name = String::from_utf8_lossy(&payload[23..23 + name_len]).into_owned();
    let mut offset = 23 + name_len;
    let mut variants = Vec::new();
    if offset < payload.len() {
        let count = payload[offset] as usize;
        offset += 1;
        for _ in 0..count {
            if offset + 2 > payload.len() {
                break;
            }
            let v = payload[offset];
            let vname_len = payload[offset + 1] as usize;
            offset += 2;
            if offset + vname_len > payload.len() {
                break;
            }
            let vname = String::from_utf8_lossy(&payload[offset..offset + vname_len]).into_owned();
            variants.push((v, vname));
            offset += vname_len;
        }
    }
    Some(SchemaEntry {
        id,
        name,
        entity_group,
        flags,
        constraints,
        variants,
    })
}

fn decode_value_chunk(payload: &[u8]) -> Vec<(u16, Vec<u8>)> {
    if payload.is_empty() {
        return vec![];
    }
    let count = payload[0] as usize;
    let mut result = Vec::new();
    let mut offset = 1;
    for _ in 0..count {
        if offset + 11 > payload.len() {
            break;
        }
        let id = u16::from_le_bytes([payload[offset], payload[offset + 1]]);
        let len = (payload[offset + 2] as usize).min(8);
        let val = payload[offset + 3..offset + 3 + len].to_vec();
        result.push((id, val));
        offset += 11;
    }
    result
}

fn str_djb2(s: &str) -> u32 {
    let mut h: u32 = 5381;
    for b in s.bytes() {
        h = h.wrapping_mul(33).wrapping_add(b as u32);
    }
    h
}

struct StepBtnParams {
    id: u16,
    dir: i32,
    dtype: u8,
    constraints: [u8; 16],
    flags: u8,
    viewing_active: bool,
    viewed_idx: u8,
}

fn step_btn(
    label: &'static str,
    element_id: u64,
    p: StepBtnParams,
    cx: &mut gpui::Context<BuildPanel>,
) -> impl IntoElement {
    let StepBtnParams {
        id,
        dir,
        dtype,
        constraints,
        flags,
        viewing_active,
        viewed_idx,
    } = p;
    div()
        .id(ElementId::Integer(element_id))
        .w(px(18.))
        .h(px(18.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .text_xs()
        .flex_shrink_0()
        .bg(rgb(0x21262d))
        .text_color(rgb(0x8b949e))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(s) = &mut this.settings {
                let cur = if viewing_active {
                    s.pending.get(&id).or_else(|| s.values.get(&id)).cloned()
                } else {
                    s.pending_instance
                        .get(&(viewed_idx, id))
                        .cloned()
                        .or_else(|| {
                            s.all_instances
                                .get(&(1u8, viewed_idx))
                                .and_then(|m| m.get(&id))
                                .cloned()
                        })
                };
                if let Some(cur) = cur
                    && let Some(new_val) = step_numeric_value(dtype, &cur, dir, constraints, flags)
                {
                    if viewing_active {
                        s.pending.insert(id, new_val);
                    } else {
                        s.pending_instance.insert((viewed_idx, id), new_val);
                    }
                }
            }
            cx.notify();
        }))
        .child(label)
}

fn step_numeric_value(
    dtype: u8,
    bytes: &[u8],
    dir: i32,
    constraints: [u8; 16],
    flags: u8,
) -> Option<Vec<u8>> {
    let has_min = (flags & 0x04) != 0;
    let has_max = (flags & 0x08) != 0;
    let c = &constraints;
    match dtype {
        0 => {
            let v = *bytes.first()? as i64;
            let min = if has_min { c[0] as i64 } else { 0 };
            let max = if has_max { c[1] as i64 } else { u8::MAX as i64 };
            Some(vec![(v + dir as i64).clamp(min, max) as u8])
        }
        1 => {
            let v = bytes
                .get(..2)
                .and_then(|b| b.try_into().ok())
                .map(u16::from_le_bytes)? as i64;
            let min = if has_min {
                u16::from_le_bytes([c[0], c[1]]) as i64
            } else {
                0
            };
            let max = if has_max {
                u16::from_le_bytes([c[2], c[3]]) as i64
            } else {
                u16::MAX as i64
            };
            Some(
                ((v + dir as i64).clamp(min, max) as u16)
                    .to_le_bytes()
                    .to_vec(),
            )
        }
        2 => {
            let v = bytes
                .get(..4)
                .and_then(|b| b.try_into().ok())
                .map(u32::from_le_bytes)? as i64;
            let min = if has_min {
                u32::from_le_bytes(c[..4].try_into().ok()?) as i64
            } else {
                0
            };
            let max = if has_max {
                u32::from_le_bytes(c[4..8].try_into().ok()?) as i64
            } else {
                u32::MAX as i64
            };
            Some(
                ((v + dir as i64).clamp(min, max) as u32)
                    .to_le_bytes()
                    .to_vec(),
            )
        }
        3 => {
            let v = bytes
                .get(..8)
                .and_then(|b| b.try_into().ok())
                .map(u64::from_le_bytes)?;
            let new_v = if dir > 0 {
                v.saturating_add(1)
            } else {
                v.saturating_sub(1)
            };
            Some(new_v.to_le_bytes().to_vec())
        }
        4 => {
            let v = bytes.first().copied().map(|b| b as i8)? as i64;
            let min = if has_min {
                c[0] as i8 as i64
            } else {
                i8::MIN as i64
            };
            let max = if has_max {
                c[1] as i8 as i64
            } else {
                i8::MAX as i64
            };
            Some(vec![(v + dir as i64).clamp(min, max) as i8 as u8])
        }
        5 => {
            let v = bytes
                .get(..2)
                .and_then(|b| b.try_into().ok())
                .map(i16::from_le_bytes)? as i64;
            let min = if has_min {
                i16::from_le_bytes([c[0], c[1]]) as i64
            } else {
                i16::MIN as i64
            };
            let max = if has_max {
                i16::from_le_bytes([c[2], c[3]]) as i64
            } else {
                i16::MAX as i64
            };
            Some(
                ((v + dir as i64).clamp(min, max) as i16)
                    .to_le_bytes()
                    .to_vec(),
            )
        }
        6 => {
            let v = bytes
                .get(..4)
                .and_then(|b| b.try_into().ok())
                .map(i32::from_le_bytes)? as i64;
            let min = if has_min {
                i32::from_le_bytes(c[..4].try_into().ok()?) as i64
            } else {
                i32::MIN as i64
            };
            let max = if has_max {
                i32::from_le_bytes(c[4..8].try_into().ok()?) as i64
            } else {
                i32::MAX as i64
            };
            Some(
                ((v + dir as i64).clamp(min, max) as i32)
                    .to_le_bytes()
                    .to_vec(),
            )
        }
        7 => {
            let v = bytes
                .get(..8)
                .and_then(|b| b.try_into().ok())
                .map(i64::from_le_bytes)?;
            let min = if has_min {
                i64::from_le_bytes(c[..8].try_into().ok()?)
            } else {
                i64::MIN
            };
            let max = if has_max {
                i64::from_le_bytes(c[8..16].try_into().ok()?)
            } else {
                i64::MAX
            };
            Some(
                v.saturating_add(dir as i64)
                    .clamp(min, max)
                    .to_le_bytes()
                    .to_vec(),
            )
        }
        8 => {
            let v = bytes
                .get(..4)
                .and_then(|b| b.try_into().ok())
                .map(f32::from_le_bytes)?;
            let new_v = v + dir as f32;
            let new_v = if has_min {
                new_v.max(f32::from_le_bytes(c[..4].try_into().ok()?))
            } else {
                new_v
            };
            let new_v = if has_max {
                new_v.min(f32::from_le_bytes(c[4..8].try_into().ok()?))
            } else {
                new_v
            };
            Some(new_v.to_le_bytes().to_vec())
        }
        9 => {
            let v = bytes
                .get(..8)
                .and_then(|b| b.try_into().ok())
                .map(f64::from_le_bytes)?;
            let new_v = v + dir as f64;
            let new_v = if has_min {
                new_v.max(f64::from_le_bytes(c[..8].try_into().ok()?))
            } else {
                new_v
            };
            let new_v = if has_max {
                new_v.min(f64::from_le_bytes(c[8..16].try_into().ok()?))
            } else {
                new_v
            };
            Some(new_v.to_le_bytes().to_vec())
        }
        _ => None,
    }
}

fn apply_button(
    id: u16,
    has_pending: bool,
    viewing_active: bool,
    viewed_idx: u8,
    cx: &mut gpui::Context<BuildPanel>,
) -> AnyElement {
    if has_pending {
        div()
            .id(ElementId::Integer((4u64 << 20) | id as u64))
            .px_2()
            .py_px()
            .rounded_sm()
            .text_xs()
            .flex_shrink_0()
            .bg(rgb(0x238636))
            .text_color(rgb(0xffffff))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(0x2ea043)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(s) = &mut this.settings {
                    if viewing_active {
                        if let Some(bytes) = s.pending.get(&id).cloned() {
                            let _ = s.cmd_tx.try_send(SettingsCmd::Set(id, bytes));
                        }
                    } else {
                        if let Some(bytes) = s.pending_instance.get(&(viewed_idx, id)).cloned() {
                            let _ = s
                                .cmd_tx
                                .try_send(SettingsCmd::SetInstance(viewed_idx, id, bytes));
                        }
                    }
                }
                cx.notify();
            }))
            .child("Apply")
            .into_any_element()
    } else {
        div().w(px(44.)).flex_shrink_0().into_any_element()
    }
}

#[allow(clippy::too_many_arguments)]
fn commit_inline_edit(
    this: &mut BuildPanel,
    id: u16,
    dtype: u8,
    constraints: [u8; 16],
    flags: u8,
    is_utf8: bool,
    viewing_active: bool,
    viewed_idx: u8,
    cx: &mut Context<BuildPanel>,
) {
    let text = this.settings.as_ref().and_then(|s| {
        s.editing.as_ref().and_then(|(eid, editor)| {
            if *eid == id {
                Some(editor.read(cx).state.read(cx).value().to_string())
            } else {
                None
            }
        })
    });
    if let Some(text) = text {
        let bytes = parse_setting_value(dtype, &text, constraints, flags, is_utf8);
        if let Some(s) = &mut this.settings {
            if let Some(bytes) = bytes {
                if viewing_active {
                    s.pending.insert(id, bytes.clone());
                    let _ = s.cmd_tx.try_send(SettingsCmd::Set(id, bytes));
                } else {
                    s.pending_instance.insert((viewed_idx, id), bytes.clone());
                    let _ = s
                        .cmd_tx
                        .try_send(SettingsCmd::SetInstance(viewed_idx, id, bytes));
                }
            }
            s.editing = None;
        }
    }
    cx.notify();
}

fn setting_type_label(dtype: u8, is_utf8: bool) -> &'static str {
    match dtype {
        0 => "u8",
        1 => "u16",
        2 => "u32",
        3 => "u64",
        4 => "i8",
        5 => "i16",
        6 => "i32",
        7 => "i64",
        8 => "f32",
        9 => "f64",
        10 => "bool",
        11 => "enum",
        12 => {
            if is_utf8 {
                "string"
            } else {
                "bytes"
            }
        }
        _ => "?",
    }
}

fn constraint_hint(dtype: u8, constraints: [u8; 16], flags: u8) -> Option<String> {
    let has_min = (flags & 0x04) != 0;
    let has_max = (flags & 0x08) != 0;
    if !has_min && !has_max {
        return None;
    }
    let c = &constraints;
    let (min_str, max_str) = match dtype {
        0 => (
            has_min.then(|| c[0].to_string()),
            has_max.then(|| c[1].to_string()),
        ),
        1 => (
            has_min.then(|| u16::from_le_bytes([c[0], c[1]]).to_string()),
            has_max.then(|| u16::from_le_bytes([c[2], c[3]]).to_string()),
        ),
        2 => (
            has_min.then(|| u32::from_le_bytes(c[..4].try_into().unwrap_or_default()).to_string()),
            has_max.then(|| u32::from_le_bytes(c[4..8].try_into().unwrap_or_default()).to_string()),
        ),
        4 => (
            has_min.then(|| (c[0] as i8).to_string()),
            has_max.then(|| (c[1] as i8).to_string()),
        ),
        5 => (
            has_min.then(|| i16::from_le_bytes([c[0], c[1]]).to_string()),
            has_max.then(|| i16::from_le_bytes([c[2], c[3]]).to_string()),
        ),
        6 => (
            has_min.then(|| i32::from_le_bytes(c[..4].try_into().unwrap_or_default()).to_string()),
            has_max.then(|| i32::from_le_bytes(c[4..8].try_into().unwrap_or_default()).to_string()),
        ),
        8 => (
            has_min.then(|| {
                format!(
                    "{:.2}",
                    f32::from_le_bytes(c[..4].try_into().unwrap_or_default())
                )
            }),
            has_max.then(|| {
                format!(
                    "{:.2}",
                    f32::from_le_bytes(c[4..8].try_into().unwrap_or_default())
                )
            }),
        ),
        _ => return None,
    };
    Some(match (min_str, max_str) {
        (Some(mn), Some(mx)) => format!("{mn}–{mx}"),
        (Some(mn), None) => format!("≥{mn}"),
        (None, Some(mx)) => format!("≤{mx}"),
        (None, None) => return None,
    })
}

fn parse_setting_value(
    dtype: u8,
    text: &str,
    constraints: [u8; 16],
    flags: u8,
    is_utf8: bool,
) -> Option<Vec<u8>> {
    let has_min = (flags & 0x04) != 0;
    let has_max = (flags & 0x08) != 0;
    let c = &constraints;
    let text = text.trim();

    match dtype {
        0 => {
            let v: u8 = text.parse().ok()?;
            let min = if has_min { c[0] } else { u8::MIN };
            let max = if has_max { c[1] } else { u8::MAX };
            (v >= min && v <= max).then_some(vec![v])
        }
        1 => {
            let v: u16 = text.parse().ok()?;
            let min = if has_min {
                u16::from_le_bytes([c[0], c[1]])
            } else {
                u16::MIN
            };
            let max = if has_max {
                u16::from_le_bytes([c[2], c[3]])
            } else {
                u16::MAX
            };
            (v >= min && v <= max).then_some(v.to_le_bytes().to_vec())
        }
        2 => {
            let v: u32 = text.parse().ok()?;
            let min = if has_min {
                u32::from_le_bytes(c[..4].try_into().ok()?)
            } else {
                u32::MIN
            };
            let max = if has_max {
                u32::from_le_bytes(c[4..8].try_into().ok()?)
            } else {
                u32::MAX
            };
            (v >= min && v <= max).then_some(v.to_le_bytes().to_vec())
        }
        3 => {
            let v: u64 = text.parse().ok()?;
            Some(v.to_le_bytes().to_vec())
        }
        4 => {
            let v: i8 = text.parse().ok()?;
            Some(vec![v as u8])
        }
        5 => {
            let v: i16 = text.parse().ok()?;
            Some(v.to_le_bytes().to_vec())
        }
        6 => {
            let v: i32 = text.parse().ok()?;
            Some(v.to_le_bytes().to_vec())
        }
        7 => {
            let v: i64 = text.parse().ok()?;
            Some(v.to_le_bytes().to_vec())
        }
        8 => {
            let v: f32 = text.parse().ok()?;
            let min = if has_min {
                f32::from_le_bytes(c[..4].try_into().ok()?)
            } else {
                f32::NEG_INFINITY
            };
            let max = if has_max {
                f32::from_le_bytes(c[4..8].try_into().ok()?)
            } else {
                f32::INFINITY
            };
            (v >= min && v <= max).then_some(v.to_le_bytes().to_vec())
        }
        9 => {
            let v: f64 = text.parse().ok()?;
            Some(v.to_le_bytes().to_vec())
        }
        12 => {
            if is_utf8 {
                let mut bytes = text.as_bytes().to_vec();
                bytes.push(0);
                Some(bytes)
            } else {
                text.split_whitespace()
                    .map(|s| u8::from_str_radix(s, 16).ok())
                    .collect()
            }
        }
        _ => None,
    }
}

fn format_setting_value(entry: &SchemaEntry, bytes: &[u8]) -> String {
    match entry.data_type() {
        0 => bytes.first().map(|v| v.to_string()).unwrap_or_default(),
        1 => bytes
            .get(..2)
            .and_then(|b| b.try_into().ok())
            .map(u16::from_le_bytes)
            .map(|v| v.to_string())
            .unwrap_or_default(),
        2 => bytes
            .get(..4)
            .and_then(|b| b.try_into().ok())
            .map(u32::from_le_bytes)
            .map(|v| v.to_string())
            .unwrap_or_default(),
        3 => bytes
            .get(..8)
            .and_then(|b| b.try_into().ok())
            .map(u64::from_le_bytes)
            .map(|v| v.to_string())
            .unwrap_or_default(),
        4 => bytes
            .first()
            .map(|v| (*v as i8).to_string())
            .unwrap_or_default(),
        5 => bytes
            .get(..2)
            .and_then(|b| b.try_into().ok())
            .map(i16::from_le_bytes)
            .map(|v| v.to_string())
            .unwrap_or_default(),
        6 => bytes
            .get(..4)
            .and_then(|b| b.try_into().ok())
            .map(i32::from_le_bytes)
            .map(|v| v.to_string())
            .unwrap_or_default(),
        7 => bytes
            .get(..8)
            .and_then(|b| b.try_into().ok())
            .map(i64::from_le_bytes)
            .map(|v| v.to_string())
            .unwrap_or_default(),
        8 => bytes
            .get(..4)
            .and_then(|b| b.try_into().ok())
            .map(f32::from_le_bytes)
            .map(|v| format!("{:.2}", v))
            .unwrap_or_default(),
        9 => bytes
            .get(..8)
            .and_then(|b| b.try_into().ok())
            .map(f64::from_le_bytes)
            .map(|v| format!("{:.3}", v))
            .unwrap_or_default(),
        10 => bytes
            .first()
            .map(|&v| if v != 0 { "On" } else { "Off" })
            .unwrap_or("Off")
            .to_string(),
        11 => {
            let v = *bytes.first().unwrap_or(&0);
            entry
                .variants
                .iter()
                .find(|(val, _)| *val == v)
                .map(|(_, name)| name.clone())
                .unwrap_or_else(|| v.to_string())
        }
        12 => {
            if entry.is_utf8() {
                let s = String::from_utf8_lossy(bytes)
                    .trim_end_matches('\0')
                    .to_string();
                if s.is_empty() {
                    "(empty)".to_string()
                } else {
                    s
                }
            } else {
                bytes
                    .iter()
                    .map(|b| format!("{:02X}", b))
                    .collect::<Vec<_>>()
                    .join(" ")
            }
        }
        _ => format!("{:?}", bytes),
    }
}

/// Compute a new value by stepping dir (+1 or -1) from cur_bytes, respecting min/max constraints.
fn run_settings_protocol(
    port_name: String,
    tx: mpsc::Sender<SettingsMsg>,
    rx: mpsc::Receiver<SettingsCmd>,
) {
    use supren_protocol::frame::{CobsDecoder, Frame, MAX_FRAME_SIZE, encode_frame};
    use supren_protocol::messages::MessageType;

    let mut buf = [0u8; 1024];
    let mut pending: VecDeque<OwnedFrame> = VecDeque::new();
    let mut seq: u8 = 0;

    // Retry the full connection cycle (port open + DTR + Hello) up to 6 times.
    // Each retry closes and reopens the port, triggering the firmware's
    // wait_connection() and giving it a clean decoder state — equivalent to
    // the manual close+reopen that reliably works.
    let (mut port, mut cobs) = 'connected: {
        let mut last_err = "No response from device".to_string();

        for attempt in 0..6u8 {
            if attempt > 0 {
                // Between retries: check cancel, then wait for port to be free.
                if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(300));
            }

            // On the first attempt only, prime the connection: open the port,
            // let firmware run its first protocol_loop iteration (sending any
            // queued startup defmt logs and warming the USB write path), then
            // close. This ensures the real open below lands on a clean state.
            // Prime must be opened and fully closed before `p` opens — if both
            // were open simultaneously, Linux would OR their DTR signals and
            // firmware would never see the drop.
            if attempt == 0 {
                if let Ok(mut prime) = serialport::new(&port_name, 115200)
                    .timeout(Duration::from_millis(50))
                    .open()
                {
                    let _ = prime.write_data_terminal_ready(true);
                    std::thread::sleep(Duration::from_millis(500));
                    // prime drops → sole fd gone → DTR falls → firmware cycles wait_connection
                }
                std::thread::sleep(Duration::from_millis(200));
            }

            let mut p = match serialport::new(&port_name, 115200)
                .timeout(Duration::from_millis(50))
                .open()
            {
                Ok(p) => p,
                Err(e) => {
                    last_err = format!("Cannot open port: {}", e);
                    continue;
                }
            };

            let _ = p.write_data_terminal_ready(true);
            std::thread::sleep(Duration::from_millis(200));
            let _ = p.clear(serialport::ClearBuffer::Input);

            {
                let mut out = [0u8; MAX_FRAME_SIZE];
                let frame = Frame::new(MessageType::HelloReq as u8, seq, &[]);
                if let Ok(n) = encode_frame(frame, &mut out)
                    && p.write_all(&out[..n]).is_err()
                {
                    last_err = "Write error".to_string();
                    continue; // skip 700ms wait, retry now
                }
                seq = seq.wrapping_add(1);
            }

            let mut cobs = CobsDecoder::new();
            pending.clear();
            match read_next_proto_frame(
                &mut p,
                &mut cobs,
                &mut buf,
                &mut pending,
                Duration::from_millis(700),
                &rx,
            ) {
                Some(f) if f.msg_type == MessageType::HelloResp as u8 => {
                    break 'connected (p, cobs);
                }
                // None = timeout OR port error OR cancel.
                // Only exit if actually cancelled; otherwise retry.
                None => {
                    if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
                        return;
                    }
                }
                _ => {} // unexpected frame — retry
            }
        }

        let _ = tx.send(SettingsMsg::Error(last_err));
        let _ = tx.send(SettingsMsg::Done);
        return;
    };

    let _ = tx.send(SettingsMsg::Connected);

    let timeout = Duration::from_secs(5);

    macro_rules! send_frame {
        ($msg_type:expr, $payload:expr) => {{
            let mut out = [0u8; MAX_FRAME_SIZE];
            let frame = Frame::new($msg_type as u8, seq, $payload);
            if let Ok(n) = encode_frame(frame, &mut out) {
                let _ = port.write_all(&out[..n]);
            }
            seq = seq.wrapping_add(1);
        }};
    }

    // GetSchema
    send_frame!(MessageType::GetSchemaReq, &[]);
    let mut schema: Vec<SchemaEntry> = Vec::new();
    let mut group_names: HashMap<u8, String> = HashMap::new();
    loop {
        let Some(f) = read_next_proto_frame(&mut port, &mut cobs, &mut buf, &mut pending, timeout, &rx) else {
            let _ = tx.send(SettingsMsg::Done);
            return;
        };
        if f.msg_type == MessageType::GroupInfo as u8 {
            if f.payload.len() >= 2 {
                let group_id = f.payload[0];
                let name_len = f.payload[1] as usize;
                if f.payload.len() >= 2 + name_len
                    && let Ok(name) = std::str::from_utf8(&f.payload[2..2 + name_len])
                {
                    group_names.insert(group_id, name.to_string());
                }
            }
        } else if f.msg_type == MessageType::EntityInfo as u8 {
            if let Some(entry) = decode_entity_info(&f.payload) {
                schema.push(entry);
            }
        } else if f.msg_type == MessageType::SchemaDone as u8 {
            let _ = tx.send(SettingsMsg::Schema(schema.clone(), group_names));
            break;
        }
    }

    // GetAllSettings — values are truncated to 8 bytes per the ValueChunk wire format
    send_frame!(MessageType::GetAllSettingsReq, &[]);
    loop {
        let Some(f) = read_next_proto_frame(&mut port, &mut cobs, &mut buf, &mut pending, timeout, &rx) else {
            let _ = tx.send(SettingsMsg::Done);
            return;
        };
        if f.msg_type == MessageType::ValueChunk as u8 {
            let vals = decode_value_chunk(&f.payload);
            if !vals.is_empty() {
                let _ = tx.send(SettingsMsg::Values(vals));
            }
        } else if f.msg_type == MessageType::GetAllDone as u8 {
            break;
        }
    }

    // Re-fetch full values for string/bytes settings — GetAllSettings is capped at 8 bytes.
    // GetReq returns the full value via GetResp: [id_lo, id_hi, byte0..byteN].
    let string_ids: Vec<u16> = schema
        .iter()
        .filter(|e| e.data_type() == 12)
        .map(|e| e.id)
        .collect();
    for sid in string_ids {
        if matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)) {
            return;
        }
        let payload = sid.to_le_bytes();
        send_frame!(MessageType::GetReq, &payload);
        if let Some(f) =
            read_next_proto_frame(&mut port, &mut cobs, &mut buf, &mut pending, Duration::from_secs(2), &rx)
            && f.msg_type == MessageType::GetResp as u8
            && f.payload.len() >= 2
        {
            let resp_id = u16::from_le_bytes([f.payload[0], f.payload[1]]);
            if resp_id == sid {
                let _ = tx.send(SettingsMsg::Values(vec![(sid, f.payload[2..].to_vec())]));
            }
        }
    }

    // All values (including full strings) are now loaded — signal Ready.
    let _ = tx.send(SettingsMsg::ValuesDone);

    // Load all instances of every entity group so the GUI can browse without touching
    // the device's active profile.
    {
        let mut frame_buf = [0u8; MAX_FRAME_SIZE];
        let req = Frame::new(MessageType::GetAllInstancesReq as u8, seq, &[]);
        if let Ok(n) = encode_frame(req, &mut frame_buf) {
            let _ = port.write_all(&frame_buf[..n]);
        }
        seq = seq.wrapping_add(1);

        // InstanceContext payload: [entity_group: u8, instance_idx: u8]
        let mut current_group: u8 = 0;
        let mut current_instance: u8 = 0;
        let mut batch: Vec<(u16, Vec<u8>)> = Vec::new();

        while let Some(f) = read_next_proto_frame(&mut port, &mut cobs, &mut buf, &mut pending, timeout, &rx) {
            if f.msg_type == MessageType::InstanceContext as u8 {
                if !batch.is_empty() {
                    let _ = tx.send(SettingsMsg::InstanceBatch(
                        current_group,
                        current_instance,
                        batch.clone(),
                    ));
                    batch.clear();
                }
                current_group = f.payload.first().copied().unwrap_or(0);
                current_instance = f.payload.get(1).copied().unwrap_or(0);
            } else if f.msg_type == MessageType::ValueChunk as u8 {
                batch.extend(decode_value_chunk(&f.payload));
            } else if f.msg_type == MessageType::GetAllDone as u8 {
                if !batch.is_empty() {
                    let _ = tx.send(SettingsMsg::InstanceBatch(
                        current_group,
                        current_instance,
                        batch,
                    ));
                }
                let _ = tx.send(SettingsMsg::AllInstancesDone);
                break;
            }
        }
    }

    // Ready — process Set commands
    loop {
        match rx.try_recv() {
            Ok(SettingsCmd::Set(id, bytes)) => {
                let mut payload = [0u8; 2 + 64];
                payload[0..2].copy_from_slice(&id.to_le_bytes());
                let len = bytes.len().min(64);
                payload[2..2 + len].copy_from_slice(&bytes[..len]);
                send_frame!(MessageType::SetReq, &payload[..2 + len]);

                match read_next_proto_frame(
                    &mut port,
                    &mut cobs,
                    &mut buf,
                    &mut pending,
                    Duration::from_secs(2),
                    &rx,
                ) {
                    Some(f) if f.msg_type == MessageType::SetResp as u8 => {
                        let _ = tx.send(SettingsMsg::SetOk(id));
                    }
                    Some(f) if f.msg_type == MessageType::Error as u8 => {
                        let code = f.payload.first().copied().unwrap_or(0);
                        let _ = tx.send(SettingsMsg::SetErr(id, format!("Error code {}", code)));
                    }
                    _ => {
                        let _ = tx.send(SettingsMsg::SetErr(id, "No response".to_string()));
                    }
                }
            }
            Ok(SettingsCmd::SetInstance(instance_idx, id, bytes)) => {
                // [instance_idx: u8][setting_id: u16LE][value_len: u8][value...]
                let len = bytes.len().min(64);
                let mut payload = [0u8; 1 + 2 + 1 + 64];
                payload[0] = instance_idx;
                payload[1..3].copy_from_slice(&id.to_le_bytes());
                payload[3] = len as u8;
                payload[4..4 + len].copy_from_slice(&bytes[..len]);
                send_frame!(MessageType::SetInstanceReq, &payload[..4 + len]);

                match read_next_proto_frame(
                    &mut port,
                    &mut cobs,
                    &mut buf,
                    &mut pending,
                    Duration::from_secs(2),
                    &rx,
                ) {
                    Some(f) if f.msg_type == MessageType::SetResp as u8 => {
                        let _ = tx.send(SettingsMsg::SetInstanceOk(instance_idx, id));
                    }
                    Some(f) if f.msg_type == MessageType::Error as u8 => {
                        let code = f.payload.first().copied().unwrap_or(0);
                        let _ = tx.send(SettingsMsg::SetInstanceErr(
                            instance_idx,
                            id,
                            format!("Error code {}", code),
                        ));
                    }
                    _ => {
                        let _ = tx.send(SettingsMsg::SetInstanceErr(
                            instance_idx,
                            id,
                            "No response".to_string(),
                        ));
                    }
                }
            }
            Err(mpsc::TryRecvError::Empty) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(mpsc::TryRecvError::Disconnected) => break,
        }
    }

    let _ = tx.send(SettingsMsg::Done);
}
