<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Waveshare ESP32-P4-WIFI6-Touch-LCD-7B: board facts

Sources (in `docs/hardware/reference/`): `bsp/` = Waveshare BSP 3.0.2, `esp_lcd_ek79007/` = panel driver 2.0.2~1,
`schematic p1` = full schematic sheet, `schematic p2` = board silkscreen/placement view (header pin names only),
`wiki` = `wiki.txt` (line numbers given as `wiki Lnnn`). Schematic facts were read from the rendered PDF
and its text layer. `bsp/` file names are abbreviated: `bsp/board.h` = `bsp/include/bsp/esp32_p4_wifi6_touch_lcd_7b.h`,
`bsp/display.h` = `bsp/include/bsp/display.h`, `bsp/board.c` = `bsp/esp32_p4_wifi6_touch_lcd_7b.c`.

The board with a ruler, connectors labelled: [waveshare7b-board.jpg](waveshare7b-board.jpg).

## Community claims

| Claim | Verdict | Evidence |
|---|---|---|
| Display reset GPIO33 | Confirmed | `bsp/board.h:59`; schematic p1: GPIO33 -> R42 0R -> `RESET_LCD` (R45 10K pulldown) -> display connector P2 pin 27 |
| Amp enable GPIO53 | Confirmed, active high | `bsp/board.h:55`; `bsp/board.c:277-278` (`pa_reverted = false`); wiki L533 "active high"; schematic p1: GPIO53 -> R125 0R -> `PA_CTRL` -> NS4150B CTRL |
| I2S MCLK GPIO13 | Confirmed | `bsp/board.h:51`; wiki L523; schematic p1: `GPIO13 I2S_MCLK` to ES8311 MCLK and ES7210 MCLK |

## Chip, memory, storage

| Item | Value | Source |
|---|---|---|
| SoC | ESP32-P4NRW32 (32 MB PSRAM in package, 32 MB NOR flash on QSPI) | wiki L255, L269; schematic p1 (U13 label) |
| PSRAM | 32 MB | wiki L255 |
| Flash | 32 MB QSPI NOR | wiki L255 |
| Chip rev | v3.2 (espflash, task statement; not in any source file) | not found in sources |
| PSRAM speed | BSP does not set it; panel driver test app uses 200 MHz (`CONFIG_SPIRAM_SPEED_200M`) | `esp_lcd_ek79007/test_apps/sdkconfig.defaults:5` |

## Display panel (EK79007, MIPI DSI)

| Item | Value | Source |
|---|---|---|
| Controller | EK79007 | `bsp/board.h:245`; `bsp/board.c:441-442` |
| Resolution | 1024 x 600 | `bsp/display.h:40-41` |
| DSI lanes | 2 | `bsp/display.h:50`; schematic p1 (DSI_D0, DSI_D1, DSI_CLK only) |
| Lane bit rate | 1000 Mbit/s per lane (BSP). Panel-driver bus macro says 900 | `bsp/display.h:51`; `esp_lcd_ek79007/include/esp_lcd_ek79007.h:76` |
| DSI bus / PHY clk src | `bus_id = 0`, `phy_clk_src = 0` | `bsp/board.c:423,425` |
| DBI IO | virtual channel 0, 8-bit cmd, 8-bit param | `bsp/board.c:434-436` |
| DPI virtual channel | 0 | `esp_lcd_ek79007/include/esp_lcd_ek79007.h:128` |
| DPI clock | 52 MHz, default DPI clock source | `esp_lcd_ek79007/include/esp_lcd_ek79007.h:129-130`; `bsp/board.h:254` |
| Pixel format (DSI in/out) | RGB565 default (`bits_per_pixel = 16`), RGB888 (24 bpp) by Kconfig | `bsp/Kconfig:95-104`; `bsp/display.h:27-31`; `bsp/board.c:464-468` |
| RGB element order | RGB | `bsp/display.h:37` |
| Frame buffers | 3 default (Kconfig range 1-3) | `bsp/Kconfig:80-83`; `bsp/board.c:455` |
| Orientation | LVGL rotation 180 deg in `bsp_display_start()` (tear-avoid triple partial) | `bsp/board.c:607-608` |
| Reset GPIO | GPIO33, active-low pulse (`reset_active_high` unset) | `bsp/board.h:59`; `bsp/board.c:470`; `esp_lcd_ek79007/esp_lcd_ek79007.c:82,222-225` |
| Reset timing | drive reset level, 10 ms, release, 20 ms | `esp_lcd_ek79007/esp_lcd_ek79007.c:222-225` |
| DSI PHY power | on-chip LDO channel 3, 2500 mV (LDO_VO3 -> VDD_MIPI_DPHY). Acquire before creating DSI bus | `bsp/display.h:53-54`; `bsp/board.c:385-399,417-418`; schematic p1 (`ESP_LDO_VO3` at VDD_MIPI_DPHY) |
| DSI pins | dedicated MIPI pads: DSI_D0_P/N, DSI_D1_P/N, DSI_CLK_P/N, DSI_REXT; to display FPC P2 (30-pin 0.5 mm) | schematic p1 |
| Panel rails | VCC_1V8 (RT9193-18), AVDD 9.6 V (AP3012 boost), VGH 18 V, VGL -6 V, LED boost AP3032; all board-generated from Core_5V, no GPIO enable | schematic p1 (7inch Display block) |

