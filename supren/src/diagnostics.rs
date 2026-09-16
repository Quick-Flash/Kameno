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
    #[cfg(feature = "defmt-over-usb")]
    defmt::info!(
        "DIAG transport seq={} usb_dropped_frames_total={}",
        seq,
        crate::defmt_transport::dropped_frames()
    );
}
