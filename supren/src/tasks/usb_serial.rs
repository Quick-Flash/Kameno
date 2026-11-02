/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embassy_rp::Peri;
use embassy_rp::usb::{Driver, InterruptHandler};
use embassy_usb::class::cdc_acm::{CdcAcmClass, State};
use embassy_usb::class::hid::{Config as HidConfig, HidBootProtocol, HidSubclass, HidWriter};
use embassy_usb::{Builder, Config};
use static_cell::StaticCell;
use task_runtime::event_task;
use task_runtime::task_handle::TaskHandle;

use supren_protocol::{
    codec::{
        ERROR_MAX_SIZE, decode_request, encode_enter_mass_storage_resp, encode_error,
        encode_exit_mass_storage_resp, encode_file_entry, encode_file_list_done,
        encode_file_status_resp, encode_list_subs_resp, encode_reset_all_resp, encode_sub_resp,
        encode_sync_resp,
    },
    frame::{CobsDecoder, MAX_FRAME_SIZE, decode_frame},
    messages::{ErrorCode, MessageType},
    session::{
        AppDispatch, FrameTransport, MAX_SUBS, Subs, handle_single_request, send_frame,
        stream_all_settings, stream_schema,
    },
};

use core::sync::atomic::{AtomicU32, Ordering};
use embassy_time::Instant;

use crate::board_settings::{get_cached_active_profiles, update_and_queue_profiles};
use crate::protocol_handler::{SuprenApp, send_all_instances, send_all_telemetry, send_task_stats};
use crate::tasks::adc::hid_axes;
use crate::tasks::file_ops::{FileOpReply, FileOpRequest, request_file_op};
use crate::tasks::mcp23017::IO_STATE;

const HID_REPORT_SIZE: usize = 12;
// 1ms = bInterval 1 frame, the fastest a Full-Speed USB device can be
// polled (this board's USB is FS-only, no microframes). Matches the stick
// sampler's existing 1kHz cadence (see adc.rs's SAMPLE_BLOCK) instead of
// throwing 9 of every 10 fresh samples away on a slower resend tick.
const HID_POLL_INTERVAL_MS: u64 = 1;
const HID_REPORT_DESCRIPTOR: &[u8] = &[
    0x05, 0x01, // Usage Page (Generic Desktop)
    0x09, 0x05, // Usage (Game Pad)
    0xA1, 0x01, // Collection (Application)
    0x09, 0x30, //   Usage (X)
    0x09, 0x31, //   Usage (Y)
    0x09, 0x32, //   Usage (Z)
    0x09, 0x35, //   Usage (Rz)
    0x16, 0x00, 0x80, //   Logical Minimum (-32768)
    0x26, 0xFF, 0x7F, //   Logical Maximum (32767)
    0x75, 0x10, //   Report Size (16)
    0x95, 0x04, //   Report Count (4)
    0x81, 0x02, //   Input (Data,Var,Abs)
    0x05, 0x09, //   Usage Page (Button)
    0x19, 0x01, //   Usage Minimum (1)
    0x29, 0x20, //   Usage Maximum (32)
    0x15, 0x00, //   Logical Minimum (0)
    0x25, 0x01, //   Logical Maximum (1)
    0x75, 0x01, //   Report Size (1)
    0x95, 0x20, //   Report Count (32)
    0x81, 0x02, //   Input (Data,Var,Abs)
    0xC0, // End Collection
];
const TRIM_STEP: i16 = 2;
static HID_BUTTONS: AtomicU32 = AtomicU32::new(0);

pub fn hid_buttons() -> u32 {
    HID_BUTTONS.load(Ordering::Acquire)
}

/// Records the buttons for the HID page and the next report.
pub fn publish_hid_buttons(
    state: &supren_core::RadioIOState<
        { crate::board_settings::TWO_POS_SWITCH_MAX_COUNT },
        { crate::board_settings::THREE_POS_SWITCH_MAX_COUNT },
    >,
) {
    HID_BUTTONS.store(gamepad_buttons(state), Ordering::Release);
}