### DPI video timing

| Field | Value | Source |
|---|---|---|
| h_size / v_size | 1024 / 600 | `esp_lcd_ek79007/include/esp_lcd_ek79007.h:134-135` |
| hsync_pulse_width | 10 | `esp_lcd_ek79007/include/esp_lcd_ek79007.h:136` |
| hsync_back_porch | 160 | `esp_lcd_ek79007/include/esp_lcd_ek79007.h:137` |
| hsync_front_porch | 160 | `esp_lcd_ek79007/include/esp_lcd_ek79007.h:138` |
| vsync_pulse_width | 1 | `esp_lcd_ek79007/include/esp_lcd_ek79007.h:139` |
| vsync_back_porch | 23 | `esp_lcd_ek79007/include/esp_lcd_ek79007.h:140` |
| vsync_front_porch | 12 | `esp_lcd_ek79007/include/esp_lcd_ek79007.h:141` |
| Total H x V (header formula, line 122) | 1024+10+160+160 = 1354 x 600+1+23+12 = 636; 52 MHz / (1354*636) = 60.4 Hz | derived from the above |
| BSP macros (unused by driver) | `LCD_HSYNC 1344`, `HBP 160`, `HFP 160`, `VSYNC 635`, `VBP 23`, `VFP 12`. Names say "HSYNC/VSYNC" but values equal 1024+160+160 and 600+23+12, i.e. totals without pulse width. Disagrees with driver by the pulse widths | `bsp/display.h:43-48` |
| Sync polarity / clock edge flags | not found (driver macro sets none; ESP-IDF defaults) | `esp_lcd_ek79007/include/esp_lcd_ek79007.h:126-143` |

### Init sequence (all sent over DSI DBI/DCS, VC0, before DPI video starts)

Order in `panel_ek79007_init`: send init commands, then start DPI (`esp_lcd_ek79007/esp_lcd_ek79007.c:205-212`). Array `vendor_specific_init_default`
at `esp_lcd_ek79007/esp_lcd_ek79007.c:114-124` is used because the BSP passes no `init_cmds` (`bsp/board.c:457-462`).

| # | Cmd | Data | Delay after | Source |
|---|---|---|---|---|
| 0 | 0xB2 (pad control) | 0x10 (2-lane; 0x00 = 4-lane) | 0 | `esp_lcd_ek79007/esp_lcd_ek79007.c:22-24,131-148` |
| 1 | 0x80 | 0x8B | 0 | `esp_lcd_ek79007/esp_lcd_ek79007.c:116` |
| 2 | 0x81 | 0x78 | 0 | `esp_lcd_ek79007/esp_lcd_ek79007.c:117` |
| 3 | 0x82 | 0x84 | 0 | `esp_lcd_ek79007/esp_lcd_ek79007.c:118` |
| 4 | 0x83 | 0x88 | 0 | `esp_lcd_ek79007/esp_lcd_ek79007.c:119` |
| 5 | 0x84 | 0xA8 | 0 | `esp_lcd_ek79007/esp_lcd_ek79007.c:120` |
| 6 | 0x85 | 0xE3 | 0 | `esp_lcd_ek79007/esp_lcd_ek79007.c:121` |
| 7 | 0x86 | 0x88 | 0 | `esp_lcd_ek79007/esp_lcd_ek79007.c:122` |
| 8 | 0x11 (sleep out) | none (data_bytes 0; the 0x00 in the table is ignored) | 120 ms | `esp_lcd_ek79007/esp_lcd_ek79007.c:123` |

