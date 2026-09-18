/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Hand-rolled USB Mass Storage Class: Bulk-Only Transport (BOT) framing plus
//! a minimal SCSI command subset, serving the SD card's raw 512-byte blocks
//! directly. No embassy-usb-compatible MSC crate exists, so this implements
//! just enough of the spec for Windows/macOS/Linux to enumerate, mount, read
//! and write a FAT-formatted card. First-pass implementation — BOT/SCSI edge
//! cases (residue accounting, stall-based error recovery) only fully surface
//! against real host USB mass-storage stacks and are expected to need
//! hardware-driven iteration.

use aligned::{A4, Aligned};
use core::sync::atomic::{AtomicU32, Ordering};
use embassy_futures::select::{Either, select};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, with_timeout};
use embassy_usb::control::{InResponse, OutResponse, Recipient, Request, RequestType};
use embassy_usb::driver::{Driver, Endpoint, EndpointIn, EndpointOut};
use embassy_usb::types::InterfaceNumber;
use embassy_usb::{Builder, Handler};

use crate::driver::sd_init::SdCard;

const CBW_LEN: usize = 31;
const CSW_LEN: usize = 13;
const CBW_SIGNATURE: u32 = 0x4342_5355;
const CSW_SIGNATURE: u32 = 0x5342_5355;
const BLOCK_SIZE: usize = 512;
/// Blocks read/written per SD command. Keeps the on-stack transfer buffer
/// small (4KB) while still batching well past single-block SPI overhead.
const MAX_BLOCKS_PER_XFER: usize = 8;

const REQ_BOT_RESET: u8 = 0xFF;
const REQ_GET_MAX_LUN: u8 = 0xFE;

const SCSI_TEST_UNIT_READY: u8 = 0x00;
const SCSI_REQUEST_SENSE: u8 = 0x03;
const SCSI_INQUIRY: u8 = 0x12;
const SCSI_MODE_SENSE_6: u8 = 0x1A;
const SCSI_START_STOP_UNIT: u8 = 0x1B;
const SCSI_PREVENT_ALLOW_REMOVAL: u8 = 0x1E;
const SCSI_READ_CAPACITY_10: u8 = 0x25;
const SCSI_READ_10: u8 = 0x28;
const SCSI_WRITE_10: u8 = 0x2A;
const SCSI_REPORT_LUNS: u8 = 0xA0;

const SENSE_NO_SENSE: u8 = 0x00;
/// Reserved for a future "card failed to init" path — the SD init happens
/// before this loop starts, so a failure there aborts the task entirely
/// rather than surfacing here. Kept for parity with the sense-key table.
#[allow(dead_code)]
const SENSE_NOT_READY: u8 = 0x02;
const SENSE_MEDIUM_ERROR: u8 = 0x03;
const SENSE_ILLEGAL_REQUEST: u8 = 0x05;

// ── Control requests (Get Max LUN / Bulk-Only Mass Storage Reset) ──────────

pub struct State<'d> {
    control: core::mem::MaybeUninit<Control<'d>>,
    reset: TransportReset,
}

impl State<'_> {
    pub const fn new() -> Self {
        Self {
            control: core::mem::MaybeUninit::uninit(),
            reset: TransportReset::new(),
        }
    }
}

// A generation preserves resets arriving while an SD operation is in flight.
// Signal only wakes the single transport waiter; it is not the source of truth.
struct TransportReset {
    generation: AtomicU32,
    changed: Signal<CriticalSectionRawMutex, ()>,
}

impl TransportReset {
    const fn new() -> Self {
        Self {
            generation: AtomicU32::new(0),
            changed: Signal::new(),
        }
    }

    fn notify(&self) {
        self.generation.fetch_add(1, Ordering::Release);
        self.changed.signal(());
    }

    fn current(&self) -> u32 {
        self.generation.load(Ordering::Acquire)
    }