fn apply_trim(action: supren_core::io::TrimButtonAction, offset: &mut i16, direction: i16) -> bool {
    if matches!(
        action,
        supren_core::io::TrimButtonAction::Pressed
            | supren_core::io::TrimButtonAction::Held
            | supren_core::io::TrimButtonAction::HeldRepeating
    ) {
        *offset = offset
            .saturating_add(direction * TRIM_STEP)
            .clamp(-100, 100);
        return true;
    }
    false
}

fn gamepad_buttons(
    state: &supren_core::RadioIOState<
        { crate::board_settings::TWO_POS_SWITCH_MAX_COUNT },
        { crate::board_settings::THREE_POS_SWITCH_MAX_COUNT },
    >,
) -> u32 {
    let raw = state.ui.raw;
    let mut buttons = u32::from(raw.left)
        | (u32::from(raw.up) << 1)
        | (u32::from(raw.right) << 2)
        | (u32::from(raw.down) << 3)
        | (u32::from(raw.center) << 4)
        | (u32::from(raw.a) << 5)
        | (u32::from(raw.b) << 6)
        | (u32::from(raw.x) << 7)
        | (u32::from(raw.y) << 8)
        | (u32::from(raw.start) << 9)
        | (u32::from(raw.back) << 10);
    for (index, position) in state.switches.two_pos[..usize::from(
        crate::board_settings::get_cached_hardware_settings()
            .io_config
            .two_pos_count
            .min(state.switches.two_pos.len() as u8),
    )]
        .iter()
        .enumerate()
    {
        if matches!(position, supren_core::TwoPosSwitchPosition::High) {
            buttons |= 1 << (11 + index);
        }
    }
    let mut bit = 11
        + usize::from(
            crate::board_settings::get_cached_hardware_settings()
                .io_config
                .two_pos_count,
        );
    let three_pos_count = usize::from(
        crate::board_settings::get_cached_hardware_settings()
            .io_config
            .three_pos_count
            .min(state.switches.three_pos.len() as u8),
    );
    for position in &state.switches.three_pos[..three_pos_count] {
        match position {
            supren_core::ThreePosSwitchPosition::High => buttons |= 1 << bit,
            supren_core::ThreePosSwitchPosition::Low => buttons |= 1 << (bit + 1),
            supren_core::ThreePosSwitchPosition::Middle => {}
        }
        bit += 2;
    }
    buttons
}

fn encode_gamepad_report(
    axes: [i16; 4],
    trim_offsets: [i16; 4],
    buttons: u32,
) -> [u8; HID_REPORT_SIZE] {
    let mut report = [0; HID_REPORT_SIZE];
    for (index, axis) in axes.iter().enumerate() {
        let trimmed = i32::from(*axis) + i32::from(trim_offsets[index]) * 327;
        report[index * 2..index * 2 + 2]
            .copy_from_slice(&(trimmed.clamp(-32767, 32767) as i16).to_le_bytes());
    }
    report[8..12].copy_from_slice(&buttons.to_le_bytes());
    report
}

async fn run_hid<'d, D: embassy_usb::driver::Driver<'d>>(
    mut writer: HidWriter<'d, D, HID_REPORT_SIZE>,
) {
    let profile = get_cached_active_profiles();
    let mut trim_offsets = [
        profile.trim_offsets.roll,
        profile.trim_offsets.pitch,
        profile.trim_offsets.yaw,
        profile.trim_offsets.throttle,
    ];
    let mut buttons = 0;
    let mut save_deadline = None;

    loop {
        writer.ready().await;
        let mut last_report = None;
        loop {
            use embassy_futures::select::{Either, select};
            match select(
                IO_STATE.wait(),
                embassy_time::Timer::after_millis(HID_POLL_INTERVAL_MS),
            )
            .await
            {
                Either::First(state) => {
                    buttons = gamepad_buttons(&state);
                    let trims = state.trims;
                    let changed = apply_trim(trims.roll_up, &mut trim_offsets[0], 1)
                        | apply_trim(trims.roll_down, &mut trim_offsets[0], -1)
                        | apply_trim(trims.pitch_up, &mut trim_offsets[1], 1)
                        | apply_trim(trims.pitch_down, &mut trim_offsets[1], -1)
                        | apply_trim(trims.yaw_up, &mut trim_offsets[2], 1)
                        | apply_trim(trims.yaw_down, &mut trim_offsets[2], -1)
                        | apply_trim(trims.throttle_up, &mut trim_offsets[3], 1)
                        | apply_trim(trims.throttle_down, &mut trim_offsets[3], -1);
                    if changed {
                        save_deadline = Some(
                            embassy_time::Instant::now() + embassy_time::Duration::from_millis(750),
                        );
                    }
                }
                Either::Second(()) => {}
            }

            if save_deadline.is_some_and(|deadline| embassy_time::Instant::now() >= deadline) {
                let offsets = trim_offsets;
                if update_and_queue_profiles(|profile| {
                    profile.trim_offsets.roll = offsets[0];
                    profile.trim_offsets.pitch = offsets[1];
                    profile.trim_offsets.yaw = offsets[2];
                    profile.trim_offsets.throttle = offsets[3];
                })
                .await
                .is_err()
                {
                    defmt::warn!("trim save queue full");
                }
                save_deadline = None;
            }

            let report = encode_gamepad_report(hid_axes(), trim_offsets, buttons);
            if last_report == Some(report) {
                continue;
            }
            if writer.write(&report).await.is_err() {
                break;
            }
            last_report = Some(report);
        }
    }
}

