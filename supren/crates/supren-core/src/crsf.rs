/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! CRSF framing for an ExpressLRS transmitter on a full-duplex UART.
//!
//! Hardware independent: frame builders, a byte-stream parser, message
//! decoding, the module timing-sync period rule, and parameter-entry parsing.
//! Wire format and behavior follow ExpressLRS source (ground truth for what the
//! module accepts); see `docs/elrs-repo-review.md`.

use crate::settings::{ARM_CHANNEL, ChannelSource, MAPPED_CHANNELS, StickMode};

pub const SYNC: u8 = 0xC8;
pub const ADDR_BROADCAST: u8 = 0x00;
pub const ADDR_RADIO: u8 = 0xEA;
pub const ADDR_MODULE: u8 = 0xEE;

pub const TYPE_LINK_STATS: u8 = 0x14;
pub const TYPE_CHANNELS: u8 = 0x16;
pub const TYPE_PING: u8 = 0x28;
pub const TYPE_DEVICE_INFO: u8 = 0x29;
pub const TYPE_PARAM_ENTRY: u8 = 0x2B;
pub const TYPE_PARAM_READ: u8 = 0x2C;
pub const TYPE_PARAM_WRITE: u8 = 0x2D;
pub const TYPE_ELRS_STATUS: u8 = 0x2E;
pub const TYPE_COMMAND: u8 = 0x32;
pub const TYPE_RADIO: u8 = 0x3A;

const SUBCMD_CRSF: u8 = 0x10;
const SUBCMD_BIND: u8 = 0x01;
const SUBCMD_MODEL_SELECT: u8 = 0x05;
const SUBCMD_TIMING: u8 = 0x10;

/// Largest frame on the wire: sync + len + 62.
pub const MAX_FRAME: usize = 64;
/// Bounded control-frame storage, independent of backend FIFO/DMA capacity.
pub const MAX_TX_FRAME: usize = 32;

/// Channel values: 172..1811 is 988..2012 µs (±100 %), 992 is center.
pub const CHANNEL_MIN: u16 = 172;
pub const CHANNEL_MID: u16 = 992;
pub const CHANNEL_MAX: u16 = 1811;
pub const CHANNEL_COUNT: usize = 16;

/// Channels-frame status byte: arm from CH5. ELRS 4 then arms from CH5;
/// ELRS 3 ignores the byte and always arms from CH5. One path for both,
/// as EdgeTX does for pre-4 modules.
pub const STATUS_ARM_ON_CH5: u8 = 1 << 1;

/// Switch positions packed 2 bits per slot: slots 0-3 two-position switches,
/// 4-7 three-position (`ChannelSource::switch_slot`).
pub const SWITCH_SLOTS: usize = 8;
pub const SWITCH_ABSENT: u8 = 0;
pub const SWITCH_LOW: u8 = 1;
pub const SWITCH_MIDDLE: u8 = 2;
pub const SWITCH_HIGH: u8 = 3;

/// Channels frame length: sync + len + type + 22 packed + status + crc.
pub const CHANNELS_FRAME_LEN: usize = 27;

/// Module-reported packet period bounds (EdgeTX mixer scheduler limits).
pub const MIN_PERIOD_US: u32 = 850;
pub const MAX_PERIOD_US: u32 = 50_000;