    async fn wait(&self, generation: u32) {
        while self.current() == generation {
            self.changed.wait().await;
        }
    }

    async fn until_reset<T>(
        &self,
        generation: u32,
        operation: impl Future<Output = Result<T, embassy_usb::driver::EndpointError>>,
    ) -> Result<T, ()> {
        match select(self.wait(generation), operation).await {
            Either::First(()) => Err(()),
            Either::Second(result) => result.map_err(|_| ()),
        }
    }
}

struct Control<'d> {
    iface: InterfaceNumber,
    reset: &'d TransportReset,
}

impl Control<'_> {
    fn matches(&self, req: &Request) -> bool {
        req.request_type == RequestType::Class
            && req.recipient == Recipient::Interface
            && req.index == u8::from(self.iface) as u16
    }
}

impl Handler for Control<'_> {
    fn reset(&mut self) {
        self.reset.notify();
    }

    fn enabled(&mut self, enabled: bool) {
        if !enabled {
            self.reset.notify();
        }
    }

    fn configured(&mut self, configured: bool) {
        if !configured {
            self.reset.notify();
        }
    }

    fn control_out(&mut self, req: Request, _data: &[u8]) -> Option<OutResponse> {
        if !self.matches(&req) {
            return None;
        }
        match req.request {
            REQ_BOT_RESET if req.value == 0 && req.length == 0 => {
                self.reset.notify();
                Some(OutResponse::Accepted)
            }
            _ => Some(OutResponse::Rejected),
        }
    }

    fn control_in<'a>(&'a mut self, req: Request, buf: &'a mut [u8]) -> Option<InResponse<'a>> {
        if !self.matches(&req) {
            return None;
        }
        match req.request {
            REQ_GET_MAX_LUN => {
                buf[0] = 0; // one LUN
                Some(InResponse::Accepted(&buf[..1]))
            }
            _ => Some(InResponse::Rejected),
        }
    }
}

// ── Class: two bulk endpoints, Bulk-Only Transport ─────────────────────────

pub struct MscClass<'d, D: Driver<'d>> {
    read_ep: D::EndpointOut,
    write_ep: D::EndpointIn,
    max_packet_size: u16,
    reset: &'d TransportReset,
    generation: u32,
}

