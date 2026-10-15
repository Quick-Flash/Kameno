/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! CRSF link to an ExpressLRS transmitter (receiver flashed RX-as-TX,
//! full-duplex) on UART0. See `docs/elrs-repo-review.md`.
//!
//! Send path avoids Embassy's timer queue: one wake there routes through
//! core 0's alarm ISR, the global critical section and a cross-core hop
//! (ADC measured 74-124 µs lateness that way; ELRS sync margin is 100 µs).
//! Instead TIMER0 alarm 1 interrupts core 1 directly; the RAM-resident
//! handler encodes the newest sticks and fills the UART FIFO. One frame per
//! period: control frames replace channels, as EdgeTX does.
//!
//! Receive path: endless DMA ring, drained by a normal worker that parses
//! frames, feeds timing sync to the handler, runs module lifecycle and
//! arming, and forwards configuration frames to the display task's ELRS menu.
//!
//! Arming always rides CH5 (status byte flag `ARM_ON_CH5`), which ELRS 3 and
//! 4 both honor. Switches drive CH6-CH13.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, Ordering};

use embassy_rp::interrupt::{InterruptExt, Priority};
use embassy_rp::peripherals::DMA_CH8;
use embassy_rp::uart::{Blocking, Uart};
use embassy_rp::{Peri, dma, pac};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Instant};
use pac::dma::vals::{DataSize, TransCountMode, TreqSel};
use supren_core::crsf::{
    self, ADDR_MODULE, ArmState, Arming, CHANNEL_MIN, LinkState, MAX_FRAME, MAX_TX_FRAME, Message,
    Parser, STATUS_ARM_ON_CH5, TxFrame,
};
use supren_core::io::Switches;
use supren_core::settings::StickMode;
use supren_core::{ThreePosSwitchPosition, TwoPosSwitchPosition};
use task_runtime::periodic_task;
use task_runtime::task_handle::TaskHandle;

use crate::board_settings::{
    get_cached__selection, get_cached_elrs_settings, get_cached_global_settings,
};

/// Stick data older than this is a fault: disarm, then stop sending.
const STALE_US: u32 = 50_000;
/// Disarm frames sent after a fault before going silent.
const FAULT_DISARM_US: u32 = 200_000;
/// Module timing sync older than this falls back to the default period.
const SYNC_VALID_US: u32 = 2_000_000;
/// No valid frame from the module for this long: treat as reset/unplugged.
const MODULE_ALIVE_MS: u64 = 500;
const PING_RETRY_MS: u64 = 1000;
/// Link stats older than this: receiver link lost.
const LINK_STATS_VALID_US: u32 = 1_000_000;

const RX_RING_BYTES: usize = 2048;
const RX_POLL_US: u64 = 2000;

pub struct CrsfResources {
    pub uart: Uart<'static, Blocking>,
    pub dma: Peri<'static, DMA_CH8>,
}

// ── State shared with the send interrupt ─────────────────────────────────────

/// Commanded arm state (CH5). Worker sets it from the arm switch; the
/// handler clears it on fault.
static ARMED: AtomicBool = AtomicBool::new(false);
/// Switch positions, `crsf::SWITCH_SLOTS` packing. Written by the expander task.
static SWITCHES: AtomicU32 = AtomicU32::new(0);
static ARM_STATE: AtomicU8 = AtomicU8::new(0);

static STICK_MODE: AtomicU8 = AtomicU8::new(StickMode::Mode2 as u8);
static DEFAULT_PERIOD_US: AtomicU32 = AtomicU32::new(1000);
static MODULE_PERIOD_US: AtomicU32 = AtomicU32::new(0);
static SYNC_AT: AtomicU32 = AtomicU32::new(0);
static PENDING_LAG_US: AtomicI32 = AtomicI32::new(0);

// Handler-only state (atomics only for interior mutability).
static TARGET: AtomicU32 = AtomicU32::new(0);
static LAST_STICK_COUNT: AtomicU32 = AtomicU32::new(0);
static LAST_FRESH: AtomicU32 = AtomicU32::new(0);
static FAULT_SINCE: AtomicU32 = AtomicU32::new(0);
static IN_FAULT: AtomicBool = AtomicBool::new(false);