#[inline(always)]
fn crc8(poly: u8, bytes: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &byte in bytes {
        crc ^= byte;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 {
                (crc << 1) ^ poly
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// Frame CRC, polynomial 0xD5, over type..payload.
#[inline(always)]
pub fn crc8_d5(bytes: &[u8]) -> u8 {
    crc8(0xD5, bytes)
}

/// Inner CRC of command frames, polynomial 0xBA.
#[inline(always)]
pub fn crc8_ba(bytes: &[u8]) -> u8 {
    crc8(0xBA, bytes)
}

/// HID-scale axis (±32767) to CRSF channel value, rounded.
#[inline(always)]
pub fn channel_from_axis(axis: i16) -> u16 {
    let scaled = i32::from(axis) * 819;
    let rounded = if scaled >= 0 {
        scaled + 16383
    } else {
        scaled - 16383
    } / 32767;
    (i32::from(CHANNEL_MID) + rounded).clamp(i32::from(CHANNEL_MIN), i32::from(CHANNEL_MAX)) as u16
}

/// Stick channel values in `ChannelSource::axis` order: roll, pitch,
/// throttle, yaw. `axes` as `StickMode::sticks`: `[left x, left y, right x,
/// right y]`. Throttle stays bipolar so stick bottom is channel minimum.
#[inline(always)]
pub fn stick_channels(mode: StickMode, axes: [i16; 4]) -> [u16; 4] {
    let [lx, ly, rx, ry] = axes;
    let (throttle, pitch) = match mode {
        StickMode::Mode1 | StickMode::Mode3 => (ry, ly),
        StickMode::Mode2 | StickMode::Mode4 => (ly, ry),
    };
    let (yaw, roll) = match mode {
        StickMode::Mode1 | StickMode::Mode2 => (lx, rx),
        StickMode::Mode3 | StickMode::Mode4 => (rx, lx),
    };
    [
        channel_from_axis(roll),
        channel_from_axis(pitch),
        channel_from_axis(throttle),
        channel_from_axis(yaw),
    ]
}

#[inline(always)]
pub fn switch_code(switches: u32, slot: usize) -> u8 {
    (switches >> (slot * 2)) as u8 & 3
}

/// The channels frame: each channel from its source in `map`; CH5 is arm.
/// Unassigned channels and absent switches are centered.
#[inline(always)]
pub fn map_channels(
    map: &[ChannelSource; MAPPED_CHANNELS],
    sticks: [u16; 4],
    armed: bool,
    switches: u32,
) -> [u16; CHANNEL_COUNT] {
    let mut channels = [CHANNEL_MID; CHANNEL_COUNT];
    for (index, (channel, source)) in channels.iter_mut().zip(map).enumerate() {
        *channel = if index == ARM_CHANNEL {
            if armed { CHANNEL_MAX } else { CHANNEL_MIN }
        } else if let Some(axis) = source.axis() {
            sticks.get(axis).copied().unwrap_or(CHANNEL_MID)
        } else if let Some(slot) = source.switch_slot() {
            match switch_code(switches, slot) {
                SWITCH_LOW => CHANNEL_MIN,
                SWITCH_HIGH => CHANNEL_MAX,
                _ => CHANNEL_MID,
            }
        } else {
            CHANNEL_MID
        };
    }
    channels
}

/// `map` packed 4 bits per channel, CH1 lowest, for the send interrupt.
#[inline(always)]
pub fn pack_map(map: &[ChannelSource; MAPPED_CHANNELS]) -> u64 {
    map.iter().enumerate().fold(0, |packed, (index, &source)| {
        packed | u64::from(source as u8 & 0xf) << (index * 4)
    })
}

#[inline(always)]
pub fn unpack_map(packed: u64) -> [ChannelSource; MAPPED_CHANNELS] {
    let mut map = [ChannelSource::None; MAPPED_CHANNELS];
    for (index, source) in map.iter_mut().enumerate() {
        *source = ChannelSource::from_u8((packed >> (index * 4)) as u8 & 0xf);
    }
    map
}

impl ChannelSource {
    /// Arm switch position; `None` when not a switch or not fitted.
    pub fn is_on(self, switches: u32) -> Option<bool> {
        match switch_code(switches, self.switch_slot()?) {
            SWITCH_ABSENT => None,
            code => Some(code == SWITCH_HIGH),
        }
    }
}

/// Throttle at or below 5 % may arm.
pub const ARM_THROTTLE_MAX: u16 = CHANNEL_MIN + (CHANNEL_MAX - CHANNEL_MIN) / 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArmState {
    #[default]
    Disarmed,
    Armed,
    /// No arm switch set, or it is not fitted.
    NoSwitch,
    /// Switch on but not armed: lower throttle and flip it again.
    Blocked,
}

/// Arms only on the switch's off→on flip with throttle low. A switch already
/// on (at boot, after a fault, or flipped with throttle up) needs a fresh flip.
pub struct Arming {
    was_on: bool,
    armed: bool,
}

impl Default for Arming {
    fn default() -> Self {
        Self::new()
    }
}

impl Arming {
    pub const fn new() -> Self {
        Self {
            was_on: true,
            armed: false,
        }
    }

    /// Connection/profile/input failure requires a new off-to-on edge.
    pub fn inhibit(&mut self) {
        self.armed = false;
        self.was_on = true;
    }

    /// `still_armed` false: the send path force-disarmed (stick fault).
    pub fn update(
        &mut self,
        switch_on: Option<bool>,
        throttle: u16,
        still_armed: bool,
    ) -> ArmState {
        let Some(on) = switch_on else {
            self.armed = false;
            self.was_on = true;
            return ArmState::NoSwitch;
        };
        if !on {
            self.armed = false;
        } else if !self.was_on {
            self.armed = throttle <= ARM_THROTTLE_MAX;
        } else if !still_armed {
            self.armed = false;
        }
        self.was_on = on;
        match (self.armed, on) {
            (true, _) => ArmState::Armed,
            (false, true) => ArmState::Blocked,
            (false, false) => ArmState::Disarmed,
        }
    }

    pub fn armed(&self) -> bool {
        self.armed
    }
}

/// Link snapshot for the UI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LinkState {
    pub session: u32,
    pub ready: bool,
    /// Module answered within the last 500 ms.
    pub module_alive: bool,
    /// Receiver link up: recent link stats with nonzero LQ.
    pub connected: bool,
    pub lq: u8,
    /// Uplink RSSI magnitude, dBm (shown negative).
    pub rssi: u8,
    /// Module packet rate; 0 until it reports timing.
    pub rate_hz: u16,
    pub baud: u32,
    pub arm: ArmState,
}

/// 16 × 11-bit channels, LSB first, into a complete 27-byte channels frame
/// with the ELRS ≥ 4 status byte.
#[inline(always)]
pub fn encode_channels(channels: &[u16; CHANNEL_COUNT], status: u8) -> [u8; CHANNELS_FRAME_LEN] {
    let mut frame = [0u8; CHANNELS_FRAME_LEN];
    frame[0] = ADDR_MODULE;
    frame[1] = 25;
    frame[2] = TYPE_CHANNELS;
    let mut bits = 0u32;
    let mut available = 0u32;
    let mut out = 3;
    for &channel in channels {
        bits |= u32::from(channel & 0x7FF) << available;
        available += 11;
        while available >= 8 {
            // 16 × 11 bits = 22 bytes exactly; `get_mut` keeps the send
            // interrupt free of a bounds-check panic path.
            if let Some(byte) = frame.get_mut(out) {
                *byte = bits as u8;
            }
            out += 1;
            bits >>= 8;
            available -= 8;
        }
    }
    frame[25] = status;
    frame[26] = crc8_d5(&frame[2..26]);
    frame
}

/// Small outgoing frame. Always ≤ `MAX_TX_FRAME` bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TxFrame {
    bytes: [u8; MAX_TX_FRAME],
    len: u8,
}

impl TxFrame {
    #[inline(always)]
    pub fn as_bytes(&self) -> &[u8] {
        // SAFETY: the only constructor, extended(), caps the complete frame
        // at bytes.len(). Both fields are private and never mutated afterward.
        unsafe { core::slice::from_raw_parts(self.bytes.as_ptr(), usize::from(self.len)) }
    }

    /// Extended-header frame: sync, len, type, dest, origin, payload, crc.
    /// Command frames get the inner 0xBA CRC appended to the payload.
    fn extended(frame_type: u8, dest: u8, payload: &[u8], command: bool) -> Self {
        let mut bytes = [0u8; MAX_TX_FRAME];
        let inner = usize::from(command);
        // type + dest + origin + payload + inner crc + crc
        let len = (4 + payload.len() + inner).min(MAX_TX_FRAME - 2);
        let payload = &payload[..len - 4 - inner];
        bytes[0] = SYNC;
        bytes[1] = len as u8;
        bytes[2] = frame_type;
        bytes[3] = dest;
        bytes[4] = ADDR_RADIO;
        bytes[5..5 + payload.len()].copy_from_slice(payload);
        let mut end = 5 + payload.len();
        if command {
            bytes[end] = crc8_ba(&bytes[2..end]);
            end += 1;
        }
        bytes[end] = crc8_d5(&bytes[2..end]);
        Self {
            bytes,
            len: (end + 1) as u8,
        }
    }

    pub fn ping() -> Self {
        Self::extended(TYPE_PING, ADDR_BROADCAST, &[], false)
    }

    pub fn model_id(id: u8) -> Self {
        Self::extended(
            TYPE_COMMAND,
            ADDR_MODULE,
            &[SUBCMD_CRSF, SUBCMD_MODEL_SELECT, id],
            true,
        )
    }

    pub fn bind() -> Self {
        Self::extended(TYPE_COMMAND, ADDR_MODULE, &[SUBCMD_CRSF, SUBCMD_BIND], true)
    }

    pub fn param_read(device: u8, field: u8, chunk: u8) -> Self {
        Self::extended(TYPE_PARAM_READ, device, &[field, chunk], false)
    }

    /// `value` big-endian, sized by the field type (1, 2 or 4 bytes; command
    /// status is one byte).
    pub fn param_write(device: u8, field: u8, value: &[u8]) -> Self {
        let mut payload = [0u8; 5];
        let value = &value[..value.len().min(4)];
        payload[0] = field;
        payload[1..1 + value.len()].copy_from_slice(value);
        Self::extended(TYPE_PARAM_WRITE, device, &payload[..1 + value.len()], false)
    }

    /// ELRS link status request: write to field 0, answered by `0x2E`.
    pub fn elrs_status_request() -> Self {
        Self::param_write(ADDR_MODULE, 0, &[0])
    }
}

/// Byte-stream frame parser. Bad header, length or CRC advances one byte and
/// retries (EdgeTX rule): a dropped byte loses one frame, not the next too.
pub struct Parser {
    buf: [u8; MAX_FRAME],
    len: usize,
    pub crc_errors: u32,
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}

impl Parser {
    pub const fn new() -> Self {
        Self {
            buf: [0; MAX_FRAME],
            len: 0,
            crc_errors: 0,
        }
    }

    /// Feeds bytes; calls `on_frame` with each complete, CRC-valid frame
    /// (sync byte through CRC).
    pub fn feed(&mut self, bytes: &[u8], mut on_frame: impl FnMut(&[u8])) {
        for &byte in bytes {
            if self.len == MAX_FRAME {
                self.drop_front(1);
            }
            self.buf[self.len] = byte;
            self.len += 1;
            self.process(&mut on_frame);
        }
    }

    fn process(&mut self, on_frame: &mut impl FnMut(&[u8])) {
        while self.len >= 2 {
            let header_ok = self.buf[0] == SYNC || self.buf[0] == ADDR_RADIO;
            let declared = usize::from(self.buf[1]);
            if !header_ok || !(2..=MAX_FRAME - 2).contains(&declared) {
                self.drop_front(1);
                continue;
            }
            let total = declared + 2;
            if self.len < total {
                return;
            }
            if crc8_d5(&self.buf[2..total - 1]) == self.buf[total - 1] {
                on_frame(&self.buf[..total]);
                self.drop_front(total);
            } else {
                self.crc_errors = self.crc_errors.wrapping_add(1);
                self.drop_front(1);
            }
        }
    }

    fn drop_front(&mut self, count: usize) {
        self.buf.copy_within(count..self.len, 0);
        self.len -= count;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LinkStats {
    /// Uplink RSSI, dBm magnitude (receiver antennas 1 and 2).
    pub uplink_rssi: [u8; 2],
    pub uplink_lq: u8,
    pub uplink_snr: i8,
    pub antenna: u8,
    pub rf_mode: u8,
    /// Transmit power enum index.
    pub tx_power: u8,
    pub downlink_rssi: u8,
    pub downlink_lq: u8,
    pub downlink_snr: i8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceInfo<'a> {
    pub origin: u8,
    pub name: &'a [u8],
    /// Serial number reads "ELRS".
    pub is_elrs: bool,
    /// Software version (major, minor, revision).
    pub version: (u8, u8, u8),
    pub field_count: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message<'a> {
    /// Module timing sync, both in µs. `offset_us` > 0 means our frames land
    /// early; lengthen next period by it.
    Timing {
        period_us: u32,
        offset_us: i32,
    },
    LinkStats(LinkStats),
    DeviceInfo(DeviceInfo<'a>),
    /// One chunk of a parameter entry; `data` follows `field, chunks_remaining`.
    ParamEntry {
        origin: u8,
        field: u8,
        chunks_remaining: u8,
        data: &'a [u8],
    },
    ElrsStatus {
        bad: u8,
        good: u16,
        flags: u8,
        message: &'a [u8],
    },
    Other(u8),
}

fn be_u32(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(..4)?.try_into().ok()?))
}

fn c_str(bytes: &[u8]) -> (&[u8], &[u8]) {
    match bytes.iter().position(|&b| b == 0) {
        Some(end) => (&bytes[..end], &bytes[end + 1..]),
        None => (bytes, &[]),
    }
}

/// Decodes a CRC-valid frame from `Parser`. Malformed known types decode as
/// `Other`.
pub fn decode(frame: &[u8]) -> Message<'_> {
    let frame_type = frame.get(2).copied().unwrap_or(0);
    let payload = frame.get(3..frame.len().saturating_sub(1)).unwrap_or(&[]);
    decode_payload(frame_type, payload).unwrap_or(Message::Other(frame_type))
}

fn decode_payload(frame_type: u8, payload: &[u8]) -> Option<Message<'_>> {
    match frame_type {
        TYPE_LINK_STATS => {
            let p = payload.get(..10)?;
            Some(Message::LinkStats(LinkStats {
                uplink_rssi: [p[0], p[1]],
                uplink_lq: p[2],
                uplink_snr: p[3] as i8,
                antenna: p[4],
                rf_mode: p[5],
                tx_power: p[6],
                downlink_rssi: p[7],
                downlink_lq: p[8],
                downlink_snr: p[9] as i8,
            }))
        }
        TYPE_RADIO => {
            // dest, origin, subtype, rate, offset; units 0.1 µs.
            if *payload.get(2)? != SUBCMD_TIMING {
                return None;
            }
            let rate = be_u32(payload.get(3..)?)?;
            let offset = be_u32(payload.get(7..)?)? as i32;
            Some(Message::Timing {
                period_us: rate / 10,
                offset_us: offset / 10,
            })
        }
        TYPE_DEVICE_INFO => {
            let origin = *payload.get(1)?;
            let (name, rest) = c_str(payload.get(2..)?);
            let serial = be_u32(rest)?;
            let version = be_u32(rest.get(8..)?)?;
            Some(Message::DeviceInfo(DeviceInfo {
                origin,
                name,
                is_elrs: serial == u32::from_be_bytes(*b"ELRS"),
                version: ((version >> 16) as u8, (version >> 8) as u8, version as u8),
                field_count: *rest.get(12)?,
            }))
        }
        TYPE_PARAM_ENTRY => Some(Message::ParamEntry {
            origin: *payload.get(1)?,
            field: *payload.get(2)?,
            chunks_remaining: *payload.get(3)?,
            data: payload.get(4..)?,
        }),
        TYPE_ELRS_STATUS => {
            let p = payload.get(2..)?;
            Some(Message::ElrsStatus {
                bad: *p.first()?,
                good: u16::from_be_bytes([*p.get(1)?, *p.get(2)?]),
                flags: *p.get(3)?,
                message: c_str(p.get(4..)?).0,
            })
        }
        _ => None,
    }
}