No display-on (0x29) is sent by the driver. After this the P4 DPI stream starts. Other panel ops (not used by BSP default):
MADCTL 0x36 bit0 = mirror X, bit1 = mirror Y, default 0x01 (`esp_lcd_ek79007/esp_lcd_ek79007.c:26-28,234-260`); invert uses INVON/INVOFF (`:262-277`).
Software reset (SWRESET) is used only if no reset GPIO (`:226-229`).

## Backlight

| Item | Value | Source |
|---|---|---|
| Control GPIO | GPIO32 (`BL_CTRL`) | `bsp/board.h:58`; schematic p1: GPIO32 -> R48 0R -> `BL_CTRL` |
| Driver | LEDC PWM, low-speed mode, timer 1, 10-bit, 5 kHz, default channel 1 | `bsp/board.c:336-350`; `bsp/Kconfig:87-93` |
| Polarity | Output inverted in LEDC (`output_invert = 1`), so duty 0 = pin high = backlight off; duty 1023 = pin low = full on | `bsp/board.c:344,369` |
| Why inverted | `BL_CTRL` -> R87 10K -> LED boost AP3032 FB node (R85 68K, C93 100 nF, R83 5.1K, R86 1.3R sense). High pin raises FB, so lowers LED current. PWM is an analog-dimming injection, not a switch | schematic p1 (7inch Display block) |
| Default state | Pin low (reset/idle) = full brightness; no enable pin besides this | derived from schematic p1 |
| I2C expander / MCU backlight | not found (none on board) | schematic p1 |

## I2C

| Item | Value | Source |
|---|---|---|
| Bus | one bus, net `ESP_I2C_SDA`/`ESP_I2C_SCL` | schematic p1 |
| SDA / SCL | GPIO7 / GPIO8 | `bsp/board.h:46-47`; wiki L406; schematic p1 |
| Controller | BSP uses I2C port 1 (Kconfig default; range 0-1) | `bsp/Kconfig:10-15` |
| Speed | 400 kHz (fast mode default; 100 kHz if disabled) | `bsp/Kconfig:17-26`; `bsp/board.c:550` |
| Pull-ups | External 2.2k (R90, R91 to VCC3V3) on board. BSP enables internal pull-ups anyway; wiki says not needed | schematic p1 (Codec block); `bsp/board.c:85`; wiki L420 |
| Glitch filter | 7 | `bsp/board.c:84` |

| Device | 7-bit addr | Source |
|---|---|---|
| GT911 touch | 0x5D, or 0x14 if not found (BSP probes 0x5D then 0x14; address constants are in the external `esp_lcd_touch_gt911` component, only the log strings "0x5d"/"0x14" are local) | `bsp/board.c:537-545` |
| ES8311 codec | 0x18 (BSP uses `ES8311_CODEC_DEFAULT_ADDR`, defined in external esp_codec_dev; wiki i2cdetect shows 18; CE pin pulled low via R94) | `bsp/board.c:262`; wiki L435; schematic p1 (R94 10K to AGND) |
| ES7210 mic ADC | 0x40 (BSP uses `ES7210_CODEC_DEFAULT_ADDR`, external; schematic note "0x40", A0/A1 low via R104/R105) | `bsp/board.c:46,310`; schematic p1 |
| Camera (CSI FPC J2) | shares `ESP_I2C_SCL/SDA` on connector; device address depends on module (OV5647 / SC2336 named in wiki) | schematic p1; wiki L621 |
| PH2.0 4-pin I2C header H10 | SCL/SDA via NDC7002N level shifter (M1, 4.7K pull-ups to VCC, H3 solder pad selects 3V3 or 5V) | schematic p1; schematic p2; wiki L269 |
| RTC chip | none; the CR1220 holder only feeds `ESP_VBAT` through D1 | schematic p1 (RTC BAT block) |
| I2C IO expander | not found | schematic p1 |

## GT911 touch

