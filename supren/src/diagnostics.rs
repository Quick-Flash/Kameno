/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Board context for the runtime's generic report. Lifetime health counters
//! avoid competing with UI readers or resetting producer counters.
#[unsafe(no_mangle)]
pub extern "Rust" fn __supren_diag_context(seq: u32) {
    defmt::info!(
        "DIAG build seq={} rev={} dirty={} profile={} opt={} clock_hz={}",
        seq,
        env!("SUPREN_BUILD_REV"),
        env!("SUPREN_BUILD_DIRTY"),
        env!("SUPREN_BUILD_PROFILE"),
        env!("SUPREN_BUILD_OPT"),
        embassy_rp::clocks::clk_sys_freq()
    );
    // Live flash (QMI window 0) read setup; see platform::flash_timing.
    // Flash SCK = clk_sys / clkdiv.
    let qmi = embassy_rp::pac::QMI.mem(0);
    let timing = qmi.timing().read();
    let clkdiv = timing.clkdiv();
    defmt::info!(
        "DIAG flash seq={} applied={} rxdelay_pass={=u8:#010b} clkdiv={} rxdelay={} cooldown={} flash_hz={} timing={=u32:#010x} rfmt={=u32:#010x} rcmd={=u32:#010x}",
        seq,
        match crate::platform::flash_timing::STATUS.load(core::sync::atomic::Ordering::Relaxed) {
            crate::platform::flash_timing::KEPT => "kept",
            crate::platform::flash_timing::REVERTED => "reverted",
            _ => "no",
        },
        crate::platform::flash_timing::RXDELAY_PASSES.load(core::sync::atomic::Ordering::Relaxed),
        clkdiv,
        timing.rxdelay(),
        timing.cooldown(),
        embassy_rp::clocks::clk_sys_freq() / u32::from(clkdiv.max(1)),
        timing.0,
        qmi.rfmt().read().0,
        qmi.rcmd().read().0
    );
    log_contention(seq);
    #[cfg(feature = "static-local-wake")]
    log_local_wake(seq);
    let audio = crate::tasks::audio::audio_health_stats();
    defmt::info!(
        "DIAG health seq={} audio_underruns_total={} dma_stop_delays_total={} adc_overruns_total={} adc_stale_total={} adc_handoff_drops_total={} playback_protocol_violations_total={}",
        seq,
        audio.underruns,
        audio.delayed_stops,
        crate::tasks::adc::adc_dma_overruns(),
        crate::tasks::adc::adc_stale_blocks(),
        crate::tasks::adc::adc_handoff_drops(),
        crate::tasks::sd_service::playback_protocol_violations()
    );
    crate::tasks::crsf::log_diag(seq);
    let (rx_left, tx_left, failed, hardware, software, mismatches) =
        crate::driver::sd_spi::crc_stats();
    defmt::info!(
        "DIAG sd_crc seq={} enabled={} rx_checks_left={} tx_checks_left={} failed={} hardware_blocks_total={} software_fallbacks_total={} mismatches_total={}",
        seq,
        crate::driver::sd_spi::DMA_CRC_ENABLED,
        rx_left,
        tx_left,
        failed,
        hardware,
        software,
        mismatches
    );
    #[cfg(feature = "defmt-over-usb")]
    defmt::info!(
        "DIAG transport seq={} usb_dropped_frames_total={}",
        seq,
        crate::defmt_transport::dropped_frames()
    );
}

/// Converts perf-zone cycle counts to time in the report.
#[unsafe(no_mangle)]
pub extern "Rust" fn __supren_diag_cycles_per_us() -> u32 {
    embassy_rp::clocks::clk_sys_freq() / 1_000_000
}

/// Per-window deltas: critical-section acquisitions/spins per core, and the
/// chip-wide XIP cache hit/access counters (shared by both cores and DMA).
/// Only the diagnostics report task calls this, so plain statics suffice.
fn log_contention(seq: u32) {
    use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static LAST: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];
    let delta = |index: usize, now: u32| now.wrapping_sub(LAST[index].swap(now, Relaxed));
    let (a0, s0) = embassy_rp::critical_section_stats(0);
    let (a1, s1) = embassy_rp::critical_section_stats(1);
    let xip = embassy_rp::pac::XIP_CTRL;
    let (hit, acc) = (xip.ctr_hit().read(), xip.ctr_acc().read());
    defmt::info!(
        "DIAG contention seq={} cs_acq0={} cs_spin0={} cs_acq1={} cs_spin1={} xip_hit={} xip_acc={}",
        seq,
        delta(0, a0),
        delta(1, s0),
        delta(2, a1),
        delta(3, s1),
        delta(4, hit),
        delta(5, acc)
    );
}

#[cfg(feature = "static-local-wake")]
fn log_local_wake(seq: u32) {
    use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static LAST: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
    let delta = |index: usize, now: u32| now.wrapping_sub(LAST[index].swap(now, Relaxed));
    let (k0, n0) = embassy_executor::raw::static_notify_stats(0);
    let (k1, n1) = embassy_executor::raw::static_notify_stats(1);
    defmt::info!(
        "DIAG local_wake seq={} skipped0={} sent0={} skipped1={} sent1={}",
        seq,
        delta(0, k0),
        delta(1, n0),
        delta(2, k1),
        delta(3, n1)
    );
}

