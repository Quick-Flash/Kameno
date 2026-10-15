/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ExpressLRS module configuration, the `elrs.lua` equivalent: loads the
//! module's parameter tree, writes edits, and runs commands (bind, WiFi, …).
//!
//! The owner feeds every module frame to `on_frame` and sends whatever
//! `poll` returns. One request is outstanding at a time; a lost reply is
//! retried after a timeout.

use supren_no_panic::no_panic;

use crate::crsf::{
    self, ADDR_MODULE, Field, FieldKind, Message, ParamAssembler, TxFrame, command_status,
};

/// Field ids are 1..=field_count; more than this are ignored.
pub const MAX_FIELDS: usize = 64;
const ARENA_BYTES: usize = 4096;
const NAME_BYTES: usize = 24;
const MESSAGE_BYTES: usize = 32;
const INFO_BYTES: usize = 48;

/// elrs.lua: 0.5 s for the local module.
const READ_TIMEOUT_MS: u64 = 500;
const READ_RETRIES: u8 = 5;
const PING_MS: u64 = 1000;
const STATUS_MS: u64 = 1000;
/// Lets the module commit a write before it is read back (elrs.lua).
const RELOAD_DELAY_MS: u64 = 200;
const MIN_COMMAND_POLL_MS: u64 = 100;

/// Which page wants module traffic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuPage {
    Off,
    /// Device info and link status only.
    Status,
    /// Also loads the parameter tree.
    Config,
}

#[derive(Clone, Copy, Default)]
struct Span {
    start: u16,
    cap: u16,
    len: u16,
}

/// A running command (bind, WiFi, …) shown as a popup.
#[derive(Clone, Copy)]
pub struct Command {
    pub field: u8,
    /// `command_status` value last reported (or sent).
    pub status: u8,
    poll_ms: u64,
    info: [u8; INFO_BYTES],
    info_len: u8,
}

impl Command {
    #[no_panic]
    pub fn info(&self) -> &[u8] {
        self.info
            .get(..usize::from(self.info_len))
            .unwrap_or_default()
    }
}

pub struct ElrsMenu {
    name: [u8; NAME_BYTES],
    name_len: u8,
    pub version: (u8, u8, u8),
    pub is_elrs: bool,
    /// 0 until device info arrives.
    field_count: u8,
    /// ELRS status flags; bits above 1 are warnings described by `message`.
    pub flags: u8,
    message: [u8; MESSAGE_BYTES],
    message_len: u8,
    store: FieldStore,
    assembler: ParamAssembler,
    /// Field being loaded; 0 when idle.
    loading: u8,
    retries: u8,
    next_request_ms: u64,
    next_status_ms: u64,
    command: Option<Command>,
    write: Option<TxFrame>,
    page: MenuPage,
    /// Bumped whenever anything shown changes.
    revision: u32,
}

impl Default for ElrsMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl ElrsMenu {
    pub const fn new() -> Self {
        Self {
            name: [0; NAME_BYTES],
            name_len: 0,
            version: (0, 0, 0),
            is_elrs: false,
            field_count: 0,
            flags: 0,
            message: [0; MESSAGE_BYTES],
            message_len: 0,
            store: FieldStore::new(),
            assembler: ParamAssembler::new(),
            loading: 0,
            retries: 0,
            next_request_ms: 0,
            next_status_ms: 0,
            command: None,
            write: None,
            page: MenuPage::Off,
            revision: 0,
        }
    }

    #[no_panic]
    pub fn name(&self) -> &[u8] {
        self.name
            .get(..usize::from(self.name_len))
            .unwrap_or_default()
    }

    #[no_panic]
    pub fn message(&self) -> &[u8] {
        self.message
            .get(..usize::from(self.message_len))
            .unwrap_or_default()
    }

    #[no_panic]
    pub fn has_device(&self) -> bool {
        self.field_count != 0
    }