/// One pending control frame. Worker fills it only while empty; handler
/// sends it in place of channels, then empties it.
struct ControlSlot {
    bytes: UnsafeCell<[u8; MAX_TX_FRAME]>,
    len: AtomicU8,
}
// SAFETY: `len` hands ownership of `bytes` back and forth: worker writes only
// while len == 0, handler reads only while len != 0 (Release/Acquire pairs).
unsafe impl Sync for ControlSlot {}

static CONTROL: ControlSlot = ControlSlot {
    bytes: UnsafeCell::new([0; MAX_TX_FRAME]),
    len: AtomicU8::new(0),
};

/// Queues one frame to replace the next channels frame. False while one is
/// already pending. Not sent while armed.
pub fn try_queue_control(frame: &TxFrame) -> bool {
    if CONTROL.len.load(Ordering::Acquire) != 0 {
        return false;
    }
    let bytes = frame.as_bytes();
    // SAFETY: len == 0, so the handler does not read the buffer.
    unsafe { (&mut *CONTROL.bytes.get())[..bytes.len()].copy_from_slice(bytes) };
    CONTROL.len.store(bytes.len() as u8, Ordering::Release);
    true
}

// ── Diagnostics (window values reset by each DIAG report) ───────────────────

static LATE_MAX_US: AtomicU32 = AtomicU32::new(0);
static LATE_SUM_US: AtomicU32 = AtomicU32::new(0);
static LATE_COUNT: AtomicU32 = AtomicU32::new(0);
static LATE_OVER_100: AtomicU32 = AtomicU32::new(0);
static MISSED_PERIODS: AtomicU32 = AtomicU32::new(0);
static CHANNEL_FRAMES: AtomicU32 = AtomicU32::new(0);
static CONTROL_FRAMES: AtomicU32 = AtomicU32::new(0);
static TX_BUSY: AtomicU32 = AtomicU32::new(0);
static FAULT_SILENT: AtomicU32 = AtomicU32::new(0);
static LAST_PERIOD_US: AtomicU32 = AtomicU32::new(0);

static RX_FRAMES: AtomicU32 = AtomicU32::new(0);
static RX_CRC_ERRORS: AtomicU32 = AtomicU32::new(0);
static MODULE_ALIVE: AtomicBool = AtomicBool::new(false);
static MODULE_VERSION: AtomicU32 = AtomicU32::new(0);
static LINK_LQ: AtomicU8 = AtomicU8::new(0);
static LINK_RSSI: AtomicU8 = AtomicU8::new(0);
static LINK_AT: AtomicU32 = AtomicU32::new(0);
static BAUD: AtomicU32 = AtomicU32::new(0);

/// Module configuration frames (device info, parameter entries, ELRS
/// status) for the display task's ELRS menu. Dropped when full; the menu
/// retries on timeout.
pub struct ModuleFrame {
    len: u8,
    bytes: [u8; MAX_FRAME],
}

impl ModuleFrame {
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..usize::from(self.len).min(MAX_FRAME)]
    }
}

pub static MODULE_FRAMES: Channel<CriticalSectionRawMutex, ModuleFrame, 4> = Channel::new();

/// Packs switch positions for CH6-CH13 and arming. Slots past the
/// configured counts read as absent (center).
pub fn publish_switches<const N2: usize, const N3: usize>(
    switches: &Switches<N2, N3>,
    two_pos_count: u8,
    three_pos_count: u8,
) {
    let mut packed = 0u32;
    for (slot, position) in switches
        .two_pos
        .iter()
        .take(usize::from(two_pos_count).min(4))
        .enumerate()
    {
        let code = match position {
            TwoPosSwitchPosition::Low => crsf::SWITCH_LOW,
            TwoPosSwitchPosition::High => crsf::SWITCH_HIGH,
        };
        packed |= u32::from(code) << (slot * 2);
    }
    for (index, position) in switches
        .three_pos
        .iter()
        .take(usize::from(three_pos_count).min(4))
        .enumerate()
    {
        let code = match position {
            ThreePosSwitchPosition::Low => crsf::SWITCH_LOW,
            ThreePosSwitchPosition::Middle => crsf::SWITCH_MIDDLE,
            ThreePosSwitchPosition::High => crsf::SWITCH_HIGH,
        };
        packed |= u32::from(code) << ((4 + index) * 2);
    }
    SWITCHES.store(packed, Ordering::Relaxed);
}

