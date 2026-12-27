<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# esp-hal support on ESP32-P4 (v3)

esp-hal checked: **1.3.0** (latest on crates.io), survey date 2026-12-10.
Companion crates: esp-storage 0.11.0, esp-metadata-generated 0.7.0,
esp-synopsys-usb-otg 0.4.2.

Method: read the 1.3.0 crate source (`src/` module gating, `Cargo.toml`,
generated P4 metadata) plus esp-rs/esp-hal tracking issues via `gh`. Nothing
was built or run, so "yes" means the driver code exists and targets P4, not
that it was hardware-tested by us. esp-hal README: P4 revisions below v3.0
are unsupported (fine for the 7B, chip v3). Most P4 drivers sit behind the
`unstable` feature of esp-hal.

| Peripheral | Status | Evidence | Notes |
| --- | --- | --- | --- |
| SDMMC host | yes | `src/sdmmc/{mod,esp32p4}.rs`; issue #6774 (P4 HIL test passes); #6572 | 1/4/8-bit, DMA with bounce buffers, async. Missing: DDR, UHS-I (#6518), fine delay line, 4 of 8 delay phases. SD init assumes LDO4 powers SD IO (#6572); check board. |
| I2S (DMA) | yes | `src/i2s/master/`; P4 metadata has I2S0 plus AHB_GDMA/AXI_GDMA engines; #6754 | TX DMA via the generic GDMA layer. Not exercised on P4 by us; verify circular TX on P4 early. |
| USB OTG HS | yes | `src/usb/otg/{mod,ll/esp32p4}.rs` (`Usb::new_hs(USB_HS)`); #6786 | HS device via embassy-usb and host via embassy-usb-host work on the internal UTMI PHY. FIFO (slave) mode only, no DMA. No HIL test. |
| USB-Serial-JTAG | yes | `src/usb/usb_serial_jtag/`; `USB_DEVICE` in P4 metadata | Console/logging path. |
| MIPI-DSI | yes | `src/mipi_dsi/{mod,dpi,dbi}.rs`; #6769; PR #6910 (DMA interrupts, merged 2026-11-24) | RGB565 and RGB888 DPI, 1 or 2 lanes, DBI command read/write, multiple frame buffers, VSYNC wait (blocking and async). Video mode is hard-wired to burst with sync pulses (what we want); no non-burst modes, no APLL DPI clock, no frame ack. Only a QA example exists, no HIL test. |
| PPA | partial | `src/ppa/srm.rs` (only module) | Scale (1/16 to <256), rotate (90 degree steps), mirror, RGB565/RGB888/ARGB8888/Gray8/UYVY. No blend (alpha) and no fill engines, so sprite compositing with alpha is CPU work. |
| JPEG codec | partial | `src/jpeg.rs`, `src/jpeg/` | Encode only (RGB565/888, YUV, gray; 4:4:4/4:2:2/4:2:0). No hardware decode in the driver, so the photo frame needs a software decoder (e.g. zune-jpeg or jpeg-decoder) unless we write the decode path. Uses DMA2D. |
| PSRAM | yes | `src/psram/{mod,esp32p4}.rs`; #6773 | Octal/hex, size detect, heap via `esp_alloc::psram_allocator!`, DMA to/from PSRAM, timing tuning. Missing: ECC, XIP code in PSRAM, encrypted PSRAM. Needs release builds. |
| LEDC | yes | `src/ledc/` (`ledc_driver_supported`); LEDC in P4 metadata | Backlight PWM. |
| I2C | yes | `src/i2c/master/`, `src/i2c/lp_i2c/`; `i2c_master.*` P4 metadata | Touch controller, codec control. Master and slave; LP I2C exists. |
| SYSTIMER | yes | `src/timer/systimer.rs`; `SYSTIMER` in P4 metadata | Used as time driver / embassy base. |
| Software interrupts (FROM_CPU) | yes | `src/interrupt/software.rs`; `FROM_CPU_INTR0..3` in P4 metadata | HAL reserves INTR0/INTR1 for IPC when multicore is on; INTR2/3 left for us. P4 uses the CLIC (`src/interrupt/riscv/clic.rs`). |
| Second-core start | yes | `src/system/multi_core/{mod,start,park}.rs`; metadata `soc.multi_core_enabled = true`, 2 cores | `CpuControl::start_app_core` style API, unstable. |
| esp-storage / flash | partial | esp-storage 0.11.0 `Cargo.toml` feature `esp32p4`, `src/mmu.rs` (`cfg(esp32p4)`); esp-hal `src/flash/` | esp-storage is deprecated: README points to `esp_hal::flash::Flash` (unstable) and `esp-bootloader-esp-idf` `FlashRegion` partition API. Raw u32-word read/write/erase, no embedded-storage traits in esp-hal's own driver. Plan on the new APIs, not esp-storage. |
| esp-synopsys-usb-otg | no (not needed) | crate 0.4.2 README lists only STM32 parts; esp-hal 1.3.0 depends on `embassy-usb-synopsys-otg` instead | Do not use the `usb-device` based crate for P4. esp-hal wraps embassy-usb-synopsys-otg with `usb_otg_hs` support. |

## Takeaways for Kameno

- Display: RGB565 burst DPI over DSI is supported; check panel timing and the
  `ColorFormat::Rgb565` path in a bring-up example (`examples/qa/src/bin/lcd-mipi-dsi.rs` upstream).
- SD card: 4-bit works and has a P4 HIL test; stay at SDR (no UHS-I/DDR). Verify LDO4 IO power on the 7B.
- Audio: I2S TX DMA comes from the generic GDMA layer; needs a P4 bench test.
- USB: OTG HS device works in FIFO mode; fine for our throughput targets until proven otherwise.
- Gaps to fill ourselves: JPEG decode, PPA alpha blend/fill, PSRAM ECC (not needed).
