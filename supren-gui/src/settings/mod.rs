/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Settings loaded from the radio, plus the user's unsaved changes.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use supren_protocol::body::{
    CalibrationBody, DoneBody, ErrorBody, GroupInfoBody, IdBody, InstanceContextBody,
    SetInstanceBody, StatusBody, ValueBody, decode_body, encode_body,
};
use supren_protocol::entity::MAX_BYTES_LEN;
use supren_protocol::frame::MAX_PAYLOAD_SIZE;
use supren_protocol::messages::{CalibrationTarget, MessageType};
use zgui::prelude::*;

use crate::device::{Device, Frame};
use crate::work::off_thread;
pub use supren_settings_model::{Entry, Kind};

/// A value's place: the instance for instanced groups (profiles), and the id.
pub type Key = (Option<u8>, u16);

#[derive(Clone, Debug, PartialEq)]
pub enum Load {
    Idle,
    Loading,
    Ready,
    Failed(String),
}

/// Everything read from the radio in one load.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loaded {
    pub entries: Vec<Entry>,
    /// Group id → name, in id order. Names starting with `_` are internal.
    pub groups: BTreeMap<u8, String>,
    pub values: HashMap<Key, Vec<u8>>,
    /// Groups with one value set per instance (profiles), and their instance count.
    pub instanced: BTreeMap<u8, u8>,
}

impl Loaded {
    /// The setting that selects the active profile: `profiles` in an internal group.
    pub fn profile_selector(&self) -> Option<&Entry> {
        self.entries.iter().find(|e| {
            e.name == "profiles"
                && self
                    .groups
                    .get(&e.group)
                    .is_some_and(|n| n.starts_with('_'))
        })
    }

    pub fn active_profile(&self) -> u8 {
        self.profile_selector()
            .and_then(|e| self.values.get(&(None, e.id)))
            .and_then(|v| v.first().copied())
            .unwrap_or(0)
    }
}

#[derive(Clone, Copy)]
pub struct Settings {
    pub load: RwSignal<Load>,
    pub data: RwSignal<Loaded>,
    pub draft: RwSignal<HashMap<Key, Vec<u8>>>,
    /// The profile instance the page shows.
    pub profile: RwSignal<u8>,
    pub busy: RwSignal<bool>,
    /// A filter handed over from the command palette.
    pub query: RwSignal<String>,
}

impl Settings {
    pub fn new() -> Self {
        Self {
            load: RwSignal::new(Load::Idle),
            data: RwSignal::new(Loaded::default()),
            draft: RwSignal::new(HashMap::new()),
            profile: RwSignal::new(0),
            busy: RwSignal::new(false),
            query: RwSignal::new(String::new()),
        }
    }

    /// The value shown for `key`: the draft if any, else the radio's.
    pub fn value(&self, key: Key) -> Option<Vec<u8>> {
        self.draft
            .with(|d| d.get(&key).cloned())
            .or_else(|| self.data.with(|d| d.values.get(&key).cloned()))
    }

    /// Records an edit; an edit back to the radio's value is no edit.
    pub fn edit(&self, key: Key, bytes: Vec<u8>) {
        let original = self.data.with_untracked(|d| d.values.get(&key).cloned());
        self.draft.update(|d| {
            if original.as_ref() == Some(&bytes) {
                d.remove(&key);
            } else {
                d.insert(key, bytes);
            }
        });
    }

    /// Reads schema and values from the radio.
    pub fn reload(&self, device: Device) {
        if self.load.get_untracked() == Load::Loading {
            return;
        }
        self.load.set(Load::Loading);
        let this = *self;
        off_thread(
            move || load(&device),
            move |loaded| match loaded {
                Ok(data) => {
                    this.profile.set(data.active_profile());
                    this.data.set(data);
                    this.draft.update(HashMap::clear);
                    this.load.set(Load::Ready);
                }
                Err(message) => this.load.set(Load::Failed(message)),
            },
        );
    }

    /// Writes every draft value. Values the radio accepted leave the draft.
    pub fn apply(&self, device: Device, done: impl FnOnce(Vec<String>) + Send + 'static) {
        let draft = self.draft.get_untracked();
        let active = self.data.with_untracked(Loaded::active_profile);
        let this = *self;
        self.busy.set(true);
        let writes = move || {
            draft
                .into_iter()
                .map(|(key, bytes)| (key, write(&device, key, &bytes, active), bytes))
                .collect::<Vec<_>>()
        };
        off_thread(writes, move |results| {
            let mut errors = Vec::new();
            for (key, result, bytes) in results {
                match result {
                    Ok(()) => {
                        this.data.update(|d| {
                            d.values.insert(key, bytes);
                        });
                        this.draft.update(|d| {
                            d.remove(&key);
                        });
                    }
                    Err(message) => errors.push(message),
                }
            }
            this.busy.set(false);
            done(errors);
        });
    }

    /// Makes `profile` the radio's active profile.
    pub fn activate(&self, device: Device, profile: u8) {
        let Some(selector) = self
            .data
            .with_untracked(|d| d.profile_selector().map(|e| e.id))
        else {
            return;
        };
        let this = *self;
        off_thread(
            move || write(&device, (None, selector), &[profile], 0),
            move |ok| {
                if ok.is_ok() {
                    this.data.update(|d| {
                        d.values.insert((None, selector), vec![profile]);
                    });
                }
            },
        );
    }
}

const TIMEOUT: Duration = Duration::from_secs(5);

/// Encodes a message body; a macro so this crate need not name serde.
macro_rules! encode {
    ($body:expr) => {{
        let mut buf = [0_u8; MAX_PAYLOAD_SIZE];
        encode_body($body, &mut buf).and_then(|n| buf.get(..n).map(<[u8]>::to_vec))
    }};
}