// ── CDC ACM transport wrapper ─────────────────────────────────────────────────

/// Newtype that implements `FrameTransport` for Embassy's `CdcAcmClass`.
///
/// Required because Rust's orphan rules prohibit implementing a foreign trait
/// directly for a foreign generic type with uncovered type parameters.
struct CdcTransport<'a, 'd, D: embassy_usb::driver::Driver<'d>>(&'a mut CdcAcmClass<'d, D>);

impl<'a, 'd, D: embassy_usb::driver::Driver<'d>> FrameTransport for CdcTransport<'a, 'd, D> {
    async fn write_bytes(&mut self, data: &[u8]) -> Result<(), ()> {
        for chunk in data.chunks(64) {
            self.0.write_packet(chunk).await.map_err(|_| ())?;
        }
        Ok(())
    }
}

// ── Task definition macro ─────────────────────────────────────────────────────

#[macro_export]
macro_rules! define_usb_task {
    (
        usb = $usb:ty,
        irq = $irq:ty
    ) => {
        pub async fn usb_task(
            handle: &'static task_runtime::task_handle::TaskHandle,
            usb: embassy_rp::Peri<'static, $usb>,
            _irq: $irq,
            mass_storage: Option<(
                $crate::driver::sd_init::SdBus,
                embassy_rp::gpio::Output<'static>,
            )>,
        ) {
            // Boot modes are exclusive. One task pool reserves the larger
            // future, rather than permanently allocating both USB futures.
            match mass_storage {
                Some((spi, cs)) => {
                    $crate::tasks::usb_serial::usb_task_mass_storage_impl::<$usb, $irq>(
                        handle, usb, _irq, spi, cs,
                    )
                    .await;
                }
                None => {
                    $crate::tasks::usb_serial::usb_task_impl::<$usb, $irq>(handle, usb, _irq).await;
                }
            }
        }
    };
}