    #[no_panic]
    pub fn field_count(&self) -> u8 {
        self.field_count
    }

    /// Fields loaded so far in the current pass, for a progress line.
    #[no_panic]
    pub fn loading(&self) -> Option<u8> {
        self.loading.checked_sub(1)
    }

    #[no_panic]
    pub fn command(&self) -> Option<&Command> {
        self.command.as_ref()
    }

    #[no_panic]
    pub fn revision(&self) -> u32 {
        self.revision
    }

    /// Entering the config page reloads every field in place, so values
    /// changed elsewhere (model switch, module button) show up.
    #[no_panic]
    pub fn set_page(&mut self, page: MenuPage, now_ms: u64) {
        if page == self.page {
            return;
        }
        self.page = page;
        self.next_status_ms = now_ms;
        self.next_request_ms = now_ms;
        if page == MenuPage::Config {
            self.start_load(now_ms, 0);
        } else {
            self.loading = 0;
            self.command = None;
        }
    }

    #[no_panic]
    pub fn field(&self, id: u8) -> Option<Field<'_>> {
        crsf::parse_field(self.store.get(id)?)
    }

    /// Loaded, shown fields of `folder` (0 = root), in id order.
    pub fn visible(&self, folder: u8) -> impl Iterator<Item = (u8, Field<'_>)> {
        (1..=self.field_count).filter_map(move |id| {
            let field = self.field(id)?;
            let shown = field.parent == folder
                && !field.hidden
                && !matches!(field.kind, FieldKind::Unknown(_));
            shown.then_some((id, field))
        })
    }

    /// Writes a select index or integer value, then reloads the tree.
    #[no_panic]
    pub fn write_value(&mut self, id: u8, value: i32, now_ms: u64) {
        let size = match self.field(id).map(|field| field.kind) {
            Some(FieldKind::Select { .. }) => 1,
            Some(FieldKind::Int { size, .. }) => usize::from(size),
            _ => return,
        };
        let bytes = value.to_be_bytes();
        let Some(value) = bytes.get(4usize.saturating_sub(size)..) else {
            return;
        };
        self.write = Some(TxFrame::param_write(ADDR_MODULE, id, value));
        self.start_load(now_ms, RELOAD_DELAY_MS);
    }

    /// Starts a command field; progress arrives as entries for that field.
    #[no_panic]
    pub fn click(&mut self, id: u8, now_ms: u64) {
        let Some(Field {
            kind: FieldKind::Command { timeout, info, .. },
            ..
        }) = self.field(id)
        else {
            return;
        };
        let mut command = Command {
            field: id,
            status: command_status::CLICK,
            poll_ms: (u64::from(timeout) * 10).max(MIN_COMMAND_POLL_MS),
            info: [0; INFO_BYTES],
            info_len: 0,
        };
        command.set_info(info);
        self.command = Some(command);
        self.write = Some(TxFrame::param_write(
            ADDR_MODULE,
            id,
            &[command_status::CLICK],
        ));
        self.assembler.start(id);
        self.next_request_ms = now_ms + command.poll_ms;
        self.revision = self.revision.wrapping_add(1);
    }

    /// Answers a confirmation prompt.
    #[no_panic]
    pub fn confirm(&mut self, now_ms: u64) {
        let Some(command) = self.command.as_mut() else {
            return;
        };
        if command.status != command_status::ASK_CONFIRM {
            return;
        }
        command.status = command_status::CONFIRMED;
        self.write = Some(TxFrame::param_write(
            ADDR_MODULE,
            command.field,
            &[command_status::CONFIRMED],
        ));
        self.next_request_ms = now_ms + command.poll_ms;
        self.revision = self.revision.wrapping_add(1);
    }

    /// Cancels and closes the popup.
    #[no_panic]
    pub fn cancel(&mut self, now_ms: u64) {
        let Some(command) = self.command.take() else {
            return;
        };
        self.write = Some(TxFrame::param_write(
            ADDR_MODULE,
            command.field,
            &[command_status::CANCEL],
        ));
        self.start_load(now_ms, RELOAD_DELAY_MS);
    }

    /// Next frame to send, if any. Call often; requests self-pace.
    #[no_panic]
    pub fn poll(&mut self, now_ms: u64) -> Option<TxFrame> {
        if self.page == MenuPage::Off {
            return None;
        }
        if let Some(write) = self.write.take() {
            return Some(write);
        }
        if now_ms < self.next_request_ms {
            return None;
        }
        if self.field_count == 0 {
            self.next_request_ms = now_ms + PING_MS;
            return Some(TxFrame::ping());
        }
        if let Some(command) = self.command {
            if command.status == command_status::ASK_CONFIRM {
                return None;
            }
            self.next_request_ms = now_ms + command.poll_ms;
            return Some(TxFrame::param_write(
                ADDR_MODULE,
                command.field,
                &[command_status::QUERY],
            ));
        }
        if self.loading != 0 {
            if self.retries >= READ_RETRIES {
                self.advance(now_ms);
                if self.loading == 0 {
                    return None;
                }
            }
            self.retries += 1;
            self.next_request_ms = now_ms + READ_TIMEOUT_MS;
            return Some(TxFrame::param_read(
                ADDR_MODULE,
                self.loading,
                self.assembler.next_chunk(),
            ));
        }
        if now_ms >= self.next_status_ms {
            self.next_status_ms = now_ms + STATUS_MS;
            return Some(TxFrame::elrs_status_request());
        }
        None
    }

    /// Feeds one CRC-valid frame from the module.
    #[no_panic]
    pub fn on_frame(&mut self, frame: &[u8], now_ms: u64) {
        match crsf::decode(frame) {
            Message::DeviceInfo(info) if info.origin == ADDR_MODULE => {
                let count = info.field_count.min(MAX_FIELDS as u8);
                let changed = info.name != self.name() || count != self.field_count;
                let len = info.name.len().min(NAME_BYTES);
                if let (Some(dst), Some(src)) = (self.name.get_mut(..len), info.name.get(..len)) {
                    dst.copy_from_slice(src);
                }
                self.name_len = len as u8;
                self.version = info.version;
                self.is_elrs = info.is_elrs;
                self.field_count = count;
                if changed {
                    self.store = FieldStore::new();
                    self.command = None;
                    self.next_request_ms = now_ms;
                    if self.page == MenuPage::Config {
                        self.start_load(now_ms, 0);
                    } else {
                        self.loading = 0;
                    }
                    self.revision = self.revision.wrapping_add(1);
                }
            }
            Message::ParamEntry {
                origin: ADDR_MODULE,
                field,
                chunks_remaining,
                data,
            } => self.on_entry(field, chunks_remaining, data, now_ms),
            Message::ElrsStatus { flags, message, .. } => {
                let len = message.len().min(MESSAGE_BYTES);
                let changed = flags != self.flags || message.get(..len) != Some(self.message());
                if let (Some(dst), Some(src)) = (self.message.get_mut(..len), message.get(..len)) {
                    dst.copy_from_slice(src);
                }
                self.message_len = len as u8;
                self.flags = flags;
                if changed {
                    self.revision = self.revision.wrapping_add(1);
                }
            }
            _ => {}
        }
    }

    #[no_panic]
    fn on_entry(&mut self, field: u8, chunks_remaining: u8, data: &[u8], now_ms: u64) {
        let expected = match self.command {
            Some(command) => command.field,
            None => self.loading,
        };
        if field == 0 || field != expected {
            return;
        }
        let Some(full) = self.assembler.push(field, chunks_remaining, data) else {
            // Next chunk right away.
            self.retries = 0;
            self.next_request_ms = now_ms;
            return;
        };
        if let Some(command) = self.command.as_mut() {
            if let Some(FieldKind::Command { status, info, .. }) =
                crsf::parse_field(full).map(|field| field.kind)
            {
                command.status = status;
                command.set_info(info);
                self.revision = self.revision.wrapping_add(1);
                if status == command_status::READY {
                    self.command = None;
                    self.start_load(now_ms, 0);
                    return;
                }
            }
            self.next_request_ms = now_ms + command.poll_ms;
            return;
        }
        if self.store.put(field, full) {
            // Arena reset dropped earlier fields: `advance` restarts at 1.
            self.loading = 0;
        }
        self.advance(now_ms);
    }

    #[no_panic]
    fn start_load(&mut self, now_ms: u64, delay_ms: u64) {
        if self.field_count == 0 || self.page != MenuPage::Config {
            return;
        }
        self.loading = 1;
        self.retries = 0;
        self.store.fresh = false;
        self.assembler.start(1);
        self.next_request_ms = now_ms + delay_ms;
    }

    #[no_panic]
    fn advance(&mut self, now_ms: u64) {
        self.retries = 0;
        self.next_request_ms = now_ms;
        if self.loading >= self.field_count {
            self.loading = 0;
        } else {
            self.loading += 1;
            self.assembler.start(self.loading);
        }
        self.revision = self.revision.wrapping_add(1);
    }
}

