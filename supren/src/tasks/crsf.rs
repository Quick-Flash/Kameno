/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! CRSF link to an ExpressLRS transmitter (receiver flashed RX-as-TX,
//! full-duplex) through the board-selected transport. See `docs/elrs-repo-review.md`.
//!
//! Send path avoids Embassy's timer queue: one wake there routes through
//! core 0's alarm ISR, the global critical section and a cross-core hop
//! (ADC measured 74-124 µs lateness that way; ELRS sync margin is 100 µs).
//! The board supplies a direct deadline interrupt and a nonblocking whole-frame
//! sender. The handler encodes the newest sticks. One frame per
//! period: control frames replace channels, as EdgeTX does.
//!
//! Receive path: endless DMA ring, drained by a normal worker that parses
//! frames, feeds timing sync to the handler, runs module lifecycle and
//! arming, and forwards configuration frames to the display task's ELRS menu.
//!
//! Arming always rides CH5 (status byte flag `ARM_ON_CH5`), which ELRS 3 and
//! 4 both honor; the active profile's CH5 source is the arm switch. Its
//! channel map (`ChannelMap`) routes sticks and switches to the rest.

use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, Ordering};

use crate::boards::CrsfTransport;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Instant};
use supren_core::crsf::{
    self, ADDR_MODULE, ArmState, Arming, CHANNEL_MIN, LinkState, MAX_FRAME, Message, Parser,
    STATUS_ARM_ON_CH5, TxFrame,
};
use supren_core::crsf_link::{
    ArmLatch, ControlFrame, ControlSlot, Session, Transport, inputs_fresh,
};
use supren_core::io::Switches;
use supren_core::settings::{ChannelSource, MAPPED_CHANNELS, StickMode};
use supren_core::{ThreePosSwitchPosition, TwoPosSwitchPosition};
use task_runtime::periodic_task;
use task_runtime::task_handle::TaskHandle;

use crate::board_settings::{
    get_cached__selection, get_cached_active_profiles, get_cached_elrs_settings,
    get_cached_global_settings,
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

const RX_POLL_US: u64 = 2000;
const _: () = assert!(
    CrsfTransport::MAX_FRAME_BYTES >= crsf::MAX_TX_FRAME
        && CrsfTransport::MAX_FRAME_BYTES >= crsf::CHANNELS_FRAME_LEN
);

static ARM: ArmLatch = ArmLatch::new();
/// Switch positions, `crsf::SWITCH_SLOTS` packing. Written by the expander task.
static SWITCHES: AtomicU32 = AtomicU32::new(0);
static ARM_STATE: AtomicU8 = AtomicU8::new(0);

static STICK_MODE: AtomicU8 = AtomicU8::new(StickMode::Mode2 as u8);
/// Active profile's channel map, `crsf::pack_map`, CH1-CH8 then CH9-CH16.
static MAP_LO: AtomicU32 = AtomicU32::new(0);
static MAP_HI: AtomicU32 = AtomicU32::new(0);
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

static CONTROL: ControlSlot = ControlSlot::new();
static SESSION: AtomicU32 = AtomicU32::new(1);
static MODEL_SENT: AtomicU32 = AtomicU32::new(0);
static READY: AtomicBool = AtomicBool::new(false);
static SWITCH_AT: AtomicU32 = AtomicU32::new(0);
static HAVE_SWITCHES: AtomicBool = AtomicBool::new(false);
static WORKER_AT: AtomicU32 = AtomicU32::new(0);
#[derive(Clone, Copy)]
pub struct MenuRequest {
    pub frame: TxFrame,
    pub session: u32,
}
pub static MENU_REQUESTS: Channel<CriticalSectionRawMutex, MenuRequest, 1> = Channel::new();
pub fn menu_session() -> Option<u32> {
    (READY.load(Ordering::Acquire) && !ARM.armed() && !IN_FAULT.load(Ordering::Relaxed))
        .then(|| SESSION.load(Ordering::Acquire))
}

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

static RX_DISCONTINUITIES: AtomicU32 = AtomicU32::new(0);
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
    pub session: u32,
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
    fresh: bool,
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
    if fresh {
        SWITCH_AT.store(timer_now(), Ordering::Release);
        HAVE_SWITCHES.store(true, Ordering::Release);
    }
}

/// Switch positions, `crsf::SWITCH_SLOTS` packing, for the channels page.
pub fn switches() -> u32 {
    SWITCHES.load(Ordering::Relaxed)
}

/// Publishes the active profile's channel map to the send interrupt.
fn store_map() {
    let packed = crsf::pack_map(&get_cached_active_profiles().channels.sources());
    MAP_LO.store(packed as u32, Ordering::Relaxed);
    MAP_HI.store((packed >> 32) as u32, Ordering::Relaxed);
}

#[inline(always)]
fn channel_map() -> [ChannelSource; MAPPED_CHANNELS] {
    crsf::unpack_map(
        u64::from(MAP_LO.load(Ordering::Relaxed)) | u64::from(MAP_HI.load(Ordering::Relaxed)) << 32,
    )
}