/// EdgeTX sync rule: next period = module period + pending lag, applied once,
/// clamped. Returns (period, lag still pending after clamping).
#[inline(always)]
pub fn next_period(period_us: u32, lag_us: i32) -> (u32, i32) {
    let adjusted = (period_us as i64 + i64::from(lag_us))
        .clamp(i64::from(MIN_PERIOD_US), i64::from(MAX_PERIOD_US)) as u32;
    (
        adjusted,
        lag_us - (adjusted as i64 - period_us as i64) as i32,
    )
}

/// Send period before the module reports its rate: 1 kHz, or slower when the
/// baud cannot carry a channels frame in half the period.
pub fn default_period_us(baud: u32) -> u32 {
    let frame_us = (CHANNELS_FRAME_LEN as u32 * 10 * 1_000_000).div_ceil(baud.max(1));
    (frame_us * 2).max(1000)
}

/// Collects chunked parameter entries for one field.
pub struct ParamAssembler {
    buf: [u8; 512],
    len: usize,
    field: u8,
    chunk: u8,
    expect_remaining: Option<u8>,
}

impl Default for ParamAssembler {
    fn default() -> Self {
        Self::new()
    }
}

impl ParamAssembler {
    pub const fn new() -> Self {
        Self {
            buf: [0; 512],
            len: 0,
            field: 0,
            chunk: 0,
            expect_remaining: None,
        }
    }