/// Field entries packed in one arena, indexed by field id.
struct FieldStore {
    spans: [Span; MAX_FIELDS],
    arena: [u8; ARENA_BYTES],
    len: usize,
    /// Arena was reset during the current load pass; a further overflow
    /// drops the field instead of resetting again.
    fresh: bool,
}

impl FieldStore {
    const fn new() -> Self {
        Self {
            spans: [Span {
                start: 0,
                cap: 0,
                len: 0,
            }; MAX_FIELDS],
            arena: [0; ARENA_BYTES],
            len: 0,
            fresh: false,
        }
    }

    #[no_panic]
    fn get(&self, id: u8) -> Option<&[u8]> {
        let span = self.spans.get(usize::from(id).checked_sub(1)?)?;
        let start = usize::from(span.start);
        let data = self.arena.get(start..start + usize::from(span.len))?;
        (!data.is_empty()).then_some(data)
    }

    /// In place when it fits, else appended. A full arena resets once per
    /// load pass (returns true: earlier fields are gone); after that, fields
    /// that do not fit are dropped.
    #[no_panic]
    fn put(&mut self, id: u8, data: &[u8]) -> bool {
        let Some(index) = usize::from(id).checked_sub(1) else {
            return false;
        };
        let Some(old) = self.spans.get(index).copied() else {
            return false;
        };
        let len = data.len();
        let mut reset = false;
        let span = if len <= usize::from(old.cap) {
            Span {
                len: len as u16,
                ..old
            }
        } else {
            if self.len + len > ARENA_BYTES {
                if self.fresh {
                    if let Some(span) = self.spans.get_mut(index) {
                        span.len = 0;
                    }
                    return false;
                }
                self.spans = [Span::default(); MAX_FIELDS];
                self.len = 0;
                self.fresh = true;
                reset = true;
            }
            let start = self.len;
            self.len += len;
            Span {
                start: start as u16,
                cap: len as u16,
                len: len as u16,
            }
        };
        let start = usize::from(span.start);
        match self.arena.get_mut(start..start + len) {
            Some(dst) => dst.copy_from_slice(data),
            None => return reset,
        }
        if let Some(slot) = self.spans.get_mut(index) {
            *slot = span;
        }
        reset
    }
}