/// Snapshot for the ELRS status page.
pub fn link_state() -> LinkState {
    let period = MODULE_PERIOD_US.load(Ordering::Relaxed);
    let sync_fresh = timer_now().wrapping_sub(SYNC_AT.load(Ordering::Relaxed)) < SYNC_VALID_US;
    let lq = LINK_LQ.load(Ordering::Relaxed);
    let stats_fresh =
        timer_now().wrapping_sub(LINK_AT.load(Ordering::Relaxed)) < LINK_STATS_VALID_US;
    LinkState {
        session: SESSION.load(Ordering::Acquire),
        ready: READY.load(Ordering::Acquire),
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
    CrsfTransport::now_us()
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
    let switches_at = HAVE_SWITCHES
        .load(Ordering::Acquire)
        .then(|| SWITCH_AT.load(Ordering::Acquire));
    let stale = !inputs_fresh(
        now,
        LAST_FRESH.load(Ordering::Relaxed),
        WORKER_AT.load(Ordering::Acquire),
        switches_at,
        STALE_US,
    );
    if stale {
        if !IN_FAULT.swap(true, Ordering::Relaxed) {
            ARM.inhibit();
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

    if !CrsfTransport::tx_ready() {
        // Previous frame still on the wire: baud too low for this period.
        TX_BUSY.fetch_add(1, Ordering::Relaxed);
        return;
    }

    let armed = !stale && READY.load(Ordering::Acquire) && ARM.armed();
    if !stale
        && !armed
        && let Some(lease) = CONTROL.claim()
    {
        let control = lease.frame();
        if control.session != SESSION.load(Ordering::Acquire) {
            lease.finish(true);
        } else if CrsfTransport::try_send(control.frame.as_bytes()) {
            if control.model {
                MODEL_SENT.store(control.session, Ordering::Release);
            }
            CONTROL_FRAMES.fetch_add(1, Ordering::Relaxed);
            lease.finish(true);
            return;
        } else {
            lease.finish(false);
        }
    }

    let mut sticks = crsf::stick_channels(stick_mode(), crate::tasks::adc::hid_axes());
    if stale {
        sticks[2] = CHANNEL_MIN;
    }
    let channels = crsf::map_channels(
        &channel_map(),
        sticks,
        armed,
        SWITCHES.load(Ordering::Relaxed),
    );
    if CrsfTransport::try_send(&crsf::encode_channels(&channels, STATUS_ARM_ON_CH5)) {
        CHANNEL_FRAMES.fetch_add(1, Ordering::Relaxed);
    } else {
        TX_BUSY.fetch_add(1, Ordering::Relaxed);
    }
}

#[inline(always)]
pub fn on_tx_deadline() -> u32 {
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
    next
}
pub fn init_tx_deadline() -> u32 {
    let now = timer_now();
    LAST_FRESH.store(now, Ordering::Relaxed);
    WORKER_AT.store(now, Ordering::Release);
    let period = crsf::default_period_us(get_cached_elrs_settings().baud.hz());
    DEFAULT_PERIOD_US.store(period, Ordering::Relaxed);
    STICK_MODE.store(
        get_cached_global_settings().stick_mode as u8,
        Ordering::Relaxed,
    );
    store_map();
    let first = now.wrapping_add(period);
    TARGET.store(first, Ordering::Relaxed);
    first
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
        session: SESSION.load(Ordering::Acquire),
        len: frame.len().min(MAX_FRAME) as u8,
        bytes: [0; MAX_FRAME],
    };
    out.bytes[..usize::from(out.len)].copy_from_slice(&frame[..usize::from(out.len)]);
    let _ = MODULE_FRAMES.try_send(out);
}

/// Throttle stick as the send path would encode it.
fn throttle() -> u16 {
    crsf::stick_channels(stick_mode(), crate::tasks::adc::hid_axes())[2]
}

/// The active profile's arm switch: the source of CH5.
fn arm_source() -> ChannelSource {
    get_cached_active_profiles().channels.ch5
}

fn apply_settings(transport: &mut CrsfTransport) -> bool {
    STICK_MODE.store(
        get_cached_global_settings().stick_mode as u8,
        Ordering::Relaxed,
    );
    store_map();
    let baud = get_cached_elrs_settings().baud.hz();
    if BAUD.load(Ordering::Relaxed) == baud {
        return false;
    }
    // Inhibit before releasing the backend's UART lock at the new baud,
    // including retries while an older frame is still on the wire.
    READY.store(false, Ordering::Release);
    ARM.inhibit();
    if !transport.set_baudrate(baud) {
        return false;
    }
    BAUD.store(baud, Ordering::Relaxed);
    DEFAULT_PERIOD_US.store(crsf::default_period_us(baud), Ordering::Relaxed);
    true
}

#[allow(clippy::manual_async_fn)]
pub fn crsf_task(
    handle: &'static TaskHandle,
    transport: CrsfTransport,
) -> impl Future<Output = ()> + Send {
    crsf_task_impl(handle, transport)
}

async fn crsf_task_impl(handle: &'static TaskHandle, mut transport: CrsfTransport) {
    // Backend resources and DMA IRQs were initialized on the boot core.
    unsafe { embassy_executor::raw::release_boot_pin().await };
    let mut parser = Parser::new();
    let mut link = Link::default();
    let mut session = Session::new();
    let mut pending_menu: Option<MenuRequest> = None;
    let mut next_ping = Instant::now();
    let mut arm_switch = arm_source();
    let mut fault_epoch = ARM.epoch();
    let mut arming = Arming::new();
    apply_settings(&mut transport);

    periodic_task!(handle = handle, interval_us = RX_POLL_US, {
        let now = Instant::now();
        WORKER_AT.store(timer_now(), Ordering::Release);
        let baud_changed = apply_settings(&mut transport);
        if baud_changed {
            parser = Parser::new();
            link = Link::default();
        }
        transport.receive(|bytes| match bytes {
            Ok(bytes) => parser.feed(bytes, |frame| link.on_frame(frame, now)),
            Err(()) => {
                parser = Parser::new();
                RX_DISCONTINUITIES.fetch_add(1, Ordering::Relaxed);
            }
        });
        RX_CRC_ERRORS.store(parser.crc_errors, Ordering::Relaxed);

        let alive = link
            .last_rx
            .is_some_and(|at| now.duration_since(at) < Duration::from_millis(MODULE_ALIVE_MS));
        let model = get_cached__selection().profiles;
        if session.update(model, alive, baud_changed) {
            READY.store(false, Ordering::Release);
            ARM.inhibit();
            SESSION.store(session.generation, Ordering::Release);
            link.have_info = false;
            MODULE_PERIOD_US.store(0, Ordering::Relaxed);
            PENDING_LAG_US.store(0, Ordering::Relaxed);
            LINK_LQ.store(0, Ordering::Relaxed);
            pending_menu = None;
            while MENU_REQUESTS.try_receive().is_ok() {}
            next_ping = now;
        }
        MODULE_ALIVE.store(alive, Ordering::Relaxed);
        let settings = get_cached_elrs_settings();
        let ready = settings.baud.hz() == BAUD.load(Ordering::Relaxed)
            && session.ready(MODEL_SENT.load(Ordering::Acquire), link.have_info);
        if arm_switch != arm_source() {
            arming.inhibit();
            arm_switch = arm_source();
        }
        READY.store(ready, Ordering::Release);
        let switches_fresh = HAVE_SWITCHES.load(Ordering::Acquire)
            && timer_now().wrapping_sub(SWITCH_AT.load(Ordering::Acquire)) < STALE_US;
        let switch_on = arm_switch.is_on(SWITCHES.load(Ordering::Relaxed));
        let observed_fault = ARM.epoch();
        if observed_fault != fault_epoch {
            arming.inhibit();
            fault_epoch = observed_fault;
        }
        let state = if !ready || !switches_fresh || IN_FAULT.load(Ordering::Relaxed) {
            arming.inhibit();
            ArmState::Blocked
        } else {
            arming.update(switch_on, throttle(), ARM.armed())
        };
        ARM.publish(arming.armed(), observed_fault);
        ARM_STATE.store(
            match state {
                ArmState::Disarmed => 0,
                ArmState::Armed => 1,
                ArmState::NoSwitch => 2,
                ArmState::Blocked => 3,
            },
            Ordering::Relaxed,
        );
        if alive && MODEL_SENT.load(Ordering::Acquire) != session.generation {
            let _ = CONTROL.try_queue(ControlFrame {
                frame: TxFrame::model_id(model),
                session: session.generation,
                model: true,
            });
        } else if alive && !link.have_info && now >= next_ping {
            if CONTROL.try_queue(ControlFrame {
                frame: TxFrame::ping(),
                session: session.generation,
                model: false,
            }) {
                next_ping = now + Duration::from_millis(PING_RETRY_MS);
            }
        } else if ready && !arming.armed() {
            if pending_menu.is_none() {
                pending_menu = MENU_REQUESTS.try_receive().ok();
            }
            if let Some(request) = pending_menu
                && (request.session != session.generation
                    || CONTROL.try_queue(ControlFrame {
                        frame: request.frame,
                        session: request.session,
                        model: false,
                    }))
            {
                pending_menu = None;
            }
        } else if arming.armed() {
            pending_menu = None;
            while MENU_REQUESTS.try_receive().is_ok() {}
            CONTROL.consume_if(|_| true);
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
        "DIAG crsf seq={} baud={} period_us={} module_period_us={} late_max_us={} late_avg_us={} late_over_100={} sends={} missed={} channel_frames={} control_frames={} tx_busy={} fault_silent={} rx_frames={} rx_crc_errors={} rx_discontinuities={} alive={} module_v={}.{}.{} lq={} rssi=-{} armed={}",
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
        RX_DISCONTINUITIES.swap(0, Ordering::Relaxed),
        MODULE_ALIVE.load(Ordering::Relaxed),
        (version >> 16) as u8,
        (version >> 8) as u8,
        version as u8,
        LINK_LQ.load(Ordering::Relaxed),
        LINK_RSSI.load(Ordering::Relaxed),
        ARM.armed()
    );
}
