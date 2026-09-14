/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, ScrollHandle, *};
use ui::{
    input::{InputEvent, InputState, SelectAll},
    switch::Switch,
};

use super::super::BuildPanel;
use super::protocol::run_settings_protocol;
use super::widgets::{
    StepBtnParams, apply_button, commit_inline_edit, constraint_hint, format_setting_value,
    setting_type_label, step_btn, str_djb2,
};
use super::{InlineEditor, SettingsCmd, SettingsMsg, SettingsState, SettingsStatus};
use crate::scrollbar::{Scrollbar, ScrollbarShow};

pub fn open_settings_panel(panel: &mut BuildPanel, cx: &mut Context<BuildPanel>) {
    if panel.settings.is_some() {
        return;
    }
    // See files_panel::open_files_panel's identical check: avoids racing
    // the background telemetry poller's actual serial I/O with a brand new
    // connection on the same physical USB port.
    if panel.telemetry_poll_in_flight {
        return;
    }
    // Release any other port owner before opening settings.
    if let Some(tx) = panel.monitor_stop_tx.take() {
        let _ = tx.try_send(());
    }
    crate::build_panel::telemetry_panel::close_telemetry_panel(panel);
    crate::build_panel::files_panel::close_files_panel(panel);
    let port_name = match &panel.device_status {
        super::super::DeviceStatus::Connected(p) => p.clone(),
        _ => return,
    };

    let (msg_tx, msg_rx) = mpsc::channel::<SettingsMsg>();
    let (cmd_tx, cmd_rx) = mpsc::sync_channel::<SettingsCmd>(8);
    let msg_rx = std::sync::Arc::new(std::sync::Mutex::new(msg_rx));

    panel.settings = Some(SettingsState {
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
                                    if let Some(slot) = state.all_instances.get(&(1u8, new_idx)) {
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
                            if let Some(v) = state.pending_instance.remove(&(instance_idx, id)) {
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
                        SettingsMsg::CalibrationStarted => {
                            state.last_error = None;
                        }
                        SettingsMsg::Error(msg) => {
                            state.status = SettingsStatus::Error(msg);
                        }
                        SettingsMsg::Done => {
                            if !matches!(state.status, SettingsStatus::Error(_)) {
                                state.status = SettingsStatus::Error("Disconnected".to_string());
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

pub fn render_settings_content(panel: &mut BuildPanel, cx: &mut Context<BuildPanel>) -> AnyElement {
    let Some(state) = &panel.settings else {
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
        .when(is_ready, |el| {
            el.child(
                div()
                    .id("settings-calibrate-buttons")
                    .px_2()
                    .py_px()
                    .rounded_sm()
                    .text_xs()
                    .bg(rgb(0x21262d))
                    .text_color(rgb(0xc9d1d9))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x30363d)))
                    .on_click(cx.listener(|this, _, _, _| {
                        if let Some(s) = &this.settings {
                            let _ = s.cmd_tx.try_send(SettingsCmd::StartCalibration(
                                supren_protocol::messages::CalibrationTarget::Buttons,
                            ));
                        }
                    }))
                    .child("Calibrate Buttons"),
            )
            .child(
                div()
                    .id("settings-calibrate-sticks")
                    .px_2()
                    .py_px()
                    .rounded_sm()
                    .text_xs()
                    .bg(rgb(0x21262d))
                    .text_color(rgb(0xc9d1d9))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(0x30363d)))
                    .on_click(cx.listener(|this, _, _, _| {
                        if let Some(s) = &this.settings {
                            let _ = s.cmd_tx.try_send(SettingsCmd::StartCalibration(
                                supren_protocol::messages::CalibrationTarget::Sticks,
                            ));
                        }
                    }))
                    .child("Calibrate Sticks"),
            )
        })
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
                                let _ =
                                    s.cmd_tx.try_send(SettingsCmd::SetInstance(inst, id, bytes));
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

    let schema = &state.schema;
    let values = &state.values;
    let pending = &state.pending;
    let pending_instance = &state.pending_instance;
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
    let all_instances = &state.all_instances;
    let all_instances_loaded = state.all_instances_loaded;
    let profile_editing = state.profile_editing.clone();
    let is_editing_profile = profile_editing.is_some();
    let group_names = &state.group_names;

    // Groups whose name starts with '_' are internal — hide them from the rendered list.
    let hidden_groups: std::collections::HashSet<u8> = group_names
        .iter()
        .filter(|(_, n)| n.starts_with('_'))
        .map(|(id, _)| *id)
        .collect();

    let mut sorted: Vec<_> = schema
        .iter()
        .filter(|e| !hidden_groups.contains(&e.entity_group))
        .collect();
    sorted.sort_by(|a, b| {
        a.entity_group
            .cmp(&b.entity_group)
            .then_with(|| a.name.cmp(&b.name))
    });

    let mut rows: Vec<AnyElement> = Vec::new();
    let mut cur_group: Option<u8> = None;
    let mut cur_path_stack: Vec<String> = Vec::new();

    for entry in sorted {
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
            let is_collapsed = *panel.section_collapsed.get(&gkey).unwrap_or(&false);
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
                                                let text = s.profile_editing.as_ref().map(|e| {
                                                    e.read(cx).state.read(cx).value().to_string()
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
                                el.child(div().text_xs().text_color(rgb(0x34d399)).child("active"))
                            })
                            .into_any_element()
                    };

                    // "Set Active" — makes the viewed profile the device's active profile.
                    // Only shown when viewing a non-active slot.
                    let set_active_btn: Option<AnyElement> = if all_instances_loaded
                        && cur != active_profile
                    {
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
                                        let _ =
                                            s.cmd_tx.try_send(SettingsCmd::Set(ap_id, vec![cur]));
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
        if *panel.section_collapsed.get(&gkey).unwrap_or(&false) {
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
                !*panel
                    .section_collapsed
                    .get(&format!("g:{}:{}", group, ap))
                    .unwrap_or(&false)
            });
            if !ancestors_ok {
                continue;
            }

            let seg_display = prefix[depth].to_string();
            let is_collapsed = *panel.section_collapsed.get(&sk).unwrap_or(&false);
            let chevron = if is_collapsed { "▶" } else { "▼" };
            let sk2 = sk;
            let divider_col = if depth == 0 {
                rgb(0x1c2128)
            } else {
                rgb(0x161b22)
            };
            let eid =
                (20u64 + depth as u64) << 48 | (group as u64) << 32 | str_djb2(&path_so_far) as u64;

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
            !*panel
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
            // Active slot: pending -> live values -> initial snapshot fallback.
            pending.get(&id).or_else(|| {
                values.get(&id).or_else(|| {
                    all_instances
                        .get(&(entry.entity_group, viewed_idx))
                        .and_then(|m| m.get(&id))
                })
            })
        } else {
            // Non-active slot: instance-pending -> snapshot.
            pending_instance.get(&(viewed_idx, id)).or_else(|| {
                all_instances
                    .get(&(entry.entity_group, viewed_idx))
                    .and_then(|m| m.get(&id))
            })
        };
        let has_pending = if viewing_active {
            pending.contains_key(&id)
        } else {
            pending_instance.contains_key(&(viewed_idx, id))
        };
        let display = eff_bytes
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
                    let cur = eff_bytes.and_then(|b| b.first().copied()).unwrap_or(0);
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
                                .when(active, |el| el.bg(rgb(0x1f6feb)).text_color(rgb(0xffffff)))
                                .when(!active, |el| {
                                    el.bg(rgb(0x21262d))
                                        .text_color(rgb(0x8b949e))
                                        .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(s) = &mut this.settings {
                                        if viewing_active {
                                            s.pending.insert(id, vec![v]);
                                        } else {
                                            s.pending_instance.insert((viewed_idx, id), vec![v]);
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
                    let cur = eff_bytes.and_then(|b| b.first().copied()).unwrap_or(0) != 0;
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