/// Snapshot for the ELRS status page.
pub fn link_state() -> LinkState {
    let period = MODULE_PERIOD_US.load(Ordering::Relaxed);
    let sync_fresh = timer_now().wrapping_sub(SYNC_AT.load(Ordering::Relaxed)) < SYNC_VALID_US;
    let lq = LINK_LQ.load(Ordering::Relaxed);
    let stats_fresh =
        timer_now().wrapping_sub(LINK_AT.load(Ordering::Relaxed)) < LINK_STATS_VALID_US;
    LinkState {
        module_alive: MODULE_ALIVE.load(Ordering::Relaxed),
        connected: stats_fresh && lq != 0,
        lq,
        rssi: LINK_RSSI.load(Ordering::Relaxed),
        rate_hz: match period {
            0 => 0,
            _ if !sync_fresh => 0,
            period => (1_000_000 / period) as u16,
        },
        baud: BAUD.load(Ordering::Relaxed),
        arm: match ARM_STATE.load(Ordering::Relaxed) {
            1 => ArmState::Armed,
            2 => ArmState::NoSwitch,
            3 => ArmState::Blocked,
            _ => ArmState::Disarmed,
        },
    }
}

// ── Send interrupt ───────────────────────────────────────────────────────────

#[inline(always)]
fn timer_now() -> u32 {
    pac::TIMER0.timerawl().read()
}

#[inline(always)]
fn is_past(now: u32, at: u32) -> bool {
    now.wrapping_sub(at) as i32 >= 0
}

#[inline(always)]
fn stick_mode() -> StickMode {
    match STICK_MODE.load(Ordering::Relaxed) {
        0 => StickMode::Mode1,
        2 => StickMode::Mode3,
        3 => StickMode::Mode4,
        _ => StickMode::Mode2,
    }
}

#[inline(always)]
fn write_fifo(bytes: &[u8]) {
    for &byte in bytes {
        pac::UART0.uartdr().write(|w| w.set_data(byte));
    }
}

#[inline(always)]
fn next_period(now: u32) -> u32 {
    let module = MODULE_PERIOD_US.load(Ordering::Relaxed);
    if module == 0 || now.wrapping_sub(SYNC_AT.load(Ordering::Relaxed)) >= SYNC_VALID_US {
        return DEFAULT_PERIOD_US.load(Ordering::Relaxed);
    }
    let lag = PENDING_LAG_US.swap(0, Ordering::Relaxed);
    let (period, remaining) = crsf::next_period(module, lag);
    if remaining != 0 {
        PENDING_LAG_US.fetch_add(remaining, Ordering::Relaxed);
    }
    period
}

#[inline(always)]
fn send(now: u32) {
    let count = crate::tasks::adc::stick_publish_count();
    if count != LAST_STICK_COUNT.load(Ordering::Relaxed) {
        LAST_STICK_COUNT.store(count, Ordering::Relaxed);
        LAST_FRESH.store(now, Ordering::Relaxed);
    }
    let stale = now.wrapping_sub(LAST_FRESH.load(Ordering::Relaxed)) > STALE_US;
    if stale {
        ARMED.store(false, Ordering::Relaxed);
        if !IN_FAULT.swap(true, Ordering::Relaxed) {
            FAULT_SINCE.store(now, Ordering::Relaxed);
        }
        if now.wrapping_sub(FAULT_SINCE.load(Ordering::Relaxed)) > FAULT_DISARM_US {
            // Silent: module watchdog stops RF, receiver failsafe follows.
            FAULT_SILENT.fetch_add(1, Ordering::Relaxed);
            return;
        }
    } else {
        IN_FAULT.store(false, Ordering::Relaxed);
    }

    if !pac::UART0.uartfr().read().txfe() {
        // Previous frame still on the wire: baud too low for this period.
        TX_BUSY.fetch_add(1, Ordering::Relaxed);
        return;
    }

    let armed = ARMED.load(Ordering::Relaxed);
    let control_len = CONTROL.len.load(Ordering::Acquire);
    if !armed && control_len != 0 {
        // SAFETY: len != 0 hands the buffer to this handler until cleared.
        let bytes = unsafe { &*CONTROL.bytes.get() };
        write_fifo(&bytes[..usize::from(control_len).min(MAX_TX_FRAME)]);
        CONTROL.len.store(0, Ordering::Release);
        CONTROL_FRAMES.fetch_add(1, Ordering::Relaxed);
        return;
    }

    let mut channels = crsf::channels_from_axes(stick_mode(), crate::tasks::adc::hid_axes());
    crsf::set_aux_channels(&mut channels, armed, SWITCHES.load(Ordering::Relaxed));
    if stale {
        channels[2] = CHANNEL_MIN;
    }
    write_fifo(&crsf::encode_channels(&channels, STATUS_ARM_ON_CH5));
    CHANNEL_FRAMES.fetch_add(1, Ordering::Relaxed);
}