    pub fn start(&mut self, field: u8) {
        self.field = field;
        self.len = 0;
        self.chunk = 0;
        self.expect_remaining = None;
    }

    /// Adds one chunk. `Some(data)` when the entry is complete. A chunk for
    /// another field, out of order, or overflowing restarts collection.
    pub fn push(&mut self, field: u8, chunks_remaining: u8, data: &[u8]) -> Option<&[u8]> {
        let in_order = self
            .expect_remaining
            .is_none_or(|expect| expect == chunks_remaining);
        let Some(dst) = self.buf.get_mut(self.len..self.len + data.len()) else {
            self.start(self.field);
            return None;
        };
        if field != self.field || !in_order {
            self.start(self.field);
            return None;
        }
        dst.copy_from_slice(data);
        self.len += data.len();
        if chunks_remaining == 0 {
            let len = self.len;
            self.start(field);
            self.buf.get(..len)
        } else {
            self.chunk += 1;
            self.expect_remaining = Some(chunks_remaining - 1);
            None
        }
    }

    /// Next chunk index to request.
    pub fn next_chunk(&self) -> u8 {
        self.chunk
    }
}

/// Command field status (write it, read it back).
pub mod command_status {
    pub const READY: u8 = 0;
    pub const CLICK: u8 = 1;
    pub const EXECUTING: u8 = 2;
    pub const ASK_CONFIRM: u8 = 3;
    pub const CONFIRMED: u8 = 4;
    pub const CANCEL: u8 = 5;
    pub const QUERY: u8 = 6;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind<'a> {
    /// U8/I8/U16/I16: `size` bytes, sign-extended into i32.
    Int {
        value: i32,
        min: i32,
        max: i32,
        size: u8,
        signed: bool,
        unit: &'a [u8],
    },
    /// Fixed point: value / 10^precision.
    Float {
        value: i32,
        min: i32,
        max: i32,
        precision: u8,
        step: u32,
        unit: &'a [u8],
    },
    /// `options` is `;`-separated.
    Select {
        options: &'a [u8],
        value: u8,
        unit: &'a [u8],
    },
    /// A streaming menu retains one label and its nearest nonempty neighbors;
    /// wire indices remain intact even when the full option list is huge.
    Selection {
        label: &'a [u8],
        value: u8,
        previous: Option<u8>,
        next: Option<u8>,
        unit: &'a [u8],
    },
    Text {
        value: &'a [u8],
    },
    Folder,
    Info {
        value: &'a [u8],
    },
    /// `timeout` in 10 ms units.
    Command {
        status: u8,
        timeout: u8,
        info: &'a [u8],
    },
    Unknown(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field<'a> {
    /// 0 = root.
    pub parent: u8,
    pub hidden: bool,
    pub name: &'a [u8],
    pub kind: FieldKind<'a>,
}

fn be_int(bytes: &[u8], size: usize, signed: bool) -> Option<i32> {
    let bytes = bytes.get(..size)?;
    let mut value = 0u32;
    for &byte in bytes {
        value = value << 8 | u32::from(byte);
    }
    let shift = 32 - 8 * size as u32;
    Some(if signed {
        ((value << shift) as i32) >> shift
    } else {
        value as i32
    })
}

/// Parses a complete parameter entry (all chunks, after field/chunk header).
pub fn parse_field(data: &[u8]) -> Option<Field<'_>> {
    let parent = *data.first()?;
    let type_byte = *data.get(1)?;
    let (name, rest) = c_str(data.get(2..)?);
    let kind = match type_byte & 0x7F {
        type_id @ 0..=3 => {
            let size = usize::from(type_id / 2) + 1;
            let signed = type_id % 2 == 1;
            FieldKind::Int {
                value: be_int(rest, size, signed)?,
                min: be_int(rest.get(size..)?, size, signed)?,
                max: be_int(rest.get(2 * size..)?, size, signed)?,
                size: size as u8,
                signed,
                unit: c_str(rest.get(4 * size..)?).0,
            }
        }
        8 => FieldKind::Float {
            value: be_int(rest, 4, true)?,
            min: be_int(rest.get(4..)?, 4, true)?,
            max: be_int(rest.get(8..)?, 4, true)?,
            precision: *rest.get(16)?,
            step: be_int(rest.get(17..)?, 4, false)? as u32,
            unit: c_str(rest.get(21..)?).0,
        },
        9 => {
            let (options, rest) = c_str(rest);
            FieldKind::Select {
                options,
                value: *rest.first()?,
                unit: c_str(rest.get(4..).unwrap_or(&[])).0,
            }
        }
        10 => FieldKind::Text {
            value: c_str(rest).0,
        },
        11 => FieldKind::Folder,
        12 => FieldKind::Info {
            value: c_str(rest).0,
        },
        13 => FieldKind::Command {
            status: *rest.first()?,
            timeout: *rest.get(1)?,
            info: c_str(rest.get(2..)?).0,
        },
        other => FieldKind::Unknown(other),
    };
    Some(Field {
        parent,
        hidden: type_byte & 0x80 != 0,
        name,
        kind,
    })
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec;
    use std::vec::Vec;

