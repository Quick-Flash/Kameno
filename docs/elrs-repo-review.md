<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# ELRS reference review

Quick skim, 2026-10-13. Four linked repos; implementation review still needed.

| Repo | What to study |
| --- | --- |
| [Deviation](https://github.com/DeviationTX/deviation/tree/master/src/protocol) | Protocol integration with mixer, scheduling, telemetry. Legacy architecture reference; direct ELRS support not confirmed in this skim. |
| [EdgeTX](https://github.com/EdgeTX/edgetx/blob/main/radio/src/pulses/crossfire.cpp) | Main robustness reference: channel packing, RX length/CRC validation, byte-by-byte resynchronization, module timing, model-ID resend after module restart. |
| [ESP32 transmitter](https://github.com/dbloemhard/ESP32_Transmitter_for_ELRS/blob/main/crsf.cpp) | Small CRSF implementation; compare full/half-duplex transport and queued commands. [ELRS configuration](https://github.com/dbloemhard/ESP32_Transmitter_for_ELRS/blob/main/elrs.cpp) provides compact native parameter-menu reference. |
| [STM32 handset](https://github.com/r-u-t-r-A/STM32-ELRS-Handset) | Compare another DIY handset's CRSF integration, hardware setup, control loop and configuration flow. Start with `HACK_TX_V8_VIBED`; source details not audited yet. |

Proposed Supren direction, consistent with [mixing design](mixing-design.txt):

1. Handset speaks CRSF to ELRS TX module; module owns RF. First settle external TX module versus receiver hardware flashed as TX. Ordinary receiver is not interchangeable.
2. Implement bounded, allocation-free Rust framing/channel codec and Embassy UART task. Start from latest `OutputFrame`; keep display and configuration work outside channel-send deadlines. Confirm wiring, duplex, baud and cadence against chosen module.
3. Add CRC-checked telemetry with freshness tracking, then device discovery and native parameter menus. Follow module-reported parameters rather than fixed setting IDs. Handle module restart and restore model selection.

Next review: trace one channel frame and one parameter read/write through EdgeTX and both small handsets. Compare framing, timing, chunking, retries and disconnect behavior; record differences before implementing. Bench-check channel range, arm/throttle defaults, stale input, receiver failsafe and module reconnect.