pub async fn usb_task_impl<USB, IRQ>(
    handle: &'static TaskHandle,
    usb_peripheral: Peri<'static, USB>,
    _irq: IRQ,
) where
    USB: embassy_rp::usb::Instance,
    IRQ: embassy_rp::interrupt::typelevel::Binding<
            <USB as embassy_rp::usb::Instance>::Interrupt,
            InterruptHandler<USB>,
        >,
{
    // USB future is not Send. Keep task boot-pinned.

    // Delay USB initialization to avoid UI freeze on RP2350.
    // 100ms crashes, 101ms works — 200ms provides a safe margin.
    embassy_time::Timer::after_millis(200).await;

    let driver = Driver::new(usb_peripheral, _irq);

    let mut config = Config::new(0x16c0, 0x27dd);
    config.manufacturer = Some("Supren");
    config.product = Some("Supren Radio Controller");
    config.serial_number = Some("12345678");
    config.max_power = 100;
    config.max_packet_size_0 = 64;

    config.device_class = 0xEF;
    config.device_sub_class = 0x02;
    config.device_protocol = 0x01;
    config.composite_with_iads = true;

    static CONFIG_DESC: StaticCell<[u8; 320]> = StaticCell::new();
    static BOS_DESC: StaticCell<[u8; 256]> = StaticCell::new();
    static CONTROL_BUF: StaticCell<[u8; 64]> = StaticCell::new();
    static CDC_STATE: StaticCell<State> = StaticCell::new();
    static HID_STATE: StaticCell<embassy_usb::class::hid::State<'static>> = StaticCell::new();

    let mut builder = Builder::new(
        driver,
        config,
        CONFIG_DESC.init([0; 320]),
        BOS_DESC.init([0; 256]),
        &mut [],
        CONTROL_BUF.init([0; 64]),
    );

    let class = CdcAcmClass::new(&mut builder, CDC_STATE.init(State::new()), 64);
    let hid = HidWriter::new(
        &mut builder,
        HID_STATE.init(embassy_usb::class::hid::State::new()),
        HidConfig {
            report_descriptor: HID_REPORT_DESCRIPTOR,
            request_handler: None,
            poll_ms: HID_POLL_INTERVAL_MS as u8,
            max_packet_size: HID_REPORT_SIZE as u16,
            hid_subclass: HidSubclass::No,
            hid_boot_protocol: HidBootProtocol::None,
        },
    );
    let mut usb = builder.build();

    let usb_fut = usb.run();
    let serial_fut = run_protocol(handle, class);
    let hid_fut = run_hid(hid);

    embassy_futures::join::join3(usb_fut, serial_fut, hid_fut).await;
}

/// Mass-storage boot mode's USB task: the same CDC-ACM control channel
/// (Enter/ExitMassStorageReq, Hello) plus a second Mass Storage Class
/// interface serving the SD card's raw blocks directly — no chunked
/// protocol, no FAT layer, the host mounts the on-disk filesystem itself.
/// `cdc_handle` only needs to satisfy `run_protocol`'s stats bookkeeping;
/// mass-storage mode reuses the manifest's USB handle and task pool. The CPU
/// monitor is only activated in normal mode.
pub async fn usb_task_mass_storage_impl<USB, IRQ>(
    cdc_handle: &'static TaskHandle,
    usb_peripheral: Peri<'static, USB>,
    _irq: IRQ,
    spi: crate::driver::sd_init::SdBus,
    cs: embassy_rp::gpio::Output<'static>,
) where
    USB: embassy_rp::usb::Instance,
    IRQ: embassy_rp::interrupt::typelevel::Binding<
            <USB as embassy_rp::usb::Instance>::Interrupt,
            InterruptHandler<USB>,
        >,
{
    embassy_time::Timer::after_millis(500).await;
    let Ok((mut card, size)) = crate::driver::sd_init::init_sd_card(spi, cs).await else {
        defmt::error!("Mass storage: SD init failed, USB drive will not mount");
        return;
    };
    let total_blocks = (size / 512) as u32;

    embassy_time::Timer::after_millis(200).await;

    let driver = Driver::new(usb_peripheral, _irq);

    let mut config = Config::new(0x16c0, 0x27dd);
    config.manufacturer = Some("Supren");
    config.product = Some("Supren Radio Controller");
    config.serial_number = Some("12345678");
    config.max_power = 100;
    config.max_packet_size_0 = 64;

    config.device_class = 0xEF;
    config.device_sub_class = 0x02;
    config.device_protocol = 0x01;
    config.composite_with_iads = true;

    static CONFIG_DESC: StaticCell<[u8; 320]> = StaticCell::new();
    static BOS_DESC: StaticCell<[u8; 256]> = StaticCell::new();
    static CONTROL_BUF: StaticCell<[u8; 64]> = StaticCell::new();
    static CDC_STATE: StaticCell<State> = StaticCell::new();
    static MSC_STATE: StaticCell<crate::tasks::usb_msc::State<'static>> = StaticCell::new();

    let mut builder = Builder::new(
        driver,
        config,
        CONFIG_DESC.init([0; 320]),
        BOS_DESC.init([0; 256]),
        &mut [],
        CONTROL_BUF.init([0; 64]),
    );

    let cdc_class = CdcAcmClass::new(&mut builder, CDC_STATE.init(State::new()), 64);
    let mut msc_class = crate::tasks::usb_msc::MscClass::new(
        &mut builder,
        MSC_STATE.init(crate::tasks::usb_msc::State::new()),
        64,
    );
    let mut usb = builder.build();

    // USB and FAT futures are not Send. Keep task boot-pinned.

    let usb_fut = usb.run();
    let serial_fut = run_protocol(cdc_handle, cdc_class);
    let msc_fut = crate::tasks::usb_msc::run(&mut msc_class, &mut card, total_blocks);

    embassy_futures::join::join3(usb_fut, serial_fut, msc_fut).await;
}

