/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Link to the ESP32-C6 radio over SDIO (slot 1), speaking ESP-Hosted-MCU's
//! SDIO transport: each packet starts with a 12-byte header (interface type,
//! length, offset, byte-sum checksum, sequence number), and travels by CMD53
//! to function 1 at `0x1F800 - len`. The C6 counts bytes it has queued for us
//! (PACKET_LEN) and receive buffers it has free for us (TOKEN_RDATA); we keep
//! our own running counts to turn them into "new bytes" and "free buffers".

use alloc::boxed::Box;
use core::cell::RefCell;

use aligned::{A4, Aligned};
use critical_section::Mutex;
use embassy_time::Timer;
use esp_hal::Async;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::peripherals::{GPIO14, GPIO15, GPIO16, GPIO17, GPIO18, GPIO19, GPIO54};
use esp_hal::sdmmc::SlotConfig;
use sdio::MmcError;
use sdio::sdio::SdioCard;

use crate::sd::Delay;

/// Interface types in the packet header.
pub const IF_STA: u8 = 1;
pub const IF_AP: u8 = 2;
pub const IF_SERIAL: u8 = 3;
pub const IF_PRIV: u8 = 5;

const HEADER: usize = 12;
const BLOCK: usize = 512;
/// Largest packet either side moves (header included).
pub const MAX_PACKET: usize = 1536;
const END_ADDR: u32 = 0x1F800;
/// Receive stream buffer: the C6 queues packets back to back and we read
/// what it has in one go, then split.
const RX_BUFFER: usize = 16 * 1024;
/// Largest single read: esp-hal's SDMMC DMA ring (4 descriptors, refilled
/// only on interrupt) fails longer transfers now and then.
const MAX_READ: usize = 8 * 1024;

// Function-1 registers (SLCHOST offsets).
const REG_TOKEN_RDATA: u32 = 0x44;
const REG_INT_RAW: u32 = 0x50;
const REG_PACKET_LEN: u32 = 0x60;
const REG_HOST_TO_SLAVE: u32 = 0x8C;
const REG_INT_CLR: u32 = 0xD4;

/// Host-to-C6 interrupt: start sending us data.
const OPEN_DATA_PATH: u8 = 0;

const CLOCK_HZ: u32 = 40_000_000;

/// The C6's pins on the Waveshare 7B: SDIO slot 1, and its CHIP_PU.
pub struct HostedPins {
    pub clk: GPIO18<'static>,
    pub cmd: GPIO19<'static>,
    pub d0: GPIO14<'static>,
    pub d1: GPIO15<'static>,
    pub d2: GPIO16<'static>,
    pub d3: GPIO17<'static>,
    pub reset: GPIO54<'static>,
}

static PINS: Mutex<RefCell<Option<HostedPins>>> = Mutex::new(RefCell::new(None));

/// Store the C6's pins for [`Link::open`]. Call once.
pub fn install(pins: HostedPins) {
    critical_section::with(|cs| *PINS.borrow(cs).borrow_mut() = Some(pins));
}

type Slot = esp_hal::sdmmc::Slot<'static, 1, Async>;


/// A received packet: interface type and number, and the payload.
pub struct Packet<'a> {
    pub if_type: u8,
    pub if_num: u8,
    /// Private-interface packet type / HCI packet type byte.
    pub pkt_type: u8,
    /// Header flags; bit 0: more fragments follow.
    pub flags: u8,
    pub payload: &'a [u8],
}

/// What the C6 reported at boot.
#[derive(Clone, Copy, Debug, Default)]
pub struct Boot {
    pub chip: u8,
    pub capabilities: u8,
    pub ext_capabilities: u32,
    /// `major << 16 | minor << 8 | patch` (0 when the C6 didn't say).
    pub version: u32,
}

pub struct Link {
    card: SdioCard<Slot, Delay>,
    /// Bytes read from the C6 (mod 2^20), to subtract from PACKET_LEN.
    rx_bytes: u32,
    /// Receive buffers of the C6 used (mod 2^12), to subtract from TOKEN_RDATA.
    tx_buffers: u32,
    /// Receive buffers of the C6 known free, so most sends skip the read.
    tx_free: u32,
    seq: u16,
    /// Bytes the C6 has queued that we haven't read yet.
    pending: u32,
    /// Stream bytes read but not yet handed out: `rx[rx_start..rx_end]`.
    rx_start: usize,
    rx_end: usize,
    rx: Box<Aligned<A4, [u8; RX_BUFFER]>>,
    tx: Box<Aligned<A4, [u8; MAX_PACKET]>>,
    reset: Output<'static>,
}