    fn frames(bytes: &[u8]) -> (Vec<Vec<u8>>, u32) {
        let mut parser = Parser::new();
        let mut out = Vec::new();
        parser.feed(bytes, |frame| out.push(frame.to_vec()));
        (out, parser.crc_errors)
    }

    #[test]
    fn crc_matches_crsf_reference() {
        // Table from CRSF spec / ESP32 TX: crc8tab[1] = 0xD5.
        assert_eq!(crc8_d5(&[1]), 0xD5);
        // CRC-8/DVB-S2 check value.
        assert_eq!(crc8_d5(b"123456789"), 0xBC);
    }

    #[test]
    fn axis_scaling_hits_endpoints() {
        assert_eq!(channel_from_axis(0), CHANNEL_MID);
        assert_eq!(channel_from_axis(32767), CHANNEL_MAX);
        assert_eq!(channel_from_axis(-32767), 173);
        assert_eq!(channel_from_axis(-32768), 173);
        assert_eq!(channel_from_axis(16384), 992 + 410);
    }

    #[test]
    fn channels_frame_packs_lsb_first_like_elrs_unpacker() {
        let mut channels = [0u16; CHANNEL_COUNT];
        for (index, channel) in channels.iter_mut().enumerate() {
            *channel = (index as u16 * 113 + 172) & 0x7FF;
        }
        let frame = encode_channels(&channels, STATUS_ARM_ON_CH5);
        assert_eq!(&frame[..3], &[ADDR_MODULE, 25, TYPE_CHANNELS]);
        assert_eq!(frame[25], STATUS_ARM_ON_CH5);
        assert_eq!(frame[26], crc8_d5(&frame[2..26]));
        // ELRS RcPacketToChannelsData unpacker.
        let payload = &frame[3..25];
        let (mut merged, mut value, mut read) = (0u32, 0u32, 0usize);
        for &expected in &channels {
            while merged < 11 {
                value |= u32::from(payload[read]) << merged;
                read += 1;
                merged += 8;
            }
            assert_eq!(value & 0x7FF, u32::from(expected));
            value >>= 11;
            merged -= 11;
        }
        let (parsed, errors) = frames(&{
            let mut wire = frame.to_vec();
            wire[0] = SYNC;
            wire
        });
        assert_eq!((parsed.len(), errors), (1, 0));
    }