// ── Protocol loop ─────────────────────────────────────────────────────────────

async fn run_protocol<'d, D: embassy_usb::driver::Driver<'d>>(
    handle: &'static TaskHandle,
    mut class: CdcAcmClass<'d, D>,
) {
    let mut rx_buf = [0u8; 64];
    let mut decoder = CobsDecoder::new();

    event_task!(handle = handle, {
        class.wait_connection().await;
        decoder.clear();
        let _ = protocol_loop(&mut class, &mut rx_buf, &mut decoder, handle).await;
    });
}

async fn protocol_loop<'d, D: embassy_usb::driver::Driver<'d>>(
    class: &mut CdcAcmClass<'d, D>,
    rx_buf: &mut [u8; 64],
    decoder: &mut CobsDecoder,
    handle: &'static TaskHandle,
) -> Result<(), ()> {
    let mut app = SuprenApp;
    let mut subs = Subs::new();

    loop {
        use embassy_futures::select::{Either, select};

        match select(
            class.read_packet(rx_buf),
            embassy_time::Timer::after_millis(50),
        )
        .await
        {
            Either::First(Ok(n)) => {
                for &byte in &rx_buf[..n] {
                    if decoder.feed(byte).is_some() {
                        let frame_buf = decoder.buffer_mut();
                        if let Ok(frame) = decode_frame(frame_buf) {
                            let seq = frame.seq;
                            let req = decode_request(frame.msg_type, frame.payload);
                            // Bounded: dispatch can wait on a downstream task
                            // (e.g. the SD-owning task via FILE_OP_QUEUE/REPLY)
                            // or block on a USB write the host never accepts
                            // (host stalled, cable hiccup) — neither surfaces
                            // as a `write_bytes` error, so without a timeout a
                            // single stuck request wedges this whole protocol
                            // loop forever, with no path back to
                            // `wait_connection()`. On timeout, treat it the
                            // same as a read error: bail out of `protocol_loop`
                            // so the caller's `event_task!` loop clears the
                            // decoder and re-waits for a (possibly fresh)
                            // connection, rather than leaving the device
                            // silently unresponsive until power-cycled.
                            let outcome = embassy_time::with_timeout(
                                embassy_time::Duration::from_secs(5),
                                async {
                                    if let Some(req) = req {
                                        dispatch_request(
                                            &mut CdcTransport(class),
                                            &mut app,
                                            req,
                                            seq,
                                            &mut subs,
                                        )
                                        .await
                                    } else {
                                        let mut err_buf = [0u8; ERROR_MAX_SIZE];
                                        let mut out_buf = [0u8; MAX_FRAME_SIZE];
                                        let n = encode_error(
                                            ErrorCode::UnknownMessage as u8,
                                            None,
                                            &mut err_buf,
                                        );
                                        send_frame(
                                            &mut CdcTransport(class),
                                            MessageType::Error,
                                            seq,
                                            &err_buf[..n],
                                            &mut out_buf,
                                        )
                                        .await
                                    }
                                },
                            )
                            .await;
                            match outcome {
                                Ok(result) => result?,
                                Err(_timed_out) => return Err(()),
                            }
                        }
                        decoder.clear();
                    }
                }
            }
            Either::First(Err(_)) => break,
            Either::Second(_) => {
                if class.line_coding().data_rate() == 1200 {
                    embassy_rp::rom_data::reset_to_usb_boot(0, 0);
                }

                let now_ms = Instant::now().as_millis();
                subs.send_events(&mut CdcTransport(class), now_ms, |id, buf| {
                    app.get_compact(id, buf)
                })
                .await?;

                #[cfg(feature = "defmt-over-usb")]
                while let Ok(defmt_bytes) = crate::defmt_transport::LOG_CHANNEL.try_receive() {
                    let mut out_buf = [0u8; MAX_FRAME_SIZE];
                    send_frame(
                        &mut CdcTransport(class),
                        MessageType::LogMessage,
                        0,
                        &defmt_bytes,
                        &mut out_buf,
                    )
                    .await?;
                }
            }
        }

        // The outer event_task body stays inside protocol_loop while USB is
        // connected. Report each completed poll here, including idle polls.
        handle.update_stats();
    }
    Ok(())
}

