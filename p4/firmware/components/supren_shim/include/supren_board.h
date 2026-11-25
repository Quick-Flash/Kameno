/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Board-neutral driver API. Exactly one board component (for example
 * components/board_crowpanel7) implements it; Rust declarations live in
 * p4/rust/platform-idf/src/board.rs. Functions return 0 on success or an
 * esp_err_t code. */

#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ---- Display ---------------------------------------------------------- */

#define SUPREN_DISPLAY_MAX_FBS 3

typedef struct {
    uint16_t width;
    uint16_t height;
    /* Bytes per row of a frame buffer (RGB565, little-endian pixels). */
    uint32_t stride_bytes;
    uint32_t num_fbs;
    uint16_t *fbs[SUPREN_DISPLAY_MAX_FBS];
} supren_display_info_t;

/* Power the panel, start scanout from fbs[0] and fill *info. Backlight off. */
int32_t supren_display_init(supren_display_info_t *info);
/* Scan out fbs[index] from the next frame (writes CPU cache back first). */
int32_t supren_display_present(uint32_t index);
/* Backlight 0-100 %. */
int32_t supren_display_backlight(uint32_t percent);

/* ---- Touch ------------------------------------------------------------ */

#define SUPREN_TOUCH_MAX_POINTS 5

typedef struct {
    uint16_t x;
    uint16_t y;
    uint16_t strength;
    uint16_t id;
} supren_touch_point_t;

int32_t supren_touch_init(void);
/* Read the controller; returns the number of points written (0..max) or a
 * negative esp_err_t. */
int32_t supren_touch_read(supren_touch_point_t *points, uint32_t max);

/* ---- SD card (raw 512-byte sectors; FAT runs in Rust) ------------------ */

int32_t supren_sd_init(uint32_t *sector_count, uint32_t *sector_size);
/* Blocking; buf may be any internal-RAM buffer of count * 512 bytes. */
int32_t supren_sd_read(uint32_t lba, uint32_t count, void *buf);
int32_t supren_sd_write(uint32_t lba, uint32_t count, const void *buf);

/* ---- Audio out (16-bit stereo PCM) ------------------------------------ */

int32_t supren_audio_init(uint32_t sample_rate);
/* Change the sample rate (e.g. per emulated console). */
int32_t supren_audio_set_rate(uint32_t sample_rate);
/* Amplifier on (1) or off (0). */
int32_t supren_audio_amp(uint32_t on);
/* Non-blocking: queues what fits and returns bytes accepted (or a negative
 * esp_err_t). supren_audio_tx_ready fires when space frees up. */
int32_t supren_audio_write(const int16_t *stereo, uint32_t bytes);

/* ---- Wi-Fi ------------------------------------------------------------ */

typedef struct {
    char ssid[33];
    int8_t rssi;
    uint8_t channel;
    uint8_t auth; /* wifi_auth_mode_t */
} supren_wifi_ap_t;

enum {
    SUPREN_WIFI_EVENT_SCAN_DONE = 1,
    SUPREN_WIFI_EVENT_CONNECTED = 2,
    SUPREN_WIFI_EVENT_DISCONNECTED = 3, /* arg: reason */
    SUPREN_WIFI_EVENT_GOT_IP = 4,       /* arg: IPv4, network byte order */
};

int32_t supren_wifi_init(void);
int32_t supren_wifi_scan_start(void);
/* Returns the number of records written or a negative esp_err_t. */
int32_t supren_wifi_scan_results(supren_wifi_ap_t *out, uint32_t max);
int32_t supren_wifi_connect(const char *ssid, const char *password);
/* Also run an access point (station stays up); phones join it directly.
 * Its address is 192.168.4.1. Password shorter than 8 bytes = open. */
int32_t supren_wifi_start_ap(const char *ssid, const char *password, const char *address);

/* ---- Game controllers (BLE HID) --------------------------------------- */

enum {
    SUPREN_GAMEPAD_CONNECTED = 1,    /* data: HID report map */
    SUPREN_GAMEPAD_INPUT = 2,        /* report_id + data: input report */
    SUPREN_GAMEPAD_DISCONNECTED = 3,
    SUPREN_GAMEPAD_SCAN_EMPTY = 4,   /* pairing scan found nothing */
};

int32_t supren_ble_init(void);
/* Scan for `seconds`, then connect the first gamepad (or HID device). */
int32_t supren_ble_pair(uint32_t seconds);
/* Advertise (non-connectable, ~150 ms) `name` and manufacturer data `mfg`
 * (company id first), replacing any earlier beacon. ESP_ERR_INVALID_STATE
 * until the host has synced with the controller. */
int32_t supren_ble_beacon(const char *name, const uint8_t *mfg, uint32_t mfg_len);

/* ---- USB device (CDC-ACM) --------------------------------------------- */

int32_t supren_usb_cdc_init(void);
/* Non-blocking: queues what fits; returns bytes accepted. */
int32_t supren_usb_cdc_write(const uint8_t *data, uint32_t len);

/* ---- Implemented in Rust (called from board code) ---------------------- */

/* DPI scanout finished a frame (ISR context). */
void supren_display_vsync(void);
/* An audio DMA buffer finished sending (ISR context). */
void supren_audio_tx_ready(void);
/* Game controller event (HID host task context). */
void supren_gamepad_event(uint32_t event, uint32_t report_id, const uint8_t *data, uint32_t len);
/* USB CDC bytes received (TinyUSB task context). */
void supren_usb_rx(const uint8_t *data, uint32_t len);
/* Wi-Fi event (event-loop task context). */
void supren_wifi_event(uint32_t event, uint32_t arg);

#ifdef __cplusplus
}
#endif