    #[test]
    fn mode2_sticks_are_aetr() {
        let sticks = stick_channels(StickMode::Mode2, [-32767, 32767, 32767, 0]);
        assert_eq!(sticks, [CHANNEL_MAX, CHANNEL_MID, CHANNEL_MAX, 173]);
    }

    fn default_map() -> [ChannelSource; MAPPED_CHANNELS] {
        crate::settings::Profile::const_default().channels.sources()
    }

    #[test]
    fn default_map_keeps_the_fixed_layout() {
        let sticks = [200, 300, 400, 500];
        // two-pos 1 high, two-pos 2 low, three-pos 1 middle, rest absent.
        let switches = SWITCH_HIGH as u32 | (SWITCH_LOW as u32) << 2 | (SWITCH_MIDDLE as u32) << 8;
        let channels = map_channels(&default_map(), sticks, true, switches);
        assert_eq!(&channels[..4], &sticks);
        assert_eq!(channels[4], CHANNEL_MAX);
        assert_eq!(&channels[5..8], &[CHANNEL_MAX, CHANNEL_MIN, CHANNEL_MID]);
        assert!(channels[8..].iter().all(|&c| c == CHANNEL_MID));
        let channels = map_channels(&default_map(), sticks, false, switches);
        assert_eq!(channels[4], CHANNEL_MIN);
    }