| Item | Value | Source |
|---|---|---|
| Bus / address | shared I2C, 0x5D or 0x14 | `bsp/board.c:537-545` |
| Reset | schematic: `RESET_TP` is on GPIO23 (GPIO23 -> R54 0R -> `RESET_TP`; touch FPC J3 pin 1). BSP sets `BSP_LCD_TOUCH_RST = NC` with comment "Shared with LCD reset", which disagrees with the schematic (LCD reset is GPIO33, touch reset is GPIO23) | `bsp/board.h:60`; `bsp/board.c:523`; schematic p1 |
| INT | schematic: `INT_TP` (J3 pin 4) only goes to test point TP1, no GPIO seen. BSP: NC | `bsp/board.h:61`; `bsp/board.c:524`; schematic p1 |
| Consequence | GT911 address is set by INT/RESET levels at reset, not controllable here; touch must be polled over I2C, or GPIO23 driven (not done by BSP). Because no pin drives INT, the BSP probes both addresses | derived |
| Active levels | reset 0, interrupt 0 | `bsp/board.c:525-528` |
| Config range | x_max 1024, y_max 600 | `bsp/board.c:521-522` |
| Axis flags (default and `bsp_display_start`) | swap_xy 0, mirror_x 1, mirror_y 1 (matches 180 deg display rotation) | `bsp/board.c:505-511,609-613` |
| I2C clock | 400 kHz | `bsp/board.c:550` |

## Audio

| Item | Value | Source |
|---|---|---|
| Codec | ES8311 (playback DAC) at 0x18; mic ADC ES7210 at 0x40 (4 mic inputs, 2 analog MEMS mics MIC1/MIC2 + AEC loopback of ES8311 OUTP/OUTN) | `bsp/board.c:262,310`; schematic p1; wiki L269 |
| I2S port | `CONFIG_BSP_I2S_NUM`, default 1 (range 0-2); duplex, master | `bsp/Kconfig:30-35`; `bsp/board.c:201` |
| MCLK | GPIO13 | `bsp/board.h:51`; wiki L523; schematic p1 |
| BCLK / SCLK | GPIO12 | `bsp/board.h:50`; wiki L525 |
| WS / LRCK | GPIO10 | `bsp/board.h:52`; wiki L529 |
| DOUT (P4 -> ES8311 DSDIN) | GPIO9 | `bsp/board.h:53`; wiki L531 (`DSDIN`) |
| DIN (ES7210 SDOUT/ES8311 ASDOUT -> P4) | GPIO11 | `bsp/board.h:54`; wiki L527 (`ASDOUT`); schematic p1 (ES7210 SDOUT1 via R114 51R) |
| Signal inversion | none (mclk/bclk/ws not inverted) | `bsp/board.c:57-59` |
| Format | I2S Philips, 16-bit mono slot, default 22050 Hz in BSP; P4 is master (`master_mode = false` on codec = codec slave); MCLK used | `bsp/board.c:64-67,206,279-280` |
| MCLK multiple | not set in BSP (ESP-IDF default `I2S_MCLK_MULTIPLE_256` via `I2S_STD_CLK_DEFAULT_CONFIG`; constant is in IDF, not local) | `bsp/board.c:66` |
| PA | NS4150B, enable GPIO53, active high (`pa_reverted = false`) | `bsp/board.h:55`; `bsp/board.c:277-278`; wiki L533; schematic p1 |
| Gain info | PA 5.0 V, DAC 3.3 V | `bsp/board.c:268-271` |
| ES8311 mode | DAC only, analog (not digital mic) | `bsp/board.c:276,281` |
| Speaker | PH2.0 2-pin H7, polarity independent (bridged output) | wiki L269; schematic p1 |

## microSD (SDMMC slot 0)