/// TIMER0 alarm 1, enabled on core 1 only. RAM-resident so a send never waits
/// on an XIP flash-cache miss.
#[allow(non_snake_case)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".data.ramfunc")]
unsafe extern "C" fn TIMER0_IRQ_1() {
    pac::TIMER0.intr().write(|w| w.set_alarm(1, true));
    let now = timer_now();
    let target = TARGET.load(Ordering::Relaxed);
    let late = if is_past(now, target) {
        now.wrapping_sub(target)
    } else {
        0
    };
    LATE_MAX_US.fetch_max(late, Ordering::Relaxed);
    LATE_SUM_US.fetch_add(late, Ordering::Relaxed);
    LATE_COUNT.fetch_add(1, Ordering::Relaxed);
    if late >= 100 {
        LATE_OVER_100.fetch_add(1, Ordering::Relaxed);
    }

    send(now);

    let period = next_period(now);
    LAST_PERIOD_US.store(period, Ordering::Relaxed);
    let mut next = target.wrapping_add(period);
    while is_past(timer_now(), next) {
        next = next.wrapping_add(period);
        MISSED_PERIODS.fetch_add(1, Ordering::Relaxed);
    }
    TARGET.store(next, Ordering::Relaxed);
    pac::TIMER0.alarm(1).write_value(next);
    if is_past(timer_now(), next) {
        // Passed while arming: the compare already went by.
        embassy_rp::interrupt::TIMER0_IRQ_1.pend();
    }
}

/// Starts the send interrupt. Call on core 1, after the board configured
/// UART0, before core 1's executors start.
pub fn start_tx_timer() {
    let now = timer_now();
    LAST_FRESH.store(now, Ordering::Relaxed);
    let first = now.wrapping_add(DEFAULT_PERIOD_US.load(Ordering::Relaxed));
    TARGET.store(first, Ordering::Relaxed);
    pac::TIMER0.intr().write(|w| w.set_alarm(1, true));
    pac::TIMER0.inte().modify(|w| w.set_alarm(1, true));
    pac::TIMER0.alarm(1).write_value(first);
    embassy_rp::interrupt::TIMER0_IRQ_1.set_priority(Priority::P0);
    // SAFETY: handler above touches only UART0 TX FIFO, TIMER0 alarm 1 and
    // this module's atomics.
    unsafe { embassy_rp::interrupt::TIMER0_IRQ_1.enable() };
}

// ── Receive worker ───────────────────────────────────────────────────────────

#[repr(C, align(2048))]
struct RxRing([u8; RX_RING_BYTES]);
const _: () = assert!(core::mem::align_of::<RxRing>() == RX_RING_BYTES);

static mut RX_RING: RxRing = RxRing([0; RX_RING_BYTES]);

/// UART0 RX FIFO → ring, forever. DMA never completes; ring_size wraps the
/// write address.
fn start_rx_dma(dma: &dma::Channel<'static>) -> usize {
    let base = core::ptr::addr_of_mut!(RX_RING) as usize;
    pac::UART0.uartdmacr().modify(|w| w.set_rxdmae(true));
    let regs = dma.regs();
    regs.read_addr()
        .write_value(pac::UART0.uartdr().as_ptr() as u32);
    regs.write_addr().write_value(base as u32);
    regs.trans_count().write(|w| {
        w.set_mode(TransCountMode::ENDLESS);
        w.set_count(RX_RING_BYTES as u32);
    });
    regs.ctrl_trig().write(|w| {
        w.set_treq_sel(TreqSel::UART0_RX);
        w.set_data_size(DataSize::SIZE_BYTE);
        w.set_incr_read(false);
        w.set_incr_write(true);
        w.set_chain_to(8);
        w.set_ring_size(RX_RING_BYTES.trailing_zeros() as u8);
        w.set_ring_sel(true);
        w.set_en(true);
    });
    base
}