    #[test]
    fn remapped_channels_follow_their_sources_and_ch5_stays_arm() {
        let mut map = [ChannelSource::None; MAPPED_CHANNELS];
        map[0] = ChannelSource::Throttle;
        map[2] = ChannelSource::Roll;
        map[4] = ChannelSource::Yaw; // not a switch: CH5 is still arm
        map[15] = ChannelSource::TwoPos2;
        let channels = map_channels(&map, [200, 300, 400, 500], false, (SWITCH_HIGH as u32) << 2);
        assert_eq!(channels[0], 400);
        assert_eq!(channels[1], CHANNEL_MID);
        assert_eq!(channels[2], 200);
        assert_eq!(channels[4], CHANNEL_MIN);
        assert_eq!(channels[15], CHANNEL_MAX);
        assert_eq!(unpack_map(pack_map(&map)), map);
        assert_eq!(unpack_map(pack_map(&default_map())), default_map());
    }

    #[test]
    fn arm_switch_reads_its_slot() {
        let switches = SWITCH_HIGH as u32 | (SWITCH_LOW as u32) << 2 | (SWITCH_MIDDLE as u32) << 8;
        assert_eq!(ChannelSource::TwoPos1.is_on(switches), Some(true));
        assert_eq!(ChannelSource::TwoPos2.is_on(switches), Some(false));
        assert_eq!(ChannelSource::ThreePos1.is_on(switches), Some(false));
        assert_eq!(ChannelSource::TwoPos3.is_on(switches), None);
        assert_eq!(ChannelSource::None.is_on(switches), None);
        assert_eq!(ChannelSource::Roll.is_on(switches), None);
    }

    #[test]
    fn arming_needs_fresh_flip_with_throttle_low() {
        let low = CHANNEL_MIN;
        let high = CHANNEL_MAX;
        let mut arming = Arming::new();
        // Switch already on at boot: blocked until flipped.
        assert_eq!(arming.update(Some(true), low, false), ArmState::Blocked);
        assert_eq!(arming.update(Some(false), low, false), ArmState::Disarmed);
        // Flip with throttle up: blocked, and lowering throttle alone is not enough.
        assert_eq!(arming.update(Some(true), high, false), ArmState::Blocked);
        assert_eq!(arming.update(Some(true), low, false), ArmState::Blocked);
        assert_eq!(arming.update(Some(false), low, false), ArmState::Disarmed);
        assert_eq!(arming.update(Some(true), low, false), ArmState::Armed);
        // Throttle up while armed stays armed.
        assert_eq!(arming.update(Some(true), high, true), ArmState::Armed);
        // Fault force-disarm sticks until a fresh flip.
        assert_eq!(arming.update(Some(true), low, false), ArmState::Blocked);
        assert_eq!(arming.update(Some(true), low, false), ArmState::Blocked);
        assert_eq!(arming.update(None, low, false), ArmState::NoSwitch);
        assert!(!arming.armed());
    }

    #[test]
    fn model_id_frame_matches_edgetx() {
        let frame = TxFrame::model_id(7);
        let b = frame.as_bytes();
        assert_eq!(
            &b[..8],
            &[
                SYNC,
                8,
                TYPE_COMMAND,
                ADDR_MODULE,
                ADDR_RADIO,
                0x10,
                0x05,
                7
            ]
        );
        assert_eq!(b[8], crc8_ba(&b[2..8]));
        assert_eq!(b[9], crc8_d5(&b[2..9]));
        assert_eq!(b.len(), 10);
        let bind = TxFrame::bind();
        assert_eq!(bind.as_bytes()[1], 7);
        assert_eq!(
            TxFrame::ping().as_bytes(),
            &[
                SYNC,
                4,
                TYPE_PING,
                0,
                ADDR_RADIO,
                crc8_d5(&[TYPE_PING, 0, ADDR_RADIO])
            ]
        );
    }

    #[test]
    fn param_frames() {
        let read = TxFrame::param_read(ADDR_MODULE, 5, 1);
        assert_eq!(
            &read.as_bytes()[..7],
            &[SYNC, 6, TYPE_PARAM_READ, ADDR_MODULE, ADDR_RADIO, 5, 1]
        );
        let write = TxFrame::param_write(ADDR_MODULE, 3, &[0x01, 0x02]);
        assert_eq!(
            &write.as_bytes()[..8],
            &[SYNC, 7, TYPE_PARAM_WRITE, ADDR_MODULE, ADDR_RADIO, 3, 1, 2]
        );
        assert_eq!(TxFrame::elrs_status_request().as_bytes()[1], 6);
    }