fn err(what: &str, e: MmcError) -> MmcError {
    log::warn!("hosted: {what}: {e}");
    e
}

fn checksum(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0u16, |s, &b| s.wrapping_add(u16::from(b)))
}

impl Link {
    /// Reset the C6, bring up the SDIO link and wait for its boot event.
    pub async fn open() -> Result<(Self, Boot), MmcError> {
        let pins = critical_section::with(|cs| PINS.borrow(cs).borrow_mut().take()).ok_or(MmcError::Unsupported)?;
        let controller = crate::sd::controller().ok_or(MmcError::Unsupported)?;
        let reset = Output::new(pins.reset, Level::High, OutputConfig::default());
        let slot = controller
            .slot::<1>(SlotConfig::default())
            .map_err(|e| {
                log::warn!("hosted: slot: {e}");
                MmcError::Unsupported
            })?
            .with_clk(pins.clk)
            .with_cmd(pins.cmd)
            .with_data0(pins.d0)
            .with_data1(pins.d1)
            .with_data2(pins.d2)
            .with_data3(pins.d3)
            .into_async();
        let mut link = Self {
            card: SdioCard::new_uninit(slot, Delay),
            rx_bytes: 0,
            tx_buffers: 0,
            tx_free: 0,
            seq: 0,
            pending: 0,
            rx_start: 0,
            rx_end: 0,
            rx: Box::new(Aligned([0; RX_BUFFER])),
            tx: Box::new(Aligned([0; MAX_PACKET])),
            reset,
        };
        let boot = link.restart(true).await?;
        Ok((link, boot))
    }

    /// Reset the C6 and bring the link up again (it doesn't reset with the
    /// P4); returns what it reported at boot.
    ///
    /// Without `reset`, the chip has just restarted itself: only connect.
    pub async fn restart(&mut self, reset: bool) -> Result<Boot, MmcError> {
        if reset {
            // CHIP_PU pulse.
            self.reset.set_high();
            Timer::after_millis(10).await;
            self.reset.set_low();
            Timer::after_millis(10).await;
            self.reset.set_high();
        }
        Timer::after_millis(1500).await;

        self.rx_bytes = 0;
        self.tx_buffers = 0;
        self.tx_free = 0;
        self.seq = 0;
        self.pending = 0;
        self.rx_start = 0;
        self.rx_end = 0;
        let c = &mut self.card;
        c.reacquire(CLOCK_HZ).await.map_err(|e| err("card init", e))?;
        c.enable_functions(0x02).await.map_err(|e| err("enable fn1", e))?;
        c.enable_interrupts(0x02).await.map_err(|e| err("enable irq", e))?;
        c.set_block_size(0, BLOCK as u16).await.map_err(|e| err("fn0 block", e))?;
        c.set_block_size(1, BLOCK as u16).await.map_err(|e| err("fn1 block", e))?;
        self.write_reg_u8(REG_HOST_TO_SLAVE, 1 << OPEN_DATA_PATH).await?;

        let deadline = embassy_time::Instant::now() + embassy_time::Duration::from_secs(5);
        let boot = loop {
            if embassy_time::Instant::now() > deadline {
                log::warn!("hosted: no boot event from the C6");
                return Err(MmcError::Timeout);
            }
            let Some(p) = self.recv().await? else {
                self.wait().await;
                continue;
            };
            if let Some(b) = boot_event(&p) {
                break b;
            }
            log::info!("hosted: skipped if {} before boot event", p.if_type);
        };
        // Tell the C6 who we are: no host capabilities, its chip id, no raw
        // throughput test, no throttling thresholds.
        let config = [0x22, 15, 0x44, 1, 0, 0x45, 1, boot.chip, 0x46, 1, 0, 0x47, 1, 0, 0x48, 1, 0];
        self.send(IF_PRIV, 0, 0, &config).await?;
        Ok(boot)
    }

    async fn read_reg(&mut self, reg: u32) -> Result<u32, MmcError> {
        let mut buf = Aligned::<A4, [u8; 4]>([0; 4]);
        self.card.cmd53_read_bytes(1, true, reg, &mut buf).await.map_err(|e| err("reg read", e))?;
        Ok(u32::from_le_bytes(*buf))
    }

    async fn write_reg(&mut self, reg: u32, value: u32) -> Result<(), MmcError> {
        let buf = Aligned::<A4, [u8; 4]>(value.to_le_bytes());
        self.card.cmd53_write_bytes(1, true, reg, &buf).await.map_err(|e| err("reg write", e))
    }

    async fn write_reg_u8(&mut self, reg: u32, value: u8) -> Result<(), MmcError> {
        self.card.cmd52_write(1, reg, value).await.map_err(|e| err("reg write", e))
    }