/// Sends an `Error` frame carrying a specific `ErrorCode`, no entity id.
/// Shared by the file-management arms below, each of which maps a
/// `FileOpReply::Err` straight to one of these. Takes the caller's scratch
/// buffers rather than declaring its own — see `dispatch_request`'s doc
/// comment on `payload_buf`/`out_buf`.
async fn send_file_error<T: FrameTransport>(
    transport: &mut T,
    seq: u8,
    code: ErrorCode,
    _payload_buf: &mut [u8],
    out_buf: &mut [u8],
) -> Result<(), ()> {
    let mut error = [0u8; ERROR_MAX_SIZE];
    let n = encode_error(code as u8, None, &mut error);
    send_frame(transport, MessageType::Error, seq, &error[..n], out_buf).await
}

// ── Request dispatch ──────────────────────────────────────────────────────────

/// How to respond once `request_file_op`'s reply comes back — `List` needs
/// the per-entry streaming loop, the other three just send one status frame
/// with a request-specific `MessageType` on `Ok`. See `dispatch_request`'s
/// single `file_op_request` call site for why this is split out as a sync
/// (non-async) pre-match instead of being handled per-arm.
enum FileOpResponseKind {
    List,
    Status(MessageType),
}

/// Builds the `FileOpRequest` (and which response shape to use) for any
/// file-management `Request` variant, or `None` for everything else. Kept
/// synchronous and small on purpose — see the doc comment at its call site
/// in `dispatch_request` for why.
fn file_op_request(
    request: &supren_protocol::messages::Request,
) -> Option<(FileOpRequest, FileOpResponseKind)> {
    use supren_protocol::messages::Request;
    match request {
        Request::FileList {
            path,
            path_len,
            start_index,
        } => Some((
            FileOpRequest::List {
                path: *path,
                path_len: *path_len,
                start_index: *start_index,
            },
            FileOpResponseKind::List,
        )),
        Request::FileDelete { path, path_len } => Some((
            FileOpRequest::Delete {
                path: *path,
                path_len: *path_len,
            },
            FileOpResponseKind::Status(MessageType::FileDeleteResp),
        )),
        Request::FileMkdir { path, path_len } => Some((
            FileOpRequest::Mkdir {
                path: *path,
                path_len: *path_len,
            },
            FileOpResponseKind::Status(MessageType::FileMkdirResp),
        )),
        Request::FileRename {
            old_path,
            old_path_len,
            new_path,
            new_path_len,
        } => Some((
            FileOpRequest::Rename {
                old_path: *old_path,
                old_path_len: *old_path_len,
                new_path: *new_path,
                new_path_len: *new_path_len,
            },
            FileOpResponseKind::Status(MessageType::FileRenameResp),
        )),
        _ => None,
    }
}

