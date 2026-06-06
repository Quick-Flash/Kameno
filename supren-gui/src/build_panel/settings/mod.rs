/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub mod panel;
pub mod protocol;
pub mod widgets;

use std::collections::HashMap;
use std::sync::mpsc;

use gpui::{ScrollHandle, *};
use ui::{
    Sizable as _, Size,
    input::{InputState, TextInput},
};

// ── Settings panel types ──────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct SchemaEntry {
    pub id: u16,
    pub name: String,
    pub entity_group: u8,
    pub flags: u8,
    pub constraints: [u8; 16],
    pub variants: Vec<(u8, String)>,
}

impl SchemaEntry {
    pub fn data_type(&self) -> u8 {
        (self.flags >> 4) & 0x0F
    }
    pub fn is_readonly(&self) -> bool {
        (self.flags & 0x02) != 0
    }
    pub fn is_utf8(&self) -> bool {
        (self.flags & 0x01) != 0
    }
}

#[derive(Clone, PartialEq)]
pub enum SettingsStatus {
    Connecting,
    LoadingSchema,
    LoadingValues,
    Ready,
    Error(String),
}

pub enum SettingsMsg {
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

pub enum SettingsCmd {
    Set(u16, Vec<u8>),
    /// Write directly to a specific instance slot without changing the active selection.
    SetInstance(u8, u16, Vec<u8>),
}

/// Isolated GPUI view wrapping a TextInput.
///
/// Putting TextInput in its own view means InputState cursor-blink notifications
/// only re-render this small widget, not the entire settings list in BuildPanel.
pub struct InlineEditor {
    pub state: gpui::Entity<InputState>,
    /// Use compact (Small) sizing — for narrow contexts like the profile number selector.
    pub small: bool,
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

pub struct SettingsState {
    pub status: SettingsStatus,
    pub schema: Vec<SchemaEntry>,
    pub values: HashMap<u16, Vec<u8>>,
    pub pending: HashMap<u16, Vec<u8>>,
    pub last_error: Option<String>,
    pub cmd_tx: mpsc::SyncSender<SettingsCmd>,
    pub scroll: ScrollHandle,
    /// Active inline text editor: (setting id, InlineEditor entity).
    pub editing: Option<(u16, gpui::Entity<InlineEditor>)>,
    /// Setting ID of `active_profile` in GlobalSettings, if found in schema.
    pub active_profile_id: Option<u16>,
    /// Maximum valid profile index (from active_profile constraints).
    pub active_profile_max: u8,
    /// Profile index when settings panel first opened, for "restore" affordance.
    pub original_profile: Option<u8>,
    /// Inline editor for typing a profile number directly.
    pub profile_editing: Option<gpui::Entity<InlineEditor>>,
    /// All instance data loaded from the device. Key = (entity_group, instance_idx).
    pub all_instances: HashMap<(u8, u8), HashMap<u16, Vec<u8>>>,
    /// Which profile slot (entity_group=1) the user is currently viewing.
    pub viewed_profile: u8,
    /// True once GetAllInstancesReq has completed.
    pub all_instances_loaded: bool,
    /// Pending writes to non-active instance slots. Key = (instance_idx, setting_id).
    pub pending_instance: HashMap<(u8, u16), Vec<u8>>,
    /// Group names received from the device: entity_group → raw protocol name.
    pub group_names: HashMap<u8, String>,
}