| Item | Value | Source |
|---|---|---|
| Slot | SDMMC slot 0 (IO MUX pins, no matrix) | `bsp/board.c:124,140` |
| Bus width | 4 | `bsp/board.c:143`; wiki L445 |
| CLK / CMD | GPIO43 / GPIO44 | `bsp/board.h:68-69`; wiki L469-470; schematic p1 |
| D0 / D1 / D2 / D3 | GPIO39 / 40 / 41 / 42 | `bsp/board.h:64-67`; wiki L471-474; schematic p1 |
| Card detect / WP | none used (`SDMMC_SLOT_NO_CD`, `NO_WP`); socket CD switch is wired to nothing seen, not to a GPIO | `bsp/board.c:141-142`; schematic p1 |
| Speed | `SDMMC_FREQ_HIGHSPEED` (40 MHz); wiki also says default 20 MHz | `bsp/board.c:125`; wiki L449-451 |
| Pull-ups | 1K external (R5-R10) on D0-D3, CMD to `ESP_LDO_VO4`; wiki also sets internal pull-up flag | schematic p1; wiki L475 |
| Signal-level LDO | on-chip LDO channel 4 (`ESP_LDO_VO4`) via `sd_pwr_ctrl_new_on_chip_ldo`; voltage is managed by the host driver (3.3 V/1.8 V), not set in BSP | `bsp/board.c:127-137`; schematic p1 |
| Card power switch | GPIO45 gates P-FET Q1 (AO3401) from ESP_3V3 to `SD1_VDD`. R29 10K pulls gate low, so card power is ON by default. Drive GPIO45 high to cut power. BSP never touches GPIO45 | schematic p1 (MicroSD block); `bsp/board.c` (no reference) |

## ESP32-C6 (Wi-Fi 6 / BT co-processor, ESP32-C6-MINI-1-N4, SDIO slave)

The BSP and `esp_lcd_ek79007` do not mention the C6; facts below are from the schematic and wiki. SDIO is on P4 SDMMC slot 1 (inferred, IO MUX pins GPIO14-19 are the slot 1 pins).

| Signal | P4 GPIO | C6 pin | Source |
|---|---|---|---|
| SDIO CLK | GPIO18 | IO19 | schematic p1 (R20 / R130 rows; mapping by C6 SDIO fixed pins, inferred) |
| SDIO CMD | GPIO19 | IO18 | schematic p1 (same note) |
| SDIO D0 | GPIO14 | IO20 | schematic p1 (R19) |
| SDIO D1 | GPIO15 | IO21 | schematic p1 (R18) |
| SDIO D2 | GPIO16 | IO22 | schematic p1 (R16) |
| SDIO D3 | GPIO17 | IO23 | schematic p1 (R15) |
| C6 reset (CHIP_PU) | GPIO54 via R33 0R (R13 10K pull-up, C6 1 uF) | EN | schematic p1 |
| C6 IO2 | GPIO6 via R31 0R | IO2 | schematic p1 (purpose not stated) |
| SDIO line pull-ups | 51K to ESP_3V3 (R15,R16,R18,R19,R20,R130) | | schematic p1 |
| C6 UART / boot | header H4 (4-pin): C6 IO9 (boot strap), GND, U0RXD, U0TXD; for flashing C6 externally. Not connected to P4 GPIO | schematic p1, p2; wiki L269 |
| C6 IO8 | 10K pull-up (R27) | schematic p1 |

Exact SDIO net-to-pin mapping: the schematic rows list `GPIO17 R15 / GPIO16 R16 / GPIO15 R18 / GPIO14 R19 / GPIO18 R20 / GPIO19 R130` next to C6 pins IO23..IO19; the CLK/CMD assignment above follows the C6 SDIO slave pin definition and the P4 SDMMC slot 1 pin order, not an explicit net label. Wiki: Wi-Fi via SDIO, C6 as slave (wiki L241, L483).

## USB and UART

| Item | Value | Source |
|---|---|---|
| USB-Serial-JTAG | "USB 1.1 Type-C" connector H2 (silkscreen "USB"): P4 USB FS PHY pads GPIO24 (USB1P1_N) / GPIO25 (USB1P1_P), via TVS2. Wiki: "Type-C port USB 1.1 FS direct output, power, flashing, debugging" | schematic p1 (`USB1P1_P/N` at P4 pins 53/52), p2; wiki L269 |
| USB OTG 2.0 HS | Type-A host/OTG receptacle J1 (silkscreen "USB-OTG"): P4 dedicated USB HS pads DP/DM (`USBD_P/N`), `VBUS_OUT` from Core_5V through current-limited switch U2 (DIO7003), always enabled: 5 V whenever the frame is on, no power GPIO | schematic p1, p2; wiki L259, L269; `bsp/board.h:341` |
| USB-UART | CH343P (U6) on "USB TO UART" Type-C H1. Connected to P4 UART0 pins: CH343 TXD -> GPIO38 (P4 RX), CH343 RXD <- GPIO37 (P4 TX). Also on 4-pin header H8 (VCC, GND, GPIO37, GPIO38) | schematic p1, p2 |
| Auto-download | CH343 DTR/RTS -> EMH4T2R transistor pair -> `ESP_EN` (CHIP_PU) and `GPIO35` (boot strap) | schematic p1 |
| BOOT / RESET buttons | Key2 BOOT and Key1 RESET; BOOT is on strap GPIO35 and RESET on EN (inferred from the DTR/RTS circuit; switch nets not read explicitly) | schematic p1, p2; wiki L269 |
| Power switch | SW2 ON/OFF, slide switch | schematic p2 |

