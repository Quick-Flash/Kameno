<!--
This Source Code Form is subject to the terms of the Mozilla Public
License, v. 2.0. If a copy of the MPL was not distributed with this
file, You can obtain one at https://mozilla.org/MPL/2.0/.
-->

# Controller hardware wiring

Status: physical allocation as implemented in `supren/src/boards/feather_rp2350.rs`.

![Supren wiring overview](hardware-wiring.svg)

Wiring figures drawn on the real board art (license and attribution in
[wiring/README.md](wiring/README.md)):

![Feather RP2350 header pin assignments](wiring/feather-pinout.png)

## Confirmed Feather and HSTX breakout mapping

| Breakout label | RP2350 GPIO | Use      |
|----------------|------------:|----------|
| SDA            |           2 | I2C1 SDA |
| SCL            |           3 | I2C1 SCL |
| IO1            |          10 | GPIO10   |
| IO0            |          11 | GPIO11   |
| D0-            |          19 | HSTX D0N |
| D0+            |          18 | HSTX D0P |
| D1-            |          17 | HSTX D1N |
| D1+            |          16 | HSTX D1P |
| CK-            |          15 | HSTX CKN |
| CK+            |          14 | HSTX CKP |
| D2-            |          13 | HSTX D2N |
| D2+            |          12 | HSTX D2P |

Breakout labels `D3-` and `D3+` are not part of Feather RP2350's eight HSTX GPIOs. Do not infer their mapping. Verify against breakout schematic and continuity-test each FPC contact.

On the Feather back, the unlabelled gold pad just above the bottom-row **GND** and **3V** pads is the BOOT pad; the front **Boot** button does the same job. For recovery from bad firmware, wire the BOOT pad to GND through a momentary button: hold it while pressing reset or plugging in USB to enter the RP2350 USB bootloader. The **CHG** jumper is cut on this build to disable the onboard LiPo charger, because an external charging circuit will be added.

![Board backs: MCP address jumper, RM2 link, Feather CHG](wiring/board-backs.png)

## Pin budget

Feather RP2350A exposes GPIO0–GPIO29: 30 GPIOs total.

Already committed:

- Four stick ADC inputs: GPIO26–GPIO29 = 4 pins

The HSTX breakout exposes GPIO2, GPIO3, GPIO10–GPIO19. It does not consume those pins as HSTX when used only as a GPIO breakout.

Remaining usable GPIOs:

`GPIO0–GPIO25` = 26 pins.

Allocation that fits:

| Device          | Signal      |                   GPIO |
|-----------------|-------------|-----------------------:|
| I2C             | SDA         |                      2 |
| I2C             | SCL         |                      3 |
| ExpressLRS UART | TX          |                      0 |
| ExpressLRS UART | RX          |                      1 |
| MCP23017 #1     | INT         |                      4 |
| MCP23017 #1     | INT         |                      5 |
| MCP23017 #2     | INT         |                      6 |
| MCP23017 #2     | INT         |                      9 |
| ST7789 PIO SPI  | SCK         |                 GPIO22 |
| ST7789 PIO SPI  | MOSI        |                 GPIO23 |
| ST7789          | CS          |                 GPIO20 |
| ST7789          | DC          |                 GPIO25 |
| ST7789          | RESET       |                  GPIO8 |
| ST7789          | backlight   |                 GPIO24 |
| microSD PIO SPI | MISO        |      GPIO15 / HSTX CK- |
| microSD PIO SPI | CS          |      GPIO13 / HSTX D2- |
| microSD PIO SPI | SCK         |      GPIO14 / HSTX CK+ |
| microSD PIO SPI | MOSI        |      GPIO12 / HSTX D2+ |
| I2S             | BCLK        |      GPIO16 / HSTX D1+ |
| I2S             | LRCLK/WS    |      GPIO17 / HSTX D1- |
| I2S             | DATA        |      GPIO18 / HSTX D0+ |
| RM2             | REG_ON      |      GPIO11 / HSTX IO0 |
| RM2             | shared data | GPIO7 / Feather header |
| RM2             | CLOCK       |      GPIO19 / HSTX D0- |
| RM2             | CS          |      GPIO10 / HSTX IO1 |

MCP interrupts use GPIO4, GPIO5, GPIO6, and GPIO9. ExpressLRS UART uses GPIO0 TX and GPIO1 RX. NeoPixel uses Feather GPIO21. Stick ADCs use GPIO26–GPIO29.

GPIO20 drives display CS. GPIO8 is available for display RESET because this board has no onboard PSRAM.

The HSTX breakout carries every SD, I2S, and RM2 signal except RM2 shared data, which needs one wire back to Feather GPIO7. This uses GPIO10–19 as ordinary GPIO/PIO pins. HSTX output cannot run simultaneously.

## Bus plan

### I2C

![I2C bus wiring](wiring/i2c-bus.png)

Use one shared 3.3 V I2C bus:

- SDA: GPIO2
- SCL: GPIO3
- MCP23017 #1: address 0x20
- MCP23017 #2: address 0x21 (bridge the **+1** I2C Addr jumper on its back)
- ADS7830: commonly 0x48; confirm module address straps
- Connect all grounds
- Use one pull-up pair for bus, typically 2.2 kOhm–4.7 kOhm to 3.3 V. Do not stack several strong pull-up pairs.

MCP23017 `INTA` and `INTB` may share one MCU input when configured open-drain and mirrored. Add a pull-up. Firmware must read interrupt-capture/GPIO registers to clear the interrupt.

### ST7789 display

![Display, ExpressLRS and stick wiring](wiring/display-elrs-sticks.png)

Keep display wiring on Feather header pins. Firmware drives the display with a
TX-only PIO0 SPI state machine at 60 MHz (`supren/src/driver/pio_spi.rs`), not
the hardware SPI0 block; the panel fails above 60 MHz.

- SCK: GPIO22
- MOSI: GPIO23
- CS: GPIO20
- DC: GPIO25
- RESET: GPIO8
- Backlight: GPIO24 (PWM dimming)

### microSD

Firmware runs microSD over PIO SPI (PIO0, shared with the NeoPixel and
display state machines) at 18 MHz, separate from the display:

- SCK: GPIO14 / HSTX `CK+`
- MOSI: GPIO12 / HSTX `D2+`
- MISO: GPIO15 / HSTX `CK-`
- CS: GPIO13 / HSTX `D2-`
- 3.3 V and GND

SD needs MISO and CS. Keep CS high while another SPI peripheral is active. Do not remove SD CS merely because it is the only device on its bus; SD card SPI framing requires chip select.

Both buses use PIO, so pins are not limited to the RP2350 hardware SPI alternate functions. Display has no SDO/MISO connection.

### ExpressLRS

Firmware speaks CRSF over UART0 (default 1.87 Mbaud).

- RP2350 TX: GPIO0 → receiver RX
- RP2350 RX: GPIO1 ← receiver TX
- Connect receiver 3.3 V and GND
- Confirm receiver logic voltage before connecting

### RM2 wireless module

Wire the Pimoroni RM2 breakout to Feather RP2350 as follows:

| RM2 breakout pad | Feather GPIO | HSTX breakout pin | Notes                            |
|------------------|-------------:|-------------------|----------------------------------|
| `3V3`            | `3V3`        | —                 | Connect both `3V3` pads to 3.3 V |
| `-`              | `GND`        | —                 | Connect both `-` pads to ground  |
| `WL_ON`          | GPIO11       | `IO0`             | RM2 `REG_ON`                    |
| `CS`             | GPIO10       | `IO1`             | gSPI chip select                |
| `DAT`            | GPIO7        | Feather header    | Shared gSPI data / host-wake    |
| `CLK`            | GPIO19       | `D0-`             | gSPI clock                      |
| `BL_ON`          | —            | —                 | Factory-linked to `WL_ON`       |
| RM2 `GPIO0`      | —            | —                 | Optional module GPIO            |
| RM2 `GPIO1`      | —            | —                 | Optional module GPIO            |
| RM2 `GPIO2`      | —            | —                 | Optional module GPIO            |

Do not connect RM2 `GPIO0/1/2` to Feather GPIO0/1/2. Those labels belong to RM2.

