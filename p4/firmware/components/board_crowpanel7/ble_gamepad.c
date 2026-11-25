/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* BLE game controllers through the on-board ESP32-C6: NimBLE runs on the P4
 * with its HCI carried over ESP-Hosted (VHCI), and ESP-IDF's HID host
 * (HID-over-GATT) connects the pad. Report maps and input reports are
 * passed to Rust (hid-gamepad parses and decodes them). */

#include <string.h>

#include "esp_check.h"
#include "esp_hidh.h"
#include "esp_hosted.h"
#include "esp_log.h"
#include "freertos/FreeRTOS.h"
#include "freertos/semphr.h"
#include "freertos/task.h"
#include "host/ble_hs.h"
#include "nimble/nimble_port.h"
#include "nimble/nimble_port_freertos.h"
#include "nvs_flash.h"
#include "supren_board.h"

void ble_store_config_init(void);

#define APPEARANCE_JOYSTICK 0x03C3
#define APPEARANCE_GAMEPAD 0x03C4
#define UUID_HID_SERVICE 0x1812

static const char *TAG = "crowpanel7_ble";

static SemaphoreHandle_t s_scan_done;
static volatile bool s_synced;
static volatile bool s_scanning;
/* Best candidate of the current scan. */
static ble_addr_t s_found;
static bool s_found_valid;
static bool s_found_gamepad;

static void hidh_callback(void *arg, esp_event_base_t base, int32_t id, void *data)
{
    (void)arg;
    (void)base;
    esp_hidh_event_data_t *p = data;
    switch ((esp_hidh_event_t)id) {
    case ESP_HIDH_OPEN_EVENT: {
        if (!p->open.dev) {
            break;
        }
        const char *name = esp_hidh_dev_name_get(p->open.dev);
        ESP_LOGI(TAG, "connected: %s", name ? name : "?");
        size_t num = 0;
        esp_hid_raw_report_map_t *maps = NULL;
        if (esp_hidh_dev_report_maps_get(p->open.dev, &num, &maps) == ESP_OK && num > 0) {
            supren_gamepad_event(SUPREN_GAMEPAD_CONNECTED, 0, maps[0].data, maps[0].len);
        }
        break;
    }
    case ESP_HIDH_INPUT_EVENT:
        if (p->input.map_index == 0) {
            supren_gamepad_event(SUPREN_GAMEPAD_INPUT, p->input.report_id, p->input.data, p->input.length);
        }
        break;
    case ESP_HIDH_CLOSE_EVENT:
        ESP_LOGI(TAG, "disconnected");
        supren_gamepad_event(SUPREN_GAMEPAD_DISCONNECTED, 0, NULL, 0);
        esp_hidh_dev_free(p->close.dev);
        break;
    default:
        break;
    }
}

static int gap_event(struct ble_gap_event *event, void *arg)
{
    (void)arg;
    switch (event->type) {
    case BLE_GAP_EVENT_DISC: {
        struct ble_hs_adv_fields f;
        if (ble_hs_adv_parse_fields(&f, event->disc.data, event->disc.length_data) != 0) {
            return 0;
        }
        bool pad = f.appearance_is_present &&
                   (f.appearance == APPEARANCE_GAMEPAD || f.appearance == APPEARANCE_JOYSTICK);
        bool hid = pad;
        for (int i = 0; i < f.num_uuids16; i++) {
            hid |= ble_uuid_u16(&f.uuids16[i].u) == UUID_HID_SERVICE;
        }
        if (!hid) {
            return 0;
        }
        char name[32] = {0};
        if (f.name && f.name_len) {
            memcpy(name, f.name, f.name_len < sizeof(name) - 1 ? f.name_len : sizeof(name) - 1);
        }
        ESP_LOGI(TAG, "  HID device \"%s\" rssi %d%s", name, event->disc.rssi, pad ? " (gamepad)" : "");
        if (!s_found_valid || (pad && !s_found_gamepad)) {
            s_found = event->disc.addr;
            s_found_valid = true;
            s_found_gamepad = pad;
        }
        if (pad) {
            ble_gap_disc_cancel();
            xSemaphoreGive(s_scan_done);
        }
        return 0;
    }
    case BLE_GAP_EVENT_DISC_COMPLETE:
        xSemaphoreGive(s_scan_done);
        return 0;
    default:
        return 0;
    }
}

static void on_sync(void)
{
    s_synced = true;
    ESP_LOGI(TAG, "NimBLE host synced with the C6 controller");
}

static void on_reset(int reason)
{
    s_synced = false;
    ESP_LOGW(TAG, "NimBLE reset (%d)", reason);
}

static void nimble_host_task(void *param)
{
    (void)param;
    nimble_port_run();
    nimble_port_freertos_deinit();
}

static void scan_task(void *arg)
{
    uint32_t seconds = (uint32_t)(uintptr_t)arg;
    s_found_valid = false;
    s_found_gamepad = false;
    xSemaphoreTake(s_scan_done, 0);

    uint8_t own_addr_type = 0;
    int rc = ble_hs_id_infer_auto(0, &own_addr_type);
    struct ble_gap_disc_params params = {
        .itvl = 0x50,
        .window = 0x30,
        .filter_duplicates = 1,
        .passive = 0,
    };
    if (rc == 0) {
        ESP_LOGI(TAG, "scanning %lu s for BLE HID devices", (unsigned long)seconds);
        rc = ble_gap_disc(own_addr_type, (int32_t)(seconds * 1000), &params, gap_event, NULL);
    }
    if (rc == 0) {
        xSemaphoreTake(s_scan_done, pdMS_TO_TICKS(seconds * 1000 + 2000));
    } else {
        ESP_LOGW(TAG, "scan failed to start (%d)", rc);
    }
    if (s_found_valid) {
        ESP_LOGI(TAG, "connecting");
        esp_hidh_dev_open(s_found.val, ESP_HID_TRANSPORT_BLE, s_found.type);
    } else {
        supren_gamepad_event(SUPREN_GAMEPAD_SCAN_EMPTY, 0, NULL, 0);
    }
    s_scanning = false;
    vTaskDelete(NULL);
}