## Other onboard hardware

| Item | Facts | Source |
|---|---|---|
| RS485 | THVD1406 transceiver; TX GPIO26, RX GPIO27; direction automatic through S8050 (DE/RE driven from TX), no direction GPIO. Header H9 (A, B) | schematic p1; wiki L639 |
| CAN | TJA1051; TX GPIO22, RX GPIO21; header H11 | schematic p1; wiki L657 |
| Camera (MIPI CSI) | 15-pin 1.0 mm FPC J2, 2 data lanes (CSI_D0/D1, CSI_CLK) on dedicated pads, `CSI_REXT` 4.02K; `CSI_IO0`/`CSI_IO1` nets on connector (GPIO not identified); I2C shared `ESP_I2C`; PHY rail `ESP_LDO_VO3` | schematic p1; wiki L263, L269 |
| Header P3 (12-pin PH2.0) | 3V3, GND, GPIO2, 3, 4, 5, 28, 29, 30, 31, 34, 36 | schematic p2; schematic p1 |
| Header P1 (12-pin PH2.0) | BAT, GND, 3V3, VO4, GND, GPIO46, 47, 48, 49, 50, 51, 52 | schematic p2; schematic p1 |
| Battery | MX1.25 2-pin J4 (BAT) with ETA6098 charger (U20), SCT12A0 boost to 5 V. Red/green charge LED (Led1) is on the charger STAT, not a GPIO | schematic p1; wiki L269 |
| RTC battery | CR1220 holder (rechargeable 3-3.3 V only) to `ESP_VBAT` via D1; no RTC chip | schematic p1; wiki L269 |
| LEDs / buttons for user | none on GPIOs. BSP `BSP_CAPS_BUTTONS 0`, `BSP_CAPS_IMU 0` | `bsp/board.h:35,40`; schematic p1 |
| IMU / sensors | not found | `bsp/board.h:40` |
| SPIFFS | BSP mounts partition label `storage` at `/spiffs` (software only) | `bsp/Kconfig:60-70` |

## GPIO map by number (as seen on schematic p1 or BSP)

| GPIO | Use |
|---|---|
| 2,3,4,5,28,29,30,31,34,36,46-52 | free, on headers P3/P1 |
| 6 | C6 IO2 (via R31) |
| 7 / 8 | I2C SDA / SCL |
| 9 / 10 / 11 / 12 / 13 | I2S DSDIN (DOUT) / LRCK / ASDOUT (DIN) / SCLK / MCLK |
| 14-19 | C6 SDIO D0,D1,D2,D3,CLK,CMD |
| 20 | battery voltage: `BAT` via R92 200K / R93 100K (a third), ADC1 channel 4. With no cell it reads the charger output (~4.19 V) |
| 21 / 22 | CAN RX / TX |
| 23 | GT911 `RESET_TP` |
| 24 / 25 | USB-Serial-JTAG D- / D+ (USB1P1) |
| 26 / 27 | RS485 TX / RX |
| 32 | backlight PWM (inverted) |
| 33 | LCD reset |
| 35 | boot strap (BOOT button, auto-download) |
| 37 / 38 | UART0 TX / RX (CH343 and header H8) |
| 39-44 | SD D0-D3, CLK (43), CMD (44) |
| 45 | SD card power FET gate (low = on) |
| 53 | audio PA enable (high = on) |
| 54 | C6 reset |
| 0, 1, 20 | `GPIO20` label seen near header H8 region; use not determined. GPIO0, GPIO1: not found |

## DSI command failures

Panels ending in `22:62` and `20:68` ignore MADCTL, INVON and sleep out.
Reads return zeros. Original `20:6d` panel accepted MADCTL. All three use
EK79007 and same factory firmware. Clearing `ack_rqst_en` removed LP1
contention (INT_ST0 bit 20) without restoring DCS. Rotation runs in software.
Compare factory mirror behavior and ESP-IDF LP command timing and escape clock.