    /// Wait for the C6's interrupt line, with a fallback poll.
    pub async fn wait(&mut self) {
        let _ = embassy_time::with_timeout(embassy_time::Duration::from_millis(20), self.card.wait_for_event()).await;
    }

    /// Read one packet if the C6 has any; `None` when nothing (valid) came.
    /// Doesn't wait: see [`Link::wait`].
    pub async fn recv(&mut self) -> Result<Option<Packet<'_>>, MmcError> {
        loop {
            let avail = &mut self.rx[self.rx_start..self.rx_end];
            if avail.len() >= HEADER {
                let plen = usize::from(u16::from_le_bytes([avail[2], avail[3]]));
                let off = usize::from(u16::from_le_bytes([avail[4], avail[5]]));
                if off != HEADER || plen == 0 || HEADER + plen > MAX_PACKET {
                    log::warn!("hosted: bad header len {plen} off {off}; dropping {} bytes", avail.len());
                    self.rx_start = self.rx_end;
                    return Ok(None);
                }
                if avail.len() >= HEADER + plen {
                    let start = self.rx_start;
                    self.rx_start += HEADER + plen;
                    let h = &mut self.rx[start..start + HEADER + plen];
                    let sum = u16::from_le_bytes([h[6], h[7]]);
                    h[6] = 0;
                    h[7] = 0;
                    // A zero checksum: the C6 firmware was built with checksums off.
                    if sum != 0 && checksum(h) != sum {
                        log::warn!("hosted: checksum {sum:#x} != {:#x}, len {plen}", checksum(h));
                        return Ok(None);
                    }
                    let h = &self.rx[start..start + HEADER + plen];
                    return Ok(Some(Packet {
                        if_type: h[0] & 0x0F,
                        if_num: h[0] >> 4,
                        pkt_type: h[11],
                        flags: h[1],
                        payload: &h[HEADER..],
                    }));
                }
            }
            if self.pending == 0 {
                self.pending = self.queued().await?;
                if self.pending == 0 {
                    return Ok(None);
                }
            }
            self.fill().await?;
        }
    }

    /// Clear the C6's interrupt and return how many bytes it has queued.
    async fn queued(&mut self) -> Result<u32, MmcError> {
        // INT_RAW through PACKET_LEN in one read.
        let mut regs = Aligned::<A4, [u8; 20]>([0; 20]);
        self.card.cmd53_read_bytes(1, true, REG_INT_RAW, &mut regs).await.map_err(|e| err("reg read", e))?;
        let i = (REG_PACKET_LEN - REG_INT_RAW) as usize;
        let mut total = u32::from_le_bytes([regs[i], regs[i + 1], regs[i + 2], regs[i + 3]]);
        let ints = u32::from_le_bytes([regs[0], regs[1], regs[2], regs[3]]);
        if ints != 0 {
            // Clear, then read the length again: a packet queued between the
            // first read and the clear has lost its interrupt.
            self.write_reg(REG_INT_CLR, ints).await?;
            total = self.read_reg(REG_PACKET_LEN).await?;
        }
        Ok(((total & 0xFFFFF) + 0x100000 - self.rx_bytes) & 0xFFFFF)
    }

    /// Read as much of the pending stream as the buffer holds.
    async fn fill(&mut self) -> Result<(), MmcError> {
        // Move the partial packet to the front so the read lands 4-aligned.
        let partial = self.rx_end - self.rx_start;
        let pad = (4 - partial % 4) % 4;
        self.rx.copy_within(self.rx_start..self.rx_end, pad);
        self.rx_start = pad;
        self.rx_end = pad + partial;

        let pending = self.pending as usize;
        let room = (RX_BUFFER - self.rx_end).min(MAX_READ);
        // The last piece rounds up to 4 bytes (an exact odd length upsets
        // the link); a piece cut short of the end is whole blocks.
        let (take, read) = match pending.div_ceil(4) * 4 {
            all if all <= room => (pending, all),
            _ => (room / BLOCK * BLOCK, room / BLOCK * BLOCK),
        };
        let addr = END_ADDR - self.pending;
        let blocks = read / BLOCK * BLOCK;
        let at = self.rx_end;
        if blocks > 0 {
            let b = sdio_blocks(&mut self.rx[at..at + blocks]);
            self.card.cmd53_read_blocks::<BLOCK>(1, true, addr, b).await.map_err(|e| err("read", e))?;
        }
        if read > blocks {
            let tail = aligned_mut(&mut self.rx[at + blocks..at + read]);
            self.card.cmd53_read_bytes(1, true, addr + blocks as u32, tail).await.map_err(|e| err("read", e))?;
        }
        self.rx_end += take;
        self.pending -= take as u32;
        self.rx_bytes = (self.rx_bytes + take as u32) & 0xFFFFF;
        Ok(())
    }

    /// Send one packet, waiting for a free receive buffer on the C6.
    pub async fn send(&mut self, if_type: u8, if_num: u8, pkt_type: u8, payload: &[u8]) -> Result<(), MmcError> {
        let len = HEADER + payload.len();
        if len > MAX_PACKET {
            return Err(MmcError::BlockSize);
        }
        while self.tx_free == 0 {
            let tokens = (self.read_reg(REG_TOKEN_RDATA).await? >> 16) & 0xFFF;
            self.tx_free = (tokens + 0x1000 - self.tx_buffers) & 0xFFF;
            if self.tx_free == 0 {
                Timer::after_micros(400).await;
            }
        }
        let t = &mut self.tx[..];
        t[0] = (if_type & 0x0F) | (if_num << 4);
        t[1] = 0;
        t[2..4].copy_from_slice(&(payload.len() as u16).to_le_bytes());
        t[4..6].copy_from_slice(&(HEADER as u16).to_le_bytes());
        t[6..8].fill(0);
        t[8..10].copy_from_slice(&self.seq.to_le_bytes());
        t[10] = 0;
        t[11] = pkt_type;
        t[HEADER..len].copy_from_slice(payload);
        let sum = checksum(&t[..len]);
        t[6..8].copy_from_slice(&sum.to_le_bytes());
        self.seq = self.seq.wrapping_add(1);

        let n = len.div_ceil(4) * 4;
        let (blocks, rest) = (n / BLOCK * BLOCK, n % BLOCK);
        if blocks > 0 {
            let b = sdio_blocks(&mut self.tx[..blocks]);
            self.card.cmd53_write_blocks::<BLOCK>(1, true, END_ADDR - len as u32, b).await.map_err(|e| err("write", e))?;
        }
        if rest > 0 {
            let addr = END_ADDR - len as u32 + blocks as u32;
            let tail = aligned_mut(&mut self.tx[blocks..n]);
            self.card.cmd53_write_bytes(1, true, addr, tail).await.map_err(|e| err("write", e))?;
        }
        self.tx_buffers = (self.tx_buffers + 1) & 0xFFF;
        self.tx_free -= 1;
        Ok(())
    }
}