fn error_message(what: &str, frame: &Frame) -> String {
    let code = decode_body::<ErrorBody>(&frame.payload).map_or(0, |e| e.code);
    format!("{what} failed: error code {code}")
}

/// One streamed response, ending at `last` or an `Error` frame.
fn stream(device: &Device, request: MessageType, last: MessageType) -> Result<Vec<Frame>, String> {
    let frames = device.request(
        request,
        Vec::new(),
        Box::new(move |f| f.msg_type == last as u8 || f.msg_type == MessageType::Error as u8),
        TIMEOUT,
    )?;
    match frames.last() {
        Some(f) if f.msg_type == MessageType::Error as u8 => {
            Err(error_message("Reading settings", f))
        }
        _ => Ok(frames),
    }
}

/// Values from `ValueChunk` and single `GetResp` frames.
fn values(frame: &Frame) -> Option<Vec<(u16, Vec<u8>)>> {
    use supren_protocol::body::Items;
    if frame.msg_type == MessageType::GetResp as u8 {
        let value: ValueBody = decode_body(&frame.payload)?;
        return Some(vec![(value.id, value.value.to_vec())]);
    }
    let mut items = Items::<ValueBody>::new(&frame.payload);
    let values = items.by_ref().map(|v| (v.id, v.value.to_vec())).collect();
    (!items.is_malformed()).then_some(values)
}

pub fn load(device: &Device) -> Result<Loaded, String> {
    let malformed = || "The radio sent a malformed settings response".to_string();
    let mut data = Loaded::default();

    for frame in stream(device, MessageType::GetSchemaReq, MessageType::SchemaDone)? {
        if frame.msg_type == MessageType::GroupInfo as u8 {
            let body: GroupInfoBody = decode_body(&frame.payload).ok_or_else(malformed)?;
            data.groups.insert(
                body.entity_group,
                String::from_utf8_lossy(body.name).into_owned(),
            );
        } else if frame.msg_type == MessageType::EntityInfo as u8 {
            data.entries
                .push(Entry::decode(&frame.payload).ok_or_else(malformed)?);
        }
    }

    for frame in stream(
        device,
        MessageType::GetAllSettingsReq,
        MessageType::GetAllDone,
    )? {
        if matches!(
            MessageType::from_u8(frame.msg_type),
            Some(MessageType::ValueChunk | MessageType::GetResp)
        ) {
            for (id, bytes) in values(&frame).ok_or_else(malformed)? {
                data.values.insert((None, id), bytes);
            }
        }
    }

    let mut context = None;
    for frame in stream(
        device,
        MessageType::GetAllInstancesReq,
        MessageType::GetAllDone,
    )? {
        match MessageType::from_u8(frame.msg_type) {
            Some(MessageType::InstanceContext) => {
                let body: InstanceContextBody =
                    decode_body(&frame.payload).ok_or_else(malformed)?;
                let count = data.instanced.entry(body.entity_group).or_default();
                *count = (*count).max(body.instance_idx.saturating_add(1));
                context = Some(body.instance_idx);
            }
            Some(MessageType::ValueChunk | MessageType::GetResp) => {
                let instance = context.ok_or_else(malformed)?;
                for (id, bytes) in values(&frame).ok_or_else(malformed)? {
                    data.values.insert((Some(instance), id), bytes);
                }
            }
            Some(MessageType::GetAllDone) => {
                decode_body::<DoneBody>(&frame.payload).ok_or_else(malformed)?;
            }
            _ => {}
        }
    }
    Ok(data)
}

/// Writes one value: the active profile through `Set`, other profiles through `SetInstance`.
fn write(device: &Device, (instance, id): Key, bytes: &[u8], active: u8) -> Result<(), String> {
    let value = &bytes[..bytes.len().min(MAX_BYTES_LEN)];
    let (msg_type, payload) = match instance {
        Some(instance_idx) if instance_idx != active => (
            MessageType::SetInstanceReq,
            encode!(&SetInstanceBody {
                instance_idx,
                id,
                value
            }),
        ),
        _ => (MessageType::SetReq, encode!(&ValueBody { id, value })),
    };
    let payload = payload.ok_or("The value does not fit in a frame")?;
    let frames = device.request(
        msg_type,
        payload,
        Box::new(|_| true),
        Duration::from_secs(2),
    )?;
    match frames.last() {
        Some(f)
            if f.msg_type == MessageType::SetResp as u8
                && decode_body::<IdBody>(&f.payload).is_some_and(|b| b.id == id) =>
        {
            Ok(())
        }
        Some(f) if f.msg_type == MessageType::Error as u8 => Err(error_message("Saving", f)),
        _ => Err("The radio gave no answer".into()),
    }
}

pub fn calibrate(device: &Device, target: CalibrationTarget) -> Result<(), String> {
    let payload = encode!(&CalibrationBody {
        target: target as u8
    })
    .ok_or("Encoding failed")?;
    let frames = device.request(
        MessageType::StartCalibrationReq,
        payload,
        Box::new(|_| true),
        Duration::from_secs(2),
    )?;
    match frames.last() {
        Some(f)
            if f.msg_type == MessageType::StartCalibrationResp as u8
                && decode_body::<StatusBody>(&f.payload).is_some_and(|s| s.status == 0) =>
        {
            Ok(())
        }
        Some(f) if f.msg_type == MessageType::Error as u8 => Err(error_message("Calibration", f)),
        _ => Err("The radio gave no answer".into()),
    }
}