impl<'d, D: Driver<'d>> MscClass<'d, D> {
    /// Mass Storage / SCSI transparent command set / Bulk-Only Transport
    /// (class 0x08, subclass 0x06, protocol 0x50).
    pub fn new(
        builder: &mut Builder<'d, D>,
        state: &'d mut State<'d>,
        max_packet_size: u16,
    ) -> Self {
        let mut function = builder.function(0x08, 0x06, 0x50);
        let mut interface = function.interface();
        let iface = interface.interface_number();
        let mut alt = interface.alt_setting(0x08, 0x06, 0x50, None);
        let read_ep = alt.endpoint_bulk_out(None, max_packet_size);
        let write_ep = alt.endpoint_bulk_in(None, max_packet_size);
        drop(function);

        let reset = &state.reset;
        builder.handler(state.control.write(Control { iface, reset }));

        Self {
            read_ep,
            write_ep,
            max_packet_size,
            reset,
            generation: reset.current(),
        }
    }

    pub async fn wait_connection(&mut self) {
        self.read_ep.wait_enabled().await;
    }

    fn ensure_active(&self) -> Result<(), ()> {
        if self.reset.current() == self.generation {
            Ok(())
        } else {
            Err(())
        }
    }

    async fn recover(&self) {
        // Never interpret abandoned data packets as a new CBW. Host must
        // issue BOT reset or reset/reconfigure the USB bus first.
        self.reset.wait(self.generation).await;
    }

    async fn write_packet(&mut self, data: &[u8]) -> Result<(), ()> {
        with_timeout(
            Duration::from_secs(5),
            self.reset
                .until_reset(self.generation, self.write_ep.write(data)),
        )
        .await
        .map_err(|_| ())?
    }

    async fn read_packet(&mut self, data: &mut [u8]) -> Result<usize, ()> {
        with_timeout(
            Duration::from_secs(5),
            self.reset
                .until_reset(self.generation, self.read_ep.read(data)),
        )
        .await
        .map_err(|_| ())?
    }

    async fn write_bytes(&mut self, data: &[u8]) -> Result<(), ()> {
        for chunk in data.chunks(self.max_packet_size as usize) {
            self.write_packet(chunk).await?;
        }
        Ok(())
    }

    async fn write_zeros(&mut self, mut len: usize) -> Result<(), ()> {
        let zeros = [0u8; 64];
        while len > 0 {
            let n = len.min(zeros.len());
            self.write_packet(&zeros[..n]).await?;
            len -= n;
        }
        Ok(())
    }

    async fn read_exact(&mut self, mut buf: &mut [u8]) -> Result<(), ()> {
        while !buf.is_empty() {
            let n = self.read_packet(buf).await?;
            if n == 0 {
                return Err(());
            }
            buf = &mut buf[n..];
        }
        Ok(())
    }

    async fn discard(&mut self, mut len: usize) -> Result<(), ()> {
        let mut scratch = [0u8; 64];
        while len > 0 {
            let n = len.min(scratch.len());
            let read = self.read_packet(&mut scratch[..n]).await?;
            if read == 0 {
                return Err(());
            }
            len = len.saturating_sub(read);
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Sense {
    key: u8,
    asc: u8,
    ascq: u8,
}

impl Sense {
    const NONE: Sense = Sense {
        key: SENSE_NO_SENSE,
        asc: 0,
        ascq: 0,
    };
}

/// Drives the Bulk-Only Transport command loop against the raw SD card.
/// Runs forever — call inside a `join` alongside the USB device future and
/// the CDC-ACM control-channel loop.
pub async fn run<'d, D: Driver<'d>>(
    class: &mut MscClass<'d, D>,
    card: &mut SdCard,
    total_blocks: u32,
) -> ! {
    let mut sense = Sense::NONE;
    let mut cbw = [0u8; 64];

    loop {
        class.wait_connection().await;
        class.generation = class.reset.current();
        // Idle CBW wait has no deadline. Only active data/status packets time out.
        let Ok(n) = class
            .reset
            .until_reset(class.generation, class.read_ep.read(&mut cbw))
            .await
        else {
            class.recover().await;
            sense = Sense::NONE;
            continue;
        };
        if n != CBW_LEN || u32::from_le_bytes(cbw[0..4].try_into().unwrap()) != CBW_SIGNATURE {
            class.recover().await;
            sense = Sense::NONE;
            continue;
        }

        let tag = u32::from_le_bytes(cbw[4..8].try_into().unwrap());
        let data_len = u32::from_le_bytes(cbw[8..12].try_into().unwrap()) as usize;
        let host_wants_data = cbw[12] & 0x80 != 0;
        let cb_len = (cbw[14] & 0x1F) as usize;
        let cb = cbw[15..15 + cb_len.min(16)].to_vec_or_array();

        // Never put a deadline/select around SD commands: dropping a multi-block
        // SD future skips its stop command/token. Packet helpers enforce USB
        // inactivity deadlines and observe reset; card operations finish first.
        let outcome = async {
            let transferred = handle_command(
                class,
                &cb,
                data_len,
                host_wants_data,
                card,
                total_blocks,
                &mut sense,
            )
            .await?;

            let status = if sense.key == SENSE_NO_SENSE {
                0u8
            } else {
                1u8
            };
            let residue = data_len.saturating_sub(transferred) as u32;
            send_csw(class, tag, residue, status).await
        }
        .await;
        if outcome.is_err() {
            class.recover().await;
            sense = Sense::NONE;
        }
    }
}

/// Fixed-size stand-in for `Vec` (no allocator on this target): the CDB is
/// at most 16 bytes.
trait ToFixed {
    fn to_vec_or_array(self) -> [u8; 16];
}
impl ToFixed for &[u8] {
    fn to_vec_or_array(self) -> [u8; 16] {
        let mut out = [0u8; 16];
        out[..self.len()].copy_from_slice(self);
        out
    }
}

async fn send_csw<'d, D: Driver<'d>>(
    class: &mut MscClass<'d, D>,
    tag: u32,
    residue: u32,
    status: u8,
) -> Result<(), ()> {
    let mut csw = [0u8; CSW_LEN];
    csw[0..4].copy_from_slice(&CSW_SIGNATURE.to_le_bytes());
    csw[4..8].copy_from_slice(&tag.to_le_bytes());
    csw[8..12].copy_from_slice(&residue.to_le_bytes());
    csw[12] = status;
    class.write_bytes(&csw).await
}

/// Returns the number of data-phase bytes actually transferred to/from the
/// host, so the caller can compute `dCSWDataResidue`.
async fn handle_command<'d, D: Driver<'d>>(
    class: &mut MscClass<'d, D>,
    cb: &[u8; 16],
    data_len: usize,
    host_wants_data: bool,
    card: &mut SdCard,
    total_blocks: u32,
    sense: &mut Sense,
) -> Result<usize, ()> {
    Ok(match cb[0] {
        SCSI_TEST_UNIT_READY => {
            *sense = Sense::NONE;
            0
        }
        SCSI_REQUEST_SENSE => {
            let mut resp = [0u8; 18];
            resp[0] = 0x70;
            resp[2] = sense.key;
            resp[7] = 10;
            resp[12] = sense.asc;
            resp[13] = sense.ascq;
            let n = data_len.min(resp.len());
            class.write_bytes(&resp[..n]).await?;
            *sense = Sense::NONE;
            n
        }
        SCSI_INQUIRY => {
            let mut resp = [0u8; 36];
            resp[0] = 0x00; // direct-access block device
            resp[1] = 0x80; // removable medium
            resp[2] = 0x04; // SPC-2
            resp[3] = 0x02; // response data format
            resp[4] = 31; // additional length
            resp[8..16].copy_from_slice(b"Supren  ");
            resp[16..32].copy_from_slice(b"SD Card         ");
            resp[32..36].copy_from_slice(b"1.0 ");
            let n = data_len.min(resp.len());
            class.write_bytes(&resp[..n]).await?;
            n
        }
        SCSI_MODE_SENSE_6 => {
            let resp = [3u8, 0, 0, 0]; // header only, no write-protect, no block descriptors
            let n = data_len.min(resp.len());
            class.write_bytes(&resp[..n]).await?;
            n
        }
        SCSI_START_STOP_UNIT | SCSI_PREVENT_ALLOW_REMOVAL => {
            *sense = Sense::NONE;
            0
        }
        SCSI_REPORT_LUNS => {
            let mut resp = [0u8; 16];
            resp[3] = 8; // LUN list length
            let n = data_len.min(resp.len());
            class.write_bytes(&resp[..n]).await?;
            n
        }
        SCSI_READ_CAPACITY_10 => {
            let mut resp = [0u8; 8];
            let last_lba = total_blocks.saturating_sub(1);
            resp[0..4].copy_from_slice(&last_lba.to_be_bytes());
            resp[4..8].copy_from_slice(&(BLOCK_SIZE as u32).to_be_bytes());
            let n = data_len.min(resp.len());
            class.write_bytes(&resp[..n]).await?;
            n
        }
        SCSI_READ_10 => {
            if !host_wants_data {
                *sense = Sense {
                    key: SENSE_ILLEGAL_REQUEST,
                    asc: 0x20,
                    ascq: 0,
                };
                return Ok(0);
            }
            let lba = u32::from_be_bytes(cb[2..6].try_into().unwrap());
            let blocks = u16::from_be_bytes(cb[7..9].try_into().unwrap()) as u32;
            read_blocks(class, card, lba, blocks, data_len, sense).await?
        }
        SCSI_WRITE_10 => {
            if host_wants_data {
                *sense = Sense {
                    key: SENSE_ILLEGAL_REQUEST,
                    asc: 0x20,
                    ascq: 0,
                };
                class.discard(data_len).await?;
                return Ok(0);
            }
            let lba = u32::from_be_bytes(cb[2..6].try_into().unwrap());
            let blocks = u16::from_be_bytes(cb[7..9].try_into().unwrap()) as u32;
            write_blocks(class, card, lba, blocks, data_len, sense).await?
        }
        _ => {
            *sense = Sense {
                key: SENSE_ILLEGAL_REQUEST,
                asc: 0x20,
                ascq: 0,
            };
            if host_wants_data && data_len > 0 {
                class.write_zeros(data_len).await?;
                data_len
            } else {
                if !host_wants_data {
                    class.discard(data_len).await?;
                }
                0
            }
        }
    })
}

async fn read_blocks<'d, D: Driver<'d>>(
    class: &mut MscClass<'d, D>,
    card: &mut SdCard,
    lba: u32,
    blocks: u32,
    data_len: usize,
    sense: &mut Sense,
) -> Result<usize, ()> {
    let mut sent = 0usize;
    let mut lba = lba;
    let mut remaining = blocks;
    while remaining > 0 {
        let batch = remaining.min(MAX_BLOCKS_PER_XFER as u32) as usize;
        let mut buf = [Aligned::<A4, [u8; BLOCK_SIZE]>([0u8; BLOCK_SIZE]); MAX_BLOCKS_PER_XFER];
        class.ensure_active()?;
        let result = card.read(lba, &mut buf[..batch]).await;
        class.ensure_active()?;
        if let Err(error) = result {
            crate::driver::sd_init::log_sd_error(error);
            *sense = Sense {
                key: SENSE_MEDIUM_ERROR,
                asc: 0x11,
                ascq: 0,
            };
            class.write_zeros(data_len.saturating_sub(sent)).await?;
            return Ok(data_len);
        }
        for block in &buf[..batch] {
            class.write_bytes(&block[..]).await?;
        }
        sent += batch * BLOCK_SIZE;
        lba += batch as u32;
        remaining -= batch as u32;
    }
    Ok(sent.min(data_len))
}

async fn write_blocks<'d, D: Driver<'d>>(
    class: &mut MscClass<'d, D>,
    card: &mut SdCard,
    lba: u32,
    blocks: u32,
    data_len: usize,
    sense: &mut Sense,
) -> Result<usize, ()> {
    let mut received = 0usize;
    let mut lba = lba;
    let mut remaining = blocks;
    while remaining > 0 {
        let batch = remaining.min(MAX_BLOCKS_PER_XFER as u32) as usize;
        let mut buf = [Aligned::<A4, [u8; BLOCK_SIZE]>([0u8; BLOCK_SIZE]); MAX_BLOCKS_PER_XFER];
        for block in &mut buf[..batch] {
            class.read_exact(&mut block[..]).await?;
            received += BLOCK_SIZE;
        }
        class.ensure_active()?;
        let result = card.write(lba, &buf[..batch]).await;
        class.ensure_active()?;
        if let Err(error) = result {
            crate::driver::sd_init::log_sd_error(error);
            *sense = Sense {
                key: SENSE_MEDIUM_ERROR,
                asc: 0x03,
                ascq: 0,
            };
            class.discard(data_len.saturating_sub(received)).await?;
            return Ok(received);
        }
        lba += batch as u32;
        remaining -= batch as u32;
    }
    Ok(received.min(data_len))
}

// Host-only regression tests use the real transport and a mock SD card.
#[cfg(test)]
#[path = "../../crates/supren-core/tests/support/usb_msc_cases.rs"]
mod tests;
