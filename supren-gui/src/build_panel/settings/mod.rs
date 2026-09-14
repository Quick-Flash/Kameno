/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub mod panel;
pub mod protocol;
pub mod widgets;

use std::collections::HashMap;
use std::sync::mpsc;

use gpui::ScrollHandle;

pub use crate::build_panel::text_prompt::InlineEditor;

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
    CalibrationStarted,
    Error(String),
    Done,
}

pub enum SettingsCmd {
    Set(u16, Vec<u8>),
    /// Write directly to a specific instance slot without changing the active selection.
    SetInstance(u8, u16, Vec<u8>),
    StartCalibration(supren_protocol::messages::CalibrationTarget),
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