RM2 accepts 3.0–3.3 V. The breakout factory-links `BL_ON` to `WL_ON`; cut rear trace only if separate Bluetooth power control is needed. [Pimoroni RM2 breakout pinout](https://shop.pimoroni.com/en-us/products/rm2-breakout)

RM2 does not use ordinary four-wire SPI. Raspberry Pi uses a PIO-driven gSPI interface with a shared data/host-wake signal and module-specific power/control handling. Do not connect RM2 to display or microSD SPI.

Native Pico W-style RM2 wiring is not pin-compatible with this Feather plan. It needs four MCU signals when data-in, data-out, and host-wake share one GPIO: `REG_ON`, shared data, `CLOCK`, and `CS`. This plan puts shared data on Feather GPIO7; the other three RM2 signals are on HSTX breakout GPIO10, GPIO11, and GPIO19. The standalone example uses matching RM2/libcyw43 PIO configuration.

Firmware has an `RM2_BLUETOOTH` task, pinned to its boot core because the CYW43 Bluetooth future is not `Send`. It owns RM2 power and gSPI pins (PIO2), initializes Bluetooth HCI, and reports controller responses. The ADS7830 is polled by the MCP23017 task; channel 0 is battery sense. microSD and I2S (PIO1) run in the `AUDIO` task, which the scheduler can place on either core.

### Adafruit Audio BFF

![HSTX breakout to Audio BFF and RM2 wiring](wiring/hstx-audio-rm2.png)

The BFF header follows the QT Py/Xiao footprint. This table uses the physical
orientation recorded during wiring: seven pins on each side, listed from top
to bottom. `R` and `T` mean `RX` and `TX`; they are not needed by Audio BFF.

| BFF left side | Feather GPIO | HSTX breakout pin | Use                 |
|---------------|-------------:|-------------------|---------------------|
| `5V`          | `5V`         | —                 | Amplifier power     |
| `G`           | `GND`        | —                 | Common ground       |
| `3V3`         | `3V3`        | —                 | SD card logic power |
| `MI`          | GPIO15       | `CK-`             | SD MISO             |
| `MO`          | GPIO12       | `D2+`             | SD MOSI             |
| `SCK`         | GPIO14       | `CK+`             | SD clock            |
| `R`           | —            | —                 | RX/UART, unused     |

| BFF right side | Feather GPIO | HSTX breakout pin | Use             |
|----------------|-------------:|-------------------|-----------------|
| `A0`           | GPIO13       | `D2-`             | SD chip select  |
| `A1`           | GPIO18       | `D0+`             | I2S DATA/DAT    |
| `A2`           | GPIO17       | `D1-`             | I2S LRCLK/LR    |
| `A3`           | GPIO16       | `D1+`             | I2S BCLK        |
| `SDA`          | —            | —                 | I2C, unused     |
| `SCL`          | —            | —                 | I2C, unused     |
| `T`            | —            | —                 | TX/UART, unused |

Connect a 4–8 Ohm speaker to the BFF's two-pin PicoBlade connector. Do not
connect either speaker wire to GND; MAX98357 output is differential. Put a
file named `AUDIO.WAV` in the root directory of the card. Initial playback
supports canonical PCM WAV files only: 44.1 kHz, 16-bit, mono or stereo.

These assignments match Adafruit's Audio BFF pin functions: `A1`/`A2`/`A3`
are I2S DATA/LRCLK/BCLK, while `A0`/`MO`/`MI`/`SCK` are SD CS/MOSI/MISO/SCK.
[Adafruit Audio BFF pinout](https://learn.adafruit.com/adafruit-audio-bff/pinouts)

### RM2 Bluetooth bring-up

Feather RP2350 firmware probes CYW43439 over PIO gSPI on core 0, loads WiFi and Bluetooth firmware, then advertises over BLE as `Supren-Radio`. Build with `DEFMT_LOG=info` so `info!` records remain. Each stage logs an `RM2:` line; success ends with `RM2: BLE advertising as Supren-Radio`. CYW43439 selects gSPI only if DIO (GPIO7) is low when `WL_ON` rises, so firmware holds DIO low across the power-up.

## Tradeoffs

- Display CS uses GPIO20, leaving no spare Feather GPIO.
- Display RESET uses GPIO8.
- microSD CS remains wired to GPIO13.
- HSTX GPIOs are now ordinary GPIO/SPI pins. HSTX hardware cannot operate while this allocation is active.

## Verify HSTX lanes

1. Disconnect USB, battery, and every external power source.
2. Identify pin 1 on the Feather FPC connector and breakout. Use schematic pin numbers, not cable orientation.
3. Continuity-test each breakout pad to its Feather GPIO/FPC contact. Record both endpoints.
4. Confirm known lines first: SDA→GPIO2, SCL→GPIO3, IO1→GPIO10, IO0→GPIO11.
5. Confirm HSTX pairs independently: D0N/D0P→GPIO19/18, D1N/D1P→GPIO17/16, CK N/CK P→GPIO15/14, D2N/D2P→GPIO13/12.
6. For active verification, flash a test that drives one candidate GPIO at a time and measure the breakout pad with a scope or multimeter. Never drive a pin while HSTX hardware is active or while another device can drive that net.

Continuity testing proves physical routing. A scope test proves firmware pin assignment. It does not prove differential polarity; use the breakout schematic for `+` versus `-`.

## Sources

- [Adafruit Feather RP2350 pinout](https://learn.adafruit.com/adafruit-feather-rp2350/pinouts)
- [Raspberry Pi Radio Module 2 datasheet](https://pip-assets.raspberrypi.com/categories/1216-raspberry-pi-radio-module-2/documents/RP-008943-DS-6-Radio%20Module%202%20Datasheet.pdf)
- [MCP23017 datasheet](https://ww1.microchip.com/downloads/en/DeviceDoc/20001952C.pdf)
- [ADS7830 datasheet](https://www.ti.com/lit/ds/symlink/ads7830.pdf)

## Compile target

Default firmware target is Feather RP2350 with this wiring:

```sh
cargo xtask build-release
```

Build and copy to Feather automatically:

```sh
cargo xtask build-release-deploy
```

Direct compile check:

```sh
cargo check -p supren --target thumbv8m.main-none-eabihf \
  --no-default-features --features board-feather-rp2350
```

This target initializes the display, both MCP23017s, the ADS7830 battery sense, ExpressLRS CRSF, RM2 Bluetooth, and microSD/I2S audio.