    #[test]
    fn parser_resyncs_after_garbage_and_bad_crc() {
        let good = TxFrame::ping();
        let mut corrupt = TxFrame::model_id(1).as_bytes().to_vec();
        let last = corrupt.len() - 1;
        corrupt[last] ^= 0xFF;
        let mut wire = vec![0x00, 0xC8, 0xFF];
        wire.extend_from_slice(&corrupt);
        wire.extend_from_slice(good.as_bytes());
        // Missing byte: truncated frame immediately followed by a good one.
        wire.extend_from_slice(&good.as_bytes()[..4]);
        wire.extend_from_slice(good.as_bytes());
        let (parsed, errors) = frames(&wire);
        assert_eq!(
            parsed,
            vec![good.as_bytes().to_vec(), good.as_bytes().to_vec()]
        );
        assert!(errors >= 1);
    }

    #[test]
    fn decodes_elrs_timing_frame() {
        // As CRSFHandset::sendSyncPacketToTX builds it.
        let mut frame = vec![SYNC, 13, TYPE_RADIO, ADDR_RADIO, ADDR_MODULE, 0x10];
        frame.extend_from_slice(&20000u32.to_be_bytes());
        frame.extend_from_slice(&(-1234i32).to_be_bytes());
        frame.push(crc8_d5(&frame[2..]));
        let (parsed, _) = frames(&frame);
        assert_eq!(
            decode(&parsed[0]),
            Message::Timing {
                period_us: 2000,
                offset_us: -123
            }
        );
    }

    #[test]
    fn decodes_device_info() {
        let mut frame = vec![SYNC, 0, TYPE_DEVICE_INFO, ADDR_RADIO, ADDR_MODULE];
        frame.extend_from_slice(b"RX as TX\0ELRS");
        frame.extend_from_slice(&0u32.to_be_bytes());
        frame.extend_from_slice(&[0, 4, 1, 2, 21, 0]);
        frame[1] = (frame.len() - 1) as u8;
        frame.push(crc8_d5(&frame[2..]));
        let (parsed, _) = frames(&frame);
        let Message::DeviceInfo(info) = decode(&parsed[0]) else {
            panic!()
        };
        assert_eq!(info.name, b"RX as TX");
        assert!(info.is_elrs);
        assert_eq!(info.version, (4, 1, 2));
        assert_eq!(info.field_count, 21);
    }

    #[test]
    fn next_period_applies_lag_once_and_clamps() {
        assert_eq!(next_period(1000, 0), (1000, 0));
        assert_eq!(next_period(1000, 300), (1300, 0));
        assert_eq!(next_period(1000, -400), (850, -250));
        assert_eq!(default_period_us(921_600), 1000);
        assert_eq!(default_period_us(115_200), 4688);
    }

    #[test]
    fn parses_select_and_command_fields() {
        let mut data = vec![0, 9];
        data.extend_from_slice(b"Packet Rate\0");
        data.extend_from_slice(b"50Hz;250Hz;500Hz\0");
        data.extend_from_slice(&[2, 0, 2, 0]);
        data.extend_from_slice(b"Hz\0");
        let field = parse_field(&data).unwrap();
        assert_eq!(field.name, b"Packet Rate");
        assert_eq!(
            field.kind,
            FieldKind::Select {
                options: b"50Hz;250Hz;500Hz",
                value: 2,
                unit: b"Hz"
            }
        );

        let mut data = vec![3, 0x80 | 13];
        data.extend_from_slice(b"Bind\0");
        data.extend_from_slice(&[0, 200]);
        data.extend_from_slice(b"\0");
        let field = parse_field(&data).unwrap();
        assert!(field.hidden);
        assert_eq!(field.parent, 3);
        assert_eq!(
            field.kind,
            FieldKind::Command {
                status: 0,
                timeout: 200,
                info: b""
            }
        );

        let mut data = vec![0, 1];
        data.extend_from_slice(b"Trim\0");
        data.extend_from_slice(&[0xFE, 0x80, 0x7F, 0]);
        data.extend_from_slice(b"\0");
        let FieldKind::Int {
            value, min, max, ..
        } = parse_field(&data).unwrap().kind
        else {
            panic!()
        };
        assert_eq!((value, min, max), (-2, -128, 127));
    }

    #[test]
    fn assembler_joins_chunks_in_order() {
        let mut assembler = ParamAssembler::new();
        assembler.start(4);
        assert_eq!(assembler.push(4, 1, b"ab"), None);
        assert_eq!(assembler.next_chunk(), 1);
        assert_eq!(assembler.push(4, 0, b"cd"), Some(&b"abcd"[..]));
        assert_eq!(assembler.next_chunk(), 0);
        assembler.start(4);
        assert_eq!(assembler.push(4, 2, b"ab"), None);
        assert_eq!(assembler.push(4, 0, b"cd"), None, "skipped chunk restarts");
    }
}