impl Command {
    #[no_panic]
    fn set_info(&mut self, info: &[u8]) {
        let len = info.len().min(INFO_BYTES);
        if let (Some(dst), Some(src)) = (self.info.get_mut(..len), info.get(..len)) {
            dst.copy_from_slice(src);
        }
        self.info_len = len as u8;
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::crsf::{ADDR_RADIO, SYNC, TYPE_DEVICE_INFO, TYPE_PARAM_ENTRY, crc8_d5};
    use std::vec;
    use std::vec::Vec;

    fn frame(frame_type: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = vec![SYNC, 0, frame_type, ADDR_RADIO, ADDR_MODULE];
        out.extend_from_slice(payload);
        out[1] = (out.len() - 1) as u8;
        out.push(crc8_d5(&out[2..]));
        out
    }

    fn device_info(fields: u8) -> Vec<u8> {
        let mut payload = b"TX\0ELRS".to_vec();
        // hardware id, version 3.5.3, field count, parameter version.
        payload.extend_from_slice(&[0, 0, 0, 0, 0, 3, 5, 3, fields, 0]);
        frame(TYPE_DEVICE_INFO, &payload)
    }

    fn entry(field: u8, remaining: u8, data: &[u8]) -> Vec<u8> {
        let mut payload = vec![field, remaining];
        payload.extend_from_slice(data);
        frame(TYPE_PARAM_ENTRY, &payload)
    }

    fn select(parent: u8, name: &str, options: &str, value: u8) -> Vec<u8> {
        let mut data = vec![parent, 9];
        data.extend_from_slice(name.as_bytes());
        data.push(0);
        data.extend_from_slice(options.as_bytes());
        data.extend_from_slice(&[0, value, 0, 0, 0, 0]);
        data
    }

    fn command(status: u8, info: &str) -> Vec<u8> {
        let mut data = vec![0, 13];
        data.extend_from_slice(b"Bind\0");
        data.extend_from_slice(&[status, 20]);
        data.extend_from_slice(info.as_bytes());
        data.push(0);
        data
    }

    fn read_of(frame: &TxFrame) -> (u8, u8) {
        let b = frame.as_bytes();
        assert_eq!(b[2], crsf::TYPE_PARAM_READ);
        (b[5], b[6])
    }

    #[test]
    fn loads_fields_in_order_with_chunks() {
        let mut menu = ElrsMenu::new();
        menu.set_page(MenuPage::Config, 0);
        // No device yet: ping.
        assert_eq!(menu.poll(0).unwrap().as_bytes()[2], crsf::TYPE_PING);
        menu.on_frame(&device_info(2), 1);
        assert_eq!(read_of(&menu.poll(1).unwrap()), (1, 0));
        let rate = select(0, "Packet Rate", "50Hz;250Hz;500Hz", 1);
        menu.on_frame(&entry(1, 1, &rate[..5]), 2);
        assert_eq!(read_of(&menu.poll(2).unwrap()), (1, 1));
        menu.on_frame(&entry(1, 0, &rate[5..]), 3);
        assert_eq!(menu.loading(), Some(1));
        assert_eq!(read_of(&menu.poll(3).unwrap()), (2, 0));
        menu.on_frame(&entry(2, 0, &command(0, "")), 4);
        assert_eq!(menu.loading(), None);
        let ids: Vec<u8> = menu.visible(0).map(|(id, _)| id).collect();
        assert_eq!(ids, vec![1, 2]);
        assert!(matches!(
            menu.field(1).unwrap().kind,
            FieldKind::Select { value: 1, .. }
        ));
        // Idle: status request once a second.
        assert_eq!(menu.poll(4).unwrap().as_bytes()[2], crsf::TYPE_PARAM_WRITE);
        assert!(menu.poll(5).is_none());
    }

    #[test]
    fn lost_reply_retries_then_skips() {
        let mut menu = ElrsMenu::new();
        menu.set_page(MenuPage::Config, 0);
        menu.on_frame(&device_info(2), 0);
        let mut now = 0;
        for _ in 0..READ_RETRIES {
            assert_eq!(read_of(&menu.poll(now).unwrap()), (1, 0));
            assert!(menu.poll(now + 1).is_none());
            now += READ_TIMEOUT_MS;
        }
        assert_eq!(read_of(&menu.poll(now).unwrap()), (2, 0));
    }

    #[test]
    fn write_then_reload_in_place() {
        let mut menu = ElrsMenu::new();
        menu.set_page(MenuPage::Config, 0);
        menu.on_frame(&device_info(1), 0);
        menu.poll(0);
        menu.on_frame(&entry(1, 0, &select(0, "Rate", "a;b;c", 0)), 0);
        menu.write_value(1, 2, 10);
        let write = menu.poll(10).unwrap();
        assert_eq!(
            &write.as_bytes()[2..7],
            &[crsf::TYPE_PARAM_WRITE, ADDR_MODULE, ADDR_RADIO, 1, 2]
        );
        assert!(menu.poll(11).is_none(), "waits for module commit");
        assert_eq!(read_of(&menu.poll(10 + RELOAD_DELAY_MS).unwrap()), (1, 0));
        // Old value still shown while reloading.
        assert!(menu.field(1).is_some());
        menu.on_frame(&entry(1, 0, &select(0, "Rate", "a;b;c", 2)), 300);
        assert!(matches!(
            menu.field(1).unwrap().kind,
            FieldKind::Select { value: 2, .. }
        ));
    }

    #[test]
    fn command_confirm_flow() {
        let mut menu = ElrsMenu::new();
        menu.set_page(MenuPage::Config, 0);
        menu.on_frame(&device_info(1), 0);
        menu.poll(0);
        menu.on_frame(&entry(1, 0, &command(0, "")), 0);
        menu.click(1, 10);
        let click = menu.poll(10).unwrap();
        assert_eq!(&click.as_bytes()[5..7], &[1, command_status::CLICK]);
        menu.on_frame(
            &entry(1, 0, &command(command_status::ASK_CONFIRM, "Sure?")),
            20,
        );
        let cmd = menu.command().unwrap();
        assert_eq!(
            (cmd.status, cmd.info()),
            (command_status::ASK_CONFIRM, &b"Sure?"[..])
        );
        assert!(menu.poll(10_000).is_none(), "no query while asking");
        menu.confirm(30);
        let confirm = menu.poll(30).unwrap();
        assert_eq!(&confirm.as_bytes()[5..7], &[1, command_status::CONFIRMED]);
        // Executing: query each timeout (200 ms).
        menu.on_frame(
            &entry(1, 0, &command(command_status::EXECUTING, "Binding")),
            40,
        );
        assert!(menu.poll(100).is_none());
        let query = menu.poll(240).unwrap();
        assert_eq!(&query.as_bytes()[5..7], &[1, command_status::QUERY]);
        menu.on_frame(&entry(1, 0, &command(command_status::READY, "")), 250);
        assert!(menu.command().is_none());
        assert_eq!(read_of(&menu.poll(250).unwrap()), (1, 0), "reloads after");
    }

    #[test]
    fn arena_overflow_resets_once_then_drops() {
        let mut menu = ElrsMenu::new();
        menu.set_page(MenuPage::Config, 0);
        menu.on_frame(&device_info(3), 0);
        let big = |n: u8| {
            let mut data = vec![0, 12];
            data.extend_from_slice(b"Info\0");
            data.extend(core::iter::repeat_n(b'x', 1800));
            data.push(n);
            data.push(0);
            data
        };
        // Bypass framing: entries this large span many chunks on the wire.
        assert!(!menu.store.put(1, &big(1)));
        assert!(!menu.store.put(2, &big(2)));
        assert!(menu.store.put(3, &big(3)), "reset");
        assert!(menu.field(3).is_some());
        assert!(menu.field(1).is_none(), "reset dropped earlier fields");
        assert!(!menu.store.put(1, &big(1)));
        assert!(!menu.store.put(2, &big(2)));
        assert!(menu.field(2).is_none(), "second overflow drops");
        assert!(menu.field(1).is_some());
    }
}
