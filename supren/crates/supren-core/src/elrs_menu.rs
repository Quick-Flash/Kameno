/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Paged module menu. The module remains the schema store: only eight rows,
//! parent IDs and one streaming projection live in RAM. All 255 field IDs and
//! all 256 chunks of an entry are supported without a full-tree allocation.

use crate::crsf::{self, ADDR_MODULE, Field, FieldKind, Message, TxFrame, command_status};
use crate::crsf_field::{FieldData, FieldStream};

/// Fields held per page: a typical module root folder fits on one page and
/// one screen (`widgets::LIST_ROWS` is 13, leaving a row for Next page).
pub const PAGE_FIELDS: usize = 12;
const READ_TIMEOUT_MS: u64 = 500;
const READ_RETRIES: u8 = 5;
const RELOAD_DELAY_MS: u64 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuPage {
    Off,
    Status,
    Config,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuError {
    ReadFailed,
    MalformedField,
    CommandTimeout,
}

#[derive(Clone, Copy)]
pub struct Command {
    pub field: u8,
    pub status: u8,
    poll_ms: u64,
    info: [u8; 48],
    info_len: u8,
}
impl Command {
    pub fn info(&self) -> &[u8] {
        self.info
            .get(..usize::from(self.info_len))
            .unwrap_or_default()
    }
    fn set_info(&mut self, info: &[u8]) {
        let len = info.len().min(self.info.len());
        if let (Some(dst), Some(src)) = (self.info.get_mut(..len), info.get(..len)) {
            dst.copy_from_slice(src);
        }
        self.info_len = len as u8;
    }
}

#[derive(Clone, Copy)]
struct Row {
    id: u8,
    data: FieldData,
}
impl Row {
    const EMPTY: Self = Self {
        id: 0,
        data: FieldData::new(),
    };
}

// Budget: twelve ~137 B rows plus the 256 B parent table and stream state.
const _: () = assert!(core::mem::size_of::<ElrsMenu>() < 2560);

pub struct ElrsMenu {
    name: [u8; 24],
    name_len: u8,
    pub version: (u8, u8, u8),
    pub is_elrs: bool,
    field_count: u8,
    device: bool,
    pub flags: u8,
    message: [u8; 32],
    message_len: u8,
    rows: [Row; PAGE_FIELDS],
    row_count: u8,
    parents: [u8; 256],
    folder: u8,
    title: [u8; 24],
    title_len: u8,
    offset: u16,
    matched: u16,
    more: bool,
    stream: FieldStream,
    loading: u8,
    title_loading: bool,
    detail: bool,
    selection_retry: bool,
    retries: u8,
    restarts: u8,
    next_request_ms: u64,
    next_status_ms: u64,
    command: Option<Command>,
    write: Option<TxFrame>,
    page: MenuPage,
    revision: u32,
    pub error: Option<MenuError>,
}

impl Default for ElrsMenu {
    fn default() -> Self {
        Self::new()
    }
}
impl ElrsMenu {
    pub const fn new() -> Self {
        Self {
            name: [0; 24],
            name_len: 0,
            version: (0, 0, 0),
            is_elrs: false,
            field_count: 0,
            device: false,
            flags: 0,
            message: [0; 32],
            message_len: 0,
            rows: [Row::EMPTY; PAGE_FIELDS],
            row_count: 0,
            parents: [0; 256],
            folder: 0,
            title: [0; 24],
            title_len: 0,
            offset: 0,
            matched: 0,
            more: false,
            stream: FieldStream::new(0),
            loading: 0,
            title_loading: false,
            detail: false,
            selection_retry: false,
            retries: 0,
            restarts: 0,
            next_request_ms: 0,
            next_status_ms: 0,
            command: None,
            write: None,
            page: MenuPage::Off,
            revision: 0,
            error: None,
        }
    }
    pub fn name(&self) -> &[u8] {
        self.name
            .get(..usize::from(self.name_len))
            .unwrap_or_default()
    }
    pub fn message(&self) -> &[u8] {
        self.message
            .get(..usize::from(self.message_len))
            .unwrap_or_default()
    }
    pub fn folder_name(&self) -> &[u8] {
        self.title
            .get(..usize::from(self.title_len))
            .unwrap_or_default()
    }
    pub fn has_device(&self) -> bool {
        self.device
    }
    pub fn field_count(&self) -> u8 {
        self.field_count
    }
    pub fn loading(&self) -> Option<u8> {
        self.loading.checked_sub(1)
    }
    pub fn command(&self) -> Option<&Command> {
        self.command.as_ref()
    }
    pub fn revision(&self) -> u32 {
        self.revision
    }
    pub fn has_previous(&self) -> bool {
        self.offset != 0
    }
    pub fn has_next(&self) -> bool {
        self.more
    }
    pub fn parent(&self, id: u8) -> u8 {
        self.parents.get(usize::from(id)).copied().unwrap_or(0)
    }
    fn changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Invalidate cached schema, outstanding edits and commands on a new link
    /// generation. Reconnecting the same name/version still needs fresh data.
    pub fn reset_connection(&mut self, now_ms: u64) {
        let page = self.page;
        let revision = self.revision;
        *self = Self::new();
        self.page = page;
        self.revision = revision.wrapping_add(1);
        self.next_request_ms = now_ms;
    }

    pub fn set_page(&mut self, page: MenuPage, now_ms: u64) {
        if page == self.page {
            return;
        }
        self.page = page;
        self.write = None;
        self.command = None;
        self.loading = 0;
        self.next_status_ms = now_ms;
        self.next_request_ms = now_ms;
        if page == MenuPage::Config {
            self.folder = 0;
            self.offset = 0;
            self.start_load(now_ms, 0);
        }
    }
    pub fn field(&self, id: u8) -> Option<Field<'_>> {
        self.rows.iter().find(|row| row.id == id)?.data.field()
    }
    pub fn visible(&self, folder: u8) -> impl Iterator<Item = (u8, Field<'_>)> {
        self.rows.iter().filter_map(move |row| {
            if row.id == 0 {
                return None;
            }
            let field = row.data.field()?;
            (field.parent == folder && !field.hidden).then_some((row.id, field))
        })
    }
    pub fn open_folder(&mut self, folder: u8, now_ms: u64) {
        self.folder = folder;
        self.offset = 0;
        self.title_len = 0;
        self.start_load(now_ms, 0);
    }
    pub fn turn_page(&mut self, forward: bool, now_ms: u64) {
        if (forward && !self.more) || (!forward && self.offset == 0) {
            return;
        }
        self.offset = if forward {
            self.offset + PAGE_FIELDS as u16
        } else {
            self.offset.saturating_sub(PAGE_FIELDS as u16)
        };
        self.start_load(now_ms, 0);
    }
    /// Select options are fetched on demand. Only the selected label and
    /// neighboring nonempty wire indices are retained, so hundreds of long
    /// options cost the same RAM as a short list.
    pub fn step_selection(&mut self, id: u8, direction: i32, now_ms: u64) -> Option<i32> {
        if self.loading != 0 {
            return None;
        }
        let FieldKind::Selection { previous, next, .. } = self.field(id)?.kind else {
            return None;
        };
        let target = if direction > 0 { next } else { previous }?;
        self.detail = true;
        self.loading = id;
        self.stream = FieldStream::new(target);
        self.selection_retry = true;
        self.retries = 0;
        self.next_request_ms = now_ms;
        Some(i32::from(target))
    }
    pub fn write_value(&mut self, id: u8, value: i32, now_ms: u64) {
        if self.loading != 0 {
            return;
        }
        let size = match self.field(id).map(|field| field.kind) {
            Some(FieldKind::Selection { .. }) => 1,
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
    pub fn click(&mut self, id: u8, now_ms: u64) {
        if self.loading != 0 {
            return;
        }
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
            poll_ms: (u64::from(timeout) * 10).max(100),
            info: [0; 48],
            info_len: 0,
        };
        command.set_info(info);
        self.command = Some(command);
        self.write = Some(TxFrame::param_write(
            ADDR_MODULE,
            id,
            &[command_status::CLICK],
        ));
        self.stream = FieldStream::new(0);
        self.retries = 0;
        self.next_request_ms = now_ms;
        self.changed();
    }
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
        self.retries = 0;
        self.next_request_ms = now_ms;
        self.changed();
    }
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

    /// State advances only if transport accepts the request. In particular a
    /// busy transport cannot consume a one-shot write/click/confirmation.
    pub fn poll_send(&mut self, now_ms: u64, mut send: impl FnMut(TxFrame) -> bool) {
        if self.page == MenuPage::Off {
            return;
        }
        if let Some(write) = self.write {
            if send(write) {
                self.write = None;
                self.next_request_ms =
                    now_ms + self.command.map_or(RELOAD_DELAY_MS, |cmd| cmd.poll_ms);
            }
            return;
        }
        if now_ms < self.next_request_ms {
            return;
        }
        if !self.device {
            if send(TxFrame::ping()) {
                self.next_request_ms = now_ms + 1000;
            }
            return;
        }
        if let Some(command) = self.command {
            if command.status == command_status::ASK_CONFIRM {
                return;
            }
            if self.retries >= READ_RETRIES {
                self.command = None;
                self.error = Some(MenuError::CommandTimeout);
                self.changed();
                return;
            }
            // Chunked command entries continue with parameter reads, rather
            // than restarting the command's response with another QUERY.
            let frame = if self.stream.next_chunk() != 0 {
                TxFrame::param_read(ADDR_MODULE, command.field, self.stream.next_chunk())
            } else {
                TxFrame::param_write(ADDR_MODULE, command.field, &[command_status::QUERY])
            };
            if send(frame) {
                self.retries += 1;
                self.next_request_ms = now_ms + command.poll_ms;
            }
            return;
        }
        if self.loading != 0 {
            if self.retries >= READ_RETRIES {
                self.error = Some(MenuError::ReadFailed);
                self.advance(now_ms);
                if self.loading == 0 {
                    return;
                }
            }
            if send(TxFrame::param_read(
                ADDR_MODULE,
                self.loading,
                self.stream.next_chunk(),
            )) {
                self.retries += 1;
                self.next_request_ms = now_ms + READ_TIMEOUT_MS;
            }
            return;
        }
        if now_ms >= self.next_status_ms && send(TxFrame::elrs_status_request()) {
            self.next_status_ms = now_ms + 1000;
        }
    }
    /// Prepare without committing transport state. The owner calls accepted
    /// immediately after its queue accepts this exact frame, without awaiting.
    pub fn request(&mut self, now_ms: u64) -> Option<TxFrame> {
        let mut frame = None;
        self.poll_send(now_ms, |next| {
            frame = Some(next);
            false
        });
        frame
    }
    pub fn accepted(&mut self, now_ms: u64, frame: TxFrame) {
        self.poll_send(now_ms, |next| next == frame);
    }
    #[cfg(test)]
    pub fn poll(&mut self, now_ms: u64) -> Option<TxFrame> {
        let mut frame = None;
        self.poll_send(now_ms, |next| {
            frame = Some(next);
            true
        });
        frame
    }
    pub fn on_frame(&mut self, frame: &[u8], now_ms: u64) {
        match crsf::decode(frame) {
            Message::DeviceInfo(info) if info.origin == ADDR_MODULE => {
                let changed = !self.device
                    || info.field_count != self.field_count
                    || info.version != self.version;
                let len = info.name.len().min(self.name.len());
                if let (Some(dst), Some(src)) = (self.name.get_mut(..len), info.name.get(..len)) {
                    dst.copy_from_slice(src);
                }
                self.name_len = len as u8;
                self.version = info.version;
                self.is_elrs = info.is_elrs;
                self.field_count = info.field_count;
                self.device = true;
                if changed {
                    self.start_load(now_ms, 0);
                    self.changed();
                }
            }
            Message::ParamEntry {
                origin: ADDR_MODULE,
                field,
                chunks_remaining,
                data,
            } => self.on_entry(field, chunks_remaining, data, now_ms),
            Message::ElrsStatus { flags, message, .. } => {
                let len = message.len().min(self.message.len());
                let changed = flags != self.flags || message.get(..len) != Some(self.message());
                if let (Some(dst), Some(src)) = (self.message.get_mut(..len), message.get(..len)) {
                    dst.copy_from_slice(src);
                }
                self.message_len = len as u8;
                self.flags = flags;
                if changed {
                    self.changed();
                }
            }
            _ => {}
        }
    }
    fn on_entry(&mut self, field: u8, remaining: u8, data: &[u8], now_ms: u64) {
        let expected = self.command.map_or(self.loading, |command| command.field);
        if field == 0 || field != expected {
            return;
        }
        match self.stream.push(remaining, data) {
            Ok(false) => {
                self.retries = 0;
                self.next_request_ms = now_ms;
                return;
            }
            Err(_) => {
                self.stream = FieldStream::new(self.stream.data.target);
                self.error = Some(MenuError::MalformedField);
                self.restarts += 1;
                if self.restarts >= READ_RETRIES {
                    if self.command.is_some() {
                        self.command = None;
                        self.error = Some(MenuError::CommandTimeout);
                    } else {
                        self.advance(now_ms);
                    }
                    self.changed();
                    return;
                }
                self.next_request_ms = now_ms + READ_TIMEOUT_MS;
                self.changed();
                return;
            }
            Ok(true) => {}
        }
        let projected = self.stream.data;
        let Some(parsed) = projected.field() else {
            return;
        };
        if let Some(command) = self.command.as_mut() {
            if let FieldKind::Command {
                status,
                timeout,
                info,
            } = parsed.kind
            {
                self.retries = 0;
                self.restarts = 0;
                command.status = status;
                command.poll_ms = (u64::from(timeout) * 10).max(100);
                command.set_info(info);
                self.stream = FieldStream::new(0);
                if status == command_status::READY {
                    self.command = None;
                    self.start_load(now_ms, 0);
                } else {
                    self.next_request_ms = now_ms + command.poll_ms;
                }
                self.changed();
            } else {
                self.stream = FieldStream::new(0);
                self.error = Some(MenuError::MalformedField);
                self.next_request_ms = now_ms + READ_TIMEOUT_MS;
                self.changed();
            }
            return;
        }
        self.retries = 0;
        if let Some(parent) = self.parents.get_mut(usize::from(field)) {
            *parent = parsed.parent;
        }
        if self.title_loading {
            let len = parsed.name.len().min(self.title.len());
            if let (Some(dst), Some(src)) = (self.title.get_mut(..len), parsed.name.get(..len)) {
                dst.copy_from_slice(src);
            }
            self.title_len = len as u8;
            self.title_loading = false;
            self.loading = 0;
            self.advance(now_ms);
            return;
        }
        let shown = parsed.parent == self.folder && !parsed.hidden;
        if shown
            && (self.detail || (self.matched >= self.offset && self.row_count < PAGE_FIELDS as u8))
        {
            if matches!(parsed.kind, FieldKind::Selection { .. })
                && !self.selection_retry
                && projected.value != projected.target
            {
                self.stream = FieldStream::new(projected.value);
                self.selection_retry = true;
                self.next_request_ms = now_ms;
                return;
            }
            if self.detail {
                if let Some(row) = self.rows.iter_mut().find(|row| row.id == field) {
                    row.data = projected;
                }
                self.detail = false;
                self.loading = 0;
                self.changed();
                return;
            }
            if let Some(row) = self.rows.get_mut(usize::from(self.row_count)) {
                *row = Row {
                    id: field,
                    data: projected,
                };
                self.row_count += 1;
            }
        } else if shown && self.matched >= self.offset && self.row_count == PAGE_FIELDS as u8 {
            self.more = true;
            self.loading = 0;
            self.changed();
            return;
        }
        if shown {
            self.matched += 1;
        }
        self.advance(now_ms);
    }
    fn start_load(&mut self, now_ms: u64, delay_ms: u64) {
        if self.page != MenuPage::Config || self.field_count == 0 {
            return;
        }
        self.rows = [Row::EMPTY; PAGE_FIELDS];
        self.row_count = 0;
        self.matched = 0;
        self.more = false;
        self.detail = false;
        self.selection_retry = false;
        self.retries = 0;
        self.restarts = 0;
        self.title_loading = self.folder != 0;
        self.loading = if self.title_loading { self.folder } else { 1 };
        self.stream = FieldStream::new(0);
        self.next_request_ms = now_ms + delay_ms;
        self.changed();
    }
    fn advance(&mut self, now_ms: u64) {
        self.retries = 0;
        self.restarts = 0;
        self.next_request_ms = now_ms;
        self.selection_retry = false;
        if self.detail {
            self.detail = false;
            self.loading = 0;
        } else if self.title_loading {
            self.title_loading = false;
            self.loading = 1;
        } else if self.loading >= self.field_count {
            self.loading = 0;
        } else {
            self.loading += 1;
        }
        self.stream = FieldStream::new(0);
        self.changed();
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;
    fn frame(kind: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::from([
            crsf::SYNC,
            (payload.len() + 4) as u8,
            kind,
            crsf::ADDR_RADIO,
            ADDR_MODULE,
        ]);
        out.extend_from_slice(payload);
        out.push(crsf::crc8_d5(&out[2..]));
        out
    }
    fn device(fields: u8) -> Vec<u8> {
        let mut data = Vec::from(&b"TX\0ELRS"[..]);
        data.extend_from_slice(&[0, 0, 0, 0, 0, 4, 0, 0, fields, 0]);
        frame(crsf::TYPE_DEVICE_INFO, &data)
    }
    fn entry(id: u8, data: &[u8]) -> Vec<u8> {
        let mut payload = Vec::from([id, 0]);
        payload.extend_from_slice(data);
        frame(crsf::TYPE_PARAM_ENTRY, &payload)
    }
    fn menu(fields: u8) -> ElrsMenu {
        let mut menu = ElrsMenu::new();
        menu.set_page(MenuPage::Config, 0);
        menu.on_frame(&device(fields), 0);
        menu
    }
    #[test]
    fn pages_reach_all_255_fields_with_bounded_ram() {
        let mut menu = menu(255);
        let pages = 255usize.div_ceil(PAGE_FIELDS);
        for page in 0..pages {
            for id in 1..=255u8 {
                if menu.loading == 0 {
                    break;
                }
                menu.poll(0);
                menu.on_frame(&entry(id, b"\0\x0cInfo\0value\0"), 0);
            }
            let ids: Vec<_> = menu.visible(0).map(|(id, _)| id).collect();
            let first = page * PAGE_FIELDS + 1;
            assert_eq!(ids.first().copied(), Some(first as u8));
            assert_eq!(ids.len(), (256 - first).min(PAGE_FIELDS));
            assert_eq!(menu.has_next(), page != pages - 1);
            if menu.has_next() {
                menu.turn_page(true, 0);
            }
        }
        assert!(core::mem::size_of::<ElrsMenu>() < 2560);
        menu.turn_page(false, 0);
        assert_eq!(usize::from(menu.offset), (pages - 2) * PAGE_FIELDS);
    }
    #[test]
    fn rejected_write_and_confirmation_are_retained() {
        let mut menu = menu(1);
        menu.on_frame(&entry(1, b"\0\x0dBind\0\0\x14Ready\0"), 0);
        menu.click(1, 10);
        for _ in 0..20 {
            menu.poll_send(10_000, |_| false);
        }
        assert!(menu.write.is_some());
        assert_eq!(
            menu.poll(10_000).unwrap().as_bytes()[6],
            command_status::CLICK
        );
        menu.on_frame(&entry(1, b"\0\x0dBind\0\x03\x14Sure?\0"), 10_001);
        menu.confirm(10_002);
        menu.poll_send(10_003, |_| false);
        assert_eq!(
            menu.poll(10_004).unwrap().as_bytes()[6],
            command_status::CONFIRMED
        );
    }
    #[test]
    fn missing_command_reply_times_out_and_connection_reset_cancels_edits() {
        let mut menu = menu(1);
        menu.on_frame(&entry(1, b"\0\x0dBind\0\0\x14Ready\0"), 0);
        menu.click(1, 0);
        menu.poll(0);
        for i in 1..=6 {
            menu.poll(i * 200);
        }
        assert!(menu.command().is_none());
        assert_eq!(menu.error, Some(MenuError::CommandTimeout));
        menu.reset_connection(2000);
        assert!(!menu.has_device());
        assert!(menu.write.is_none());
        assert!(menu.visible(0).next().is_none());
    }
    #[test]
    fn selection_fetches_actual_label_then_neighbors_without_losing_wire_indices() {
        let mut menu = menu(1);
        let data = b"\0\x09Rate\0a;;c;d\0\x02\0\x03\0Hz\0";
        menu.on_frame(&entry(1, data), 0);
        assert_eq!(menu.stream.data.target, 2);
        menu.on_frame(&entry(1, data), 1);
        assert_eq!(menu.step_selection(1, 1, 2), Some(3));
        menu.on_frame(&entry(1, data), 3);
        let FieldKind::Selection {
            value,
            label,
            previous,
            next,
            ..
        } = menu.field(1).unwrap().kind
        else {
            panic!()
        };
        assert_eq!(
            (value, label, previous, next),
            (3, &b"d"[..], Some(2), None)
        );
        menu.write_value(1, 3, 4);
        menu.poll_send(4, |_| false);
        assert!(menu.write.is_some());
        assert_eq!(menu.poll(5).unwrap().as_bytes()[6], 3);
    }
    #[test]
    fn malformed_read_is_bounded_and_reported() {
        let mut menu = menu(1);
        for i in 0..5 {
            menu.poll(i * 1000);
            menu.on_frame(&entry(1, b"\0\x09bad\0"), i * 1000);
        }
        menu.poll(6000);
        assert_eq!(menu.loading, 0);
        assert!(menu.error.is_some());
    }

    #[test]
    fn folder_navigation_keeps_parents_without_retaining_the_tree() {
        let mut menu = menu(4);
        let entries: [&[u8]; 4] = [
            b"\0\x0bOuter\0",
            b"\x01\x0bInner\0",
            b"\x02\x0cValue\0yes\0",
            b"\0\x8cHidden\0no\0",
        ];
        fn load(menu: &mut ElrsMenu, entries: &[&[u8]]) {
            while menu.loading != 0 {
                let id = menu.loading;
                menu.poll(0);
                menu.on_frame(&entry(id, entries[usize::from(id) - 1]), 0);
            }
        }
        load(&mut menu, &entries);
        assert_eq!(menu.visible(0).map(|(id, _)| id).collect::<Vec<_>>(), [1]);
        menu.open_folder(1, 0);
        load(&mut menu, &entries);
        assert_eq!(menu.folder_name(), b"Outer");
        assert_eq!(menu.visible(1).map(|(id, _)| id).collect::<Vec<_>>(), [2]);
        menu.open_folder(2, 0);
        load(&mut menu, &entries);
        assert_eq!(menu.parent(2), 1);
        assert_eq!(menu.visible(2).map(|(id, _)| id).collect::<Vec<_>>(), [3]);
        menu.open_folder(menu.parent(2), 0);
        load(&mut menu, &entries);
        assert_eq!(menu.folder_name(), b"Outer");
    }

    #[test]
    fn prepare_and_accept_do_not_consume_a_busy_one_shot_write() {
        let mut menu = menu(1);
        menu.on_frame(&entry(1, b"\0\x0dBind\0\0\x14Ready\0"), 0);
        menu.click(1, 0);
        let frame = menu.request(0).unwrap();
        assert_eq!(menu.request(10_000), Some(frame));
        menu.accepted(10_000, TxFrame::ping());
        assert_eq!(menu.request(10_000), Some(frame));
        menu.accepted(10_000, frame);
        assert!(menu.request(10_001).is_none());
    }

    #[test]
    fn zero_parameter_device_is_still_a_discovered_device() {
        let mut menu = menu(0);
        assert!(menu.has_device());
        assert_eq!(menu.loading(), None);
        assert_eq!(menu.poll(0).unwrap(), TxFrame::elrs_status_request());
    }
    /// Writes the ELRS status, settings list and a command dialog to
    /// `$SUPREN_UI_DUMP`:
    /// `SUPREN_UI_DUMP=/some/dir cargo test -p supren-core dump_elrs -- --ignored`
    #[test]
    #[ignore = "writes images; run by hand"]
    fn dump_elrs() {
        use crate::crsf::{ArmState, LinkState};
        use crate::ui::pages::{common, elrs, widgets};
        let mut cache = common::GlyphCache::new();
        common::warm_glyph_cache(&mut cache);
        // A realistic root folder: 13 entries, so one spills to page two, with
        // the long names/values that used to overlap.
        let rows: [(&[u8], &[u8]); 13] = [
            (b"Packet Rate", b"333Hz Full(-105dBm)"),
            (b"Telem Ratio", b"Std (1:64)"),
            (b"Switch Mode", b"Wide Hybrid"),
            (b"Model Match", b"Off"),
            (b"TX Power", b"100mW Dynamic"),
            (b"VTX Administrator", b"Off"),
            (b"WiFi Connectivity", b"Off"),
            (b"Antenna Mode", b"Diversity"),
            (b"Link Mode", b"Normal"),
            (b"Bad/Good", b"0/250"),
            (b"Version", b"3.4.3 ISM2G4"),
            (b"Other Devices", b"0"),
            (b"Extra Field", b"x"),
        ];
        let mut menu = menu(rows.len() as u8);
        for (i, (name, value)) in rows.iter().enumerate() {
            let mut data = Vec::from(b"\0\x0c" as &[u8]);
            data.extend_from_slice(name);
            data.push(0);
            data.extend_from_slice(value);
            data.push(0);
            menu.poll(0);
            menu.on_frame(&entry(i as u8 + 1, &data), 0);
        }
        let connected = LinkState {
            module_alive: true,
            connected: true,
            lq: 98,
            rssi: 62,
            rate_hz: 500,
            baud: 420000,
            ..LinkState::default()
        };
        let armed = LinkState {
            arm: ArmState::Armed,
            lq: 64,
            rssi: 94,
            ..connected
        };
        let no_module = LinkState {
            baud: 420000,
            ..LinkState::default()
        };
        for (name, link, selected) in [
            ("elrs-status", &connected, elrs::STATUS_SETTINGS),
            ("elrs-status-back", &connected, elrs::STATUS_BACK),
            ("elrs-armed", &armed, elrs::STATUS_SETTINGS),
            ("elrs-nomodule", &no_module, elrs::STATUS_SETTINGS),
        ] {
            widgets::dump_page(name, |strip, y0| {
                elrs::render_status(strip, &mut cache, &menu, link, selected, y0, 32);
            });
        }
        // Focus on the long Packet Rate row, then on a short one.
        for (name, selected) in [("elrs-config", 0), ("elrs-config-short", 3)] {
            widgets::dump_page(name, |strip, y0| {
                elrs::render_config(
                    strip,
                    &mut cache,
                    &menu,
                    &connected,
                    (0, None),
                    selected,
                    (y0, 32),
                );
            });
        }
    }
}