#[derive(Default)]
struct Link {
    last_rx: Option<Instant>,
    have_info: bool,
}

impl Link {
    fn on_frame(&mut self, frame: &[u8], now: Instant) {
        self.last_rx = Some(now);
        RX_FRAMES.fetch_add(1, Ordering::Relaxed);
        match crsf::decode(frame) {
            Message::Timing {
                period_us,
                offset_us,
            } => {
                MODULE_PERIOD_US.store(period_us, Ordering::Relaxed);
                SYNC_AT.store(timer_now(), Ordering::Relaxed);
                PENDING_LAG_US.store(offset_us, Ordering::Relaxed);
            }
            Message::LinkStats(stats) => {
                LINK_LQ.store(stats.uplink_lq, Ordering::Relaxed);
                LINK_RSSI.store(stats.uplink_rssi[0], Ordering::Relaxed);
                LINK_AT.store(timer_now(), Ordering::Relaxed);
            }
            Message::DeviceInfo(info) if info.origin == ADDR_MODULE => {
                forward(frame);
                let (major, minor, rev) = info.version;
                MODULE_VERSION.store(
                    u32::from(major) << 16 | u32::from(minor) << 8 | u32::from(rev),
                    Ordering::Relaxed,
                );
                defmt::info!(
                    "CRSF module {=[u8]:a} elrs={} v{}.{}.{} fields={}",
                    info.name,
                    info.is_elrs,
                    major,
                    minor,
                    rev,
                    info.field_count
                );
                self.have_info = true;
            }
            Message::ParamEntry { .. } | Message::ElrsStatus { .. } => forward(frame),
            _ => {}
        }
    }
}

fn forward(frame: &[u8]) {
    let mut out = ModuleFrame {
        len: frame.len().min(MAX_FRAME) as u8,
        bytes: [0; MAX_FRAME],
    };
    out.bytes[..usize::from(out.len)].copy_from_slice(&frame[..usize::from(out.len)]);
    let _ = MODULE_FRAMES.try_send(out);
}

/// Throttle channel as the send path would encode it.
fn throttle() -> u16 {
    crsf::channels_from_axes(stick_mode(), crate::tasks::adc::hid_axes())[2]
}

fn apply_settings(uart: &mut Uart<'static, Blocking>) -> bool {
    STICK_MODE.store(
        get_cached_global_settings().stick_mode as u8,
        Ordering::Relaxed,
    );
    let baud = get_cached_elrs_settings().baud.hz();
    if BAUD.swap(baud, Ordering::Relaxed) == baud {
        return false;
    }
    uart.set_baudrate(baud);
    DEFAULT_PERIOD_US.store(crsf::default_period_us(baud), Ordering::Relaxed);
    true
}

#[embassy_executor::task]
#[allow(clippy::manual_async_fn)]
pub fn crsf_task(
    handle: &'static TaskHandle,
    resources: CrsfResources,
) -> impl Future<Output = ()> + Send {
    crsf_task_impl(handle, resources)
}