int32_t supren_ble_init(void)
{
    esp_err_t err = nvs_flash_init();
    if (err == ESP_ERR_NVS_NO_FREE_PAGES || err == ESP_ERR_NVS_NEW_VERSION_FOUND) {
        ESP_RETURN_ON_ERROR(nvs_flash_erase(), TAG, "nvs erase");
        err = nvs_flash_init();
    }
    if (err != ESP_OK && err != ESP_ERR_INVALID_STATE) {
        return err;
    }
    s_scan_done = xSemaphoreCreateBinary();
    if (!s_scan_done) {
        return ESP_ERR_NO_MEM;
    }
    /* The Bluetooth controller runs on the C6; ESP-Hosted starts it and
     * carries HCI over SDIO. Without this, every HCI command times out. */
    esp_hosted_coprocessor_fwver_t fw;
    if (esp_hosted_get_coprocessor_fwversion(&fw) == ESP_OK) {
        ESP_LOGI(TAG, "C6 firmware %lu.%lu.%lu", (unsigned long)fw.major1, (unsigned long)fw.minor1,
                 (unsigned long)fw.patch1);
    }
    /* The C6 is not reset when the P4 reboots, so its controller may still
     * be initialized and enabled from the previous boot: errors here are
     * only warnings; NimBLE's HCI sync below is the real check. */
    err = esp_hosted_bt_controller_init();
    if (err != ESP_OK) {
        ESP_LOGW(TAG, "C6 BT controller init: %s (already running?)", esp_err_to_name(err));
    }
    err = esp_hosted_bt_controller_enable();
    if (err != ESP_OK) {
        ESP_LOGW(TAG, "C6 BT controller enable: %s (already enabled?)", esp_err_to_name(err));
    }
    ESP_RETURN_ON_ERROR(nimble_port_init(), TAG, "NimBLE");
    ble_hs_cfg.sync_cb = on_sync;
    ble_hs_cfg.reset_cb = on_reset;
    ble_hs_cfg.store_status_cb = ble_store_util_status_rr;
    /* Pads pair with "just works": bond, no MITM. */
    ble_hs_cfg.sm_io_cap = BLE_HS_IO_NO_INPUT_OUTPUT;
    ble_hs_cfg.sm_bonding = 1;
    ble_hs_cfg.sm_mitm = 0;
    ble_hs_cfg.sm_sc = 1;
    ble_hs_cfg.sm_our_key_dist = BLE_SM_PAIR_KEY_DIST_ENC | BLE_SM_PAIR_KEY_DIST_ID;
    ble_hs_cfg.sm_their_key_dist = BLE_SM_PAIR_KEY_DIST_ENC | BLE_SM_PAIR_KEY_DIST_ID;

    const esp_hidh_config_t cfg = {
        .callback = hidh_callback,
        .event_stack_size = 4096,
        .callback_arg = NULL,
    };
    ESP_RETURN_ON_ERROR(esp_hidh_init(&cfg), TAG, "hid host");
    ble_store_config_init();
    nimble_port_freertos_init(nimble_host_task);
    ESP_LOGI(TAG, "BLE HID host started");
    return ESP_OK;
}

int32_t supren_ble_pair(uint32_t seconds)
{
    if (!s_synced) {
        return ESP_ERR_INVALID_STATE;
    }
    if (s_scanning) {
        return ESP_ERR_INVALID_STATE;
    }
    s_scanning = true;
    if (xTaskCreate(scan_task, "ble_scan", 6144, (void *)(uintptr_t)seconds, 5, NULL) != pdPASS) {
        s_scanning = false;
        return ESP_ERR_NO_MEM;
    }
    return ESP_OK;
}

int32_t supren_ble_beacon(const char *name, const uint8_t *mfg, uint32_t mfg_len)
{
    if (!s_synced) {
        return ESP_ERR_INVALID_STATE;
    }
    struct ble_hs_adv_fields fields = {
        .flags = BLE_HS_ADV_F_DISC_GEN | BLE_HS_ADV_F_BREDR_UNSUP,
        .name = (const uint8_t *)name,
        .name_len = (uint8_t)strlen(name),
        .name_is_complete = 1,
        .mfg_data = mfg,
        .mfg_data_len = (uint8_t)mfg_len,
    };
    const struct ble_gap_adv_params params = {
        .conn_mode = BLE_GAP_CONN_MODE_NON,
        .disc_mode = BLE_GAP_DISC_MODE_GEN,
        .itvl_min = 0xd0, /* 130 ms */
        .itvl_max = 0x110, /* 170 ms */
    };
    uint8_t own_addr_type = 0;
    int rc = ble_hs_id_infer_auto(0, &own_addr_type);
    if (rc == 0) {
        ble_gap_adv_stop();
        rc = ble_gap_adv_set_fields(&fields);
    }
    if (rc == 0) {
        rc = ble_gap_adv_start(own_addr_type, NULL, BLE_HS_FOREVER, &params, NULL, NULL);
    }
    return rc == 0 ? ESP_OK : ESP_FAIL;
}