/// The C6's boot event, if `p` is one: also how a C6 that restarted on its
/// own shows itself.
pub fn boot_event(p: &Packet<'_>) -> Option<Boot> {
    if p.if_type == IF_PRIV { parse_boot(p.payload) } else { None }
}

/// Parse the private INIT event (type 0x22, then tag/len/value entries).
fn parse_boot(p: &[u8]) -> Option<Boot> {
    let (&[0x22, n], rest) = p.split_first_chunk::<2>()? else { return None };
    let mut tlv = rest.get(..usize::from(n))?;
    let mut boot = Boot::default();
    while let [tag, len, rest @ ..] = tlv {
        let (v, next) = rest.split_at_checked(usize::from(*len))?;
        match (*tag, v) {
            (0x11, [c, ..]) => boot.capabilities = *c,
            (0x12, [c, ..]) => boot.chip = *c,
            (0x16, [a, b, c, d]) => boot.ext_capabilities = u32::from_le_bytes([*a, *b, *c, *d]),
            (0x17, [a, b, c, d]) => boot.version = u32::from_le_bytes([*a, *b, *c, *d]),
            _ => {}
        }
        tlv = next;
    }
    Some(boot)
}

/// View a 4-byte-aligned, 512-multiple slice as SDIO blocks.
fn sdio_blocks(buf: &mut [u8]) -> &mut [Aligned<A4, [u8; BLOCK]>] {
    // SAFETY: callers pass slices of `Aligned<A4, _>` buffers starting at
    // offset 0 with a length that is a multiple of 512, so the cast is
    // exact; the element type is valid for any bytes.
    let (head, blocks, tail) = unsafe { buf.align_to_mut::<Aligned<A4, [u8; BLOCK]>>() };
    debug_assert!(head.is_empty() && tail.is_empty());
    blocks
}

fn aligned_mut(buf: &mut [u8]) -> &mut Aligned<A4, [u8]> {
    // SAFETY: `Aligned<A4, [u8]>` is `repr(C)` over `[u8]`; callers pass a
    // 4-byte-aligned slice (offset a multiple of 512 into an aligned buffer).
    unsafe { &mut *(core::ptr::from_mut::<[u8]>(buf) as *mut Aligned<A4, [u8]>) }
}