async fn dispatch_request<T: FrameTransport, A: AppDispatch>(
    transport: &mut T,
    app: &mut A,
    request: supren_protocol::messages::Request,
    seq: u8,
    subs: &mut Subs,
) -> Result<(), ()> {
    use supren_protocol::messages::Request;

    // One shared pair of scratch buffers for the whole dispatch, instead of
    // each match arm below declaring its own ~256+128-byte pair. With ~13
    // response-sending arms each carrying an independent copy, that inflated
    // this function's stack frame well past the project's 8KiB budget (see
    // docs/stack-budget.md) — every arm here runs to completion (including
    // its `send_frame().await`) before the next one could possibly start, so
    // sharing one pair changes nothing behaviorally, only how much stack the
    // union of "not actually concurrent" locals costs.
    let mut payload_buf = [0u8; 128];
    let mut out_buf = [0u8; MAX_FRAME_SIZE];

    // File-management requests all shared the identical
    // `request_file_op(...).await` shape but at four separate call sites
    // (one per match arm below) — each one forced its own ~2.4KB
    // `FileOpReply` slot into this function's async generator state
    // (confirmed via `-Z print-type-sizes`: FILE_LIST_PAGE_MAX makes
    // `FileOpReply` ~2.4KB, and the compiler does not coalesce that across
    // syntactically distinct await points even though they're mutually
    // exclusive at runtime). Routing all four through this single shared
    // call site collapses that duplication to one slot instead of four —
    // unlike extracting an async *handler* function (tried and reverted
    // earlier for this same function: it added a slot rather than removing
    // one, since the extracted Future still needs its own storage per call
    // site), this only moves a `match` up front, so there's no extra Future
    // introduced.
    if let Some((file_request, kind)) = file_op_request(&request) {
        let reply = request_file_op(file_request).await;
        match kind {
            FileOpResponseKind::List => match reply {
                FileOpReply::List {
                    entries,
                    has_more,
                    next_start_index,
                } => {
                    for entry in entries.as_slice() {
                        let name = core::str::from_utf8(&entry.name[..usize::from(entry.name_len)])
                            .unwrap_or("");
                        let n = encode_file_entry(
                            entry.index,
                            entry.is_dir,
                            entry.size,
                            name,
                            &mut payload_buf,
                        );
                        send_frame(
                            transport,
                            MessageType::FileEntry,
                            seq,
                            &payload_buf[..n],
                            &mut out_buf,
                        )
                        .await?;
                    }
                    let n = encode_file_list_done(
                        entries.len() as u16,
                        has_more,
                        next_start_index,
                        &mut payload_buf,
                    );
                    send_frame(
                        transport,
                        MessageType::FileListDone,
                        seq,
                        &payload_buf[..n],
                        &mut out_buf,
                    )
                    .await?;
                }
                FileOpReply::Err(code) => {
                    send_file_error(transport, seq, code, &mut payload_buf, &mut out_buf).await?
                }
                _ => {}
            },
            FileOpResponseKind::Status(msg_type) => match reply {
                FileOpReply::Ok => {
                    let n = encode_file_status_resp(0, &mut payload_buf);
                    send_frame(transport, msg_type, seq, &payload_buf[..n], &mut out_buf).await?;
                }
                FileOpReply::Err(code) => {
                    send_file_error(transport, seq, code, &mut payload_buf, &mut out_buf).await?
                }
                _ => {}
            },
        }
        return Ok(());
    }

    match request {
        // ── Subscriptions ────────────────────────────────────────────────────
        Request::Subscribe { id, rate_hz } => {
            let status = if !app.can_subscribe(id) {
                if app.descriptors().iter().any(|d| d.id == id) {
                    ErrorCode::NotSubscribable as u8
                } else {
                    ErrorCode::InvalidEntity as u8
                }
            } else if subs.add(id, rate_hz) {
                0u8
            } else {
                1u8
            };
            let n = encode_sub_resp(id, status, &mut payload_buf);
            send_frame(
                transport,
                MessageType::SubResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await?;
        }

        Request::Unsubscribe { id } => {
            subs.remove(id);
        }

        Request::ListSubscriptions => {
            let mut pairs = [(0u16, 0u16); MAX_SUBS];
            let mut count = 0;
            for (dst, sub) in pairs.iter_mut().zip(subs.entries_mut().iter().flatten()) {
                *dst = (sub.id, sub.rate_hz);
                count += 1;
            }
            let n = encode_list_subs_resp(pairs.get(..count).unwrap_or_default(), &mut payload_buf);
            // SAFETY: encode_list_subs_resp appends only successful postcard
            // encodings into the remaining buffer, so n <= payload_buf.len().
            // Rechecking that invariant here lets LLVM fold this caller's
            // bounds trap into the inlined, panic-free encoder in diagnostics.
            let payload = unsafe { core::slice::from_raw_parts(payload_buf.as_ptr(), n) };
            send_frame(
                transport,
                MessageType::ListSubsResp,
                seq,
                payload,
                &mut out_buf,
            )
            .await?;
        }

        // ── Multi-frame responses ─────────────────────────────────────────────
        Request::GetSchema => {
            stream_schema(transport, app.group_names(), app.descriptors(), seq).await?
        }
        Request::GetAllSettings => {
            stream_all_settings(
                transport,
                app.descriptors(),
                |id, buf| app.get(id, buf),
                seq,
            )
            .await?
        }
        Request::GetAllTelemetry => send_all_telemetry(transport, seq).await?,
        Request::GetAllInstances => send_all_instances(transport, seq).await?,
        Request::GetTaskStats => send_task_stats(transport, seq).await?,

        // ── Storage-level operations ──────────────────────────────────────────
        Request::Sync => {
            let queue_len = match app.sync().await {
                Ok(len) => len,
                Err(code) => {
                    send_file_error(transport, seq, code, &mut payload_buf, &mut out_buf).await?;
                    return Ok(());
                }
            };
            let n = encode_sync_resp(queue_len, &mut payload_buf);
            send_frame(
                transport,
                MessageType::SyncResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await?;
        }

        Request::ResetAll => {
            let status = if app.reset_all().await.is_ok() {
                0u8
            } else {
                1u8
            };
            let n = encode_reset_all_resp(status, &mut payload_buf);
            send_frame(
                transport,
                MessageType::ResetAllResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await?;
        }

        // ── Mass storage boot mode ───────────────────────────────────────────
        //
        // Same "ack then self-reset" shape as the existing 1200-baud →
        // reset_to_usb_boot special case in `protocol_loop`, but for our own
        // app-defined boot mode instead of the ROM UF2 bootloader. The
        // ack is sent before the reset so the host sees a clean response
        // instead of a dropped connection.
        Request::EnterMassStorage => {
            let n = encode_enter_mass_storage_resp(0, &mut payload_buf);
            send_frame(
                transport,
                MessageType::EnterMassStorageResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await?;
            crate::tasks::storage::write_boot_mode(supren_core::boot_config::BootMode::MassStorage)
                .await;
            cortex_m::peripheral::SCB::sys_reset();
        }

        Request::ExitMassStorage => {
            let n = encode_exit_mass_storage_resp(0, &mut payload_buf);
            send_frame(
                transport,
                MessageType::ExitMassStorageResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await?;
            crate::tasks::storage::write_boot_mode(supren_core::boot_config::BootMode::Normal)
                .await;
            cortex_m::peripheral::SCB::sys_reset();
        }

        Request::StartCalibration { target } => {
            let n = encode_file_status_resp(0, &mut payload_buf);
            send_frame(
                transport,
                MessageType::StartCalibrationResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await?;
            crate::tasks::display::CALIBRATION_REQUEST.signal(target);
        }

        Request::StartGame {
            name,
            name_len,
            arg,
            arg_len,
        } => {
            let name = name.get(..name_len).unwrap_or_default();
            let arg = arg.get(..arg_len).unwrap_or_default();
            let mut game = supren_games::GameId::ALL
                .into_iter()
                .find(|game| game.display_name().as_bytes() == name);
            if !arg.is_empty() {
                let queued = match game {
                    Some(supren_games::GameId::GameBoy) => {
                        supren_games::gameboy::store::request_rom(
                            supren_games::gameboy::store::RomFolder::GameBoy,
                            arg,
                        )
                    }
                    Some(id) if id.display_name().as_bytes() == b"NES" => {
                        supren_games::gameboy::store::request_rom(
                            supren_games::gameboy::store::RomFolder::Nes,
                            arg,
                        )
                    }
                    _ => false,
                };
                if !queued {
                    game = None;
                }
            }
            let n = encode_file_status_resp(u8::from(game.is_none()), &mut payload_buf);
            send_frame(
                transport,
                MessageType::StartGameResp,
                seq,
                &payload_buf[..n],
                &mut out_buf,
            )
            .await?;
            if let Some(game) = game {
                crate::tasks::display::GAME_REQUEST.signal(game);
            }
        }

        // ── Single request/response (generic) ────────────────────────────────
        other => {
            handle_single_request(transport, app, other, seq).await?;
        }
    }

    Ok(())
}