async fn crsf_task_impl(handle: &'static TaskHandle, resources: CrsfResources) {
    let CrsfResources { mut uart, dma } = resources;
    // Channel::new enables the DMA IRQ on the calling core; do it while still
    // boot-pinned to core 0.
    let dma = dma::Channel::new(dma, crate::Irqs);
    let base = start_rx_dma(&dma);
    // SAFETY: task wrapper return type proves complete future is Send.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let mut consumed = 0usize;
    let mut parser = Parser::new();
    let mut link = Link::default();
    let mut send_model_id = false;
    let mut next_ping = Instant::now();
    let mut polls = 0u32;
    let mut arming = Arming::new();
    apply_settings(&mut uart);

    periodic_task!(handle = handle, interval_us = RX_POLL_US, {
        let now = Instant::now();
        polls = polls.wrapping_add(1);
        if polls.is_multiple_of(50) && apply_settings(&mut uart) {
            // Module re-autobauds; treat as fresh connection.
            parser = Parser::new();
            link = Link::default();
        }

        let produced = (dma.write_addr() as usize).wrapping_sub(base) % RX_RING_BYTES;
        let mut chunk = [0u8; 64];
        while consumed != produced {
            let mut n = 0;
            while consumed != produced && n < chunk.len() {
                // SAFETY: DMA owns the ring; read each byte once, volatile.
                chunk[n] = unsafe {
                    core::ptr::read_volatile(
                        core::ptr::addr_of!(RX_RING.0).cast::<u8>().add(consumed),
                    )
                };
                consumed = (consumed + 1) % RX_RING_BYTES;
                n += 1;
            }
            parser.feed(&chunk[..n], |frame| link.on_frame(frame, now));
        }
        RX_CRC_ERRORS.store(parser.crc_errors, Ordering::Relaxed);

        let switch_on = get_cached_elrs_settings()
            .arm_switch
            .is_on(SWITCHES.load(Ordering::Relaxed));
        let was_armed = arming.armed();
        let state = arming.update(switch_on, throttle(), ARMED.load(Ordering::Relaxed));
        if arming.armed() != was_armed {
            ARMED.store(arming.armed(), Ordering::Relaxed);
        }
        ARM_STATE.store(
            match state {
                ArmState::Disarmed => 0,
                ArmState::Armed => 1,
                ArmState::NoSwitch => 2,
                ArmState::Blocked => 3,
            },
            Ordering::Relaxed,
        );

        let alive = link
            .last_rx
            .is_some_and(|at| now.duration_since(at) < Duration::from_millis(MODULE_ALIVE_MS));
        if alive && !MODULE_ALIVE.load(Ordering::Relaxed) {
            // Module (re)appeared: restore its per-model settings first.
            send_model_id = true;
            link.have_info = false;
        }
        MODULE_ALIVE.store(alive, Ordering::Relaxed);

        if send_model_id {
            if try_queue_control(&TxFrame::model_id(get_cached__selection().profiles)) {
                send_model_id = false;
                next_ping = now;
            }
        } else if alive
            && !link.have_info
            && now >= next_ping
            && try_queue_control(&TxFrame::ping())
        {
            next_ping = now + Duration::from_millis(PING_RETRY_MS);
        }
    });
}

/// One DIAG line; resets windowed lateness counters.
#[cfg(feature = "diagnostics")]
pub fn log_diag(seq: u32) {
    let count = LATE_COUNT.swap(0, Ordering::Relaxed);
    let sum = LATE_SUM_US.swap(0, Ordering::Relaxed);
    let version = MODULE_VERSION.load(Ordering::Relaxed);
    defmt::info!(
        "DIAG crsf seq={} baud={} period_us={} module_period_us={} late_max_us={} late_avg_us={} late_over_100={} sends={} missed={} channel_frames={} control_frames={} tx_busy={} fault_silent={} rx_frames={} rx_crc_errors={} alive={} module_v={}.{}.{} lq={} rssi=-{} armed={}",
        seq,
        BAUD.load(Ordering::Relaxed),
        LAST_PERIOD_US.load(Ordering::Relaxed),
        MODULE_PERIOD_US.load(Ordering::Relaxed),
        LATE_MAX_US.swap(0, Ordering::Relaxed),
        sum.checked_div(count).unwrap_or(0),
        LATE_OVER_100.swap(0, Ordering::Relaxed),
        count,
        MISSED_PERIODS.swap(0, Ordering::Relaxed),
        CHANNEL_FRAMES.swap(0, Ordering::Relaxed),
        CONTROL_FRAMES.swap(0, Ordering::Relaxed),
        TX_BUSY.swap(0, Ordering::Relaxed),
        FAULT_SILENT.swap(0, Ordering::Relaxed),
        RX_FRAMES.swap(0, Ordering::Relaxed),
        RX_CRC_ERRORS.load(Ordering::Relaxed),
        MODULE_ALIVE.load(Ordering::Relaxed),
        (version >> 16) as u8,
        (version >> 8) as u8,
        version as u8,
        LINK_LQ.load(Ordering::Relaxed),
        LINK_RSSI.load(Ordering::Relaxed),
        ARMED.load(Ordering::Relaxed)
    );
}
