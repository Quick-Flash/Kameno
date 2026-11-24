/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* USB device on the OTG HS port (J16): one CDC-ACM interface carrying the
 * Supren protocol (COBS frames) to supren-gui. The host powers VBUS, which
 * is all this port supports. */

#include "esp_check.h"
#include "esp_log.h"
#include "supren_board.h"
#include "tinyusb.h"
#include "tinyusb_cdc_acm.h"
#include "tinyusb_default_config.h"

static const char *TAG = "crowpanel7_usb";

static void on_rx(int itf, cdcacm_event_t *event)
{
    (void)event;
    uint8_t buf[512];
    size_t n = 0;
    while (tinyusb_cdcacm_read(itf, buf, sizeof(buf), &n) == ESP_OK && n > 0) {
        supren_usb_rx(buf, (uint32_t)n);
    }
}

int32_t supren_usb_cdc_init(void)
{
    const tinyusb_config_t cfg = TINYUSB_DEFAULT_CONFIG();
    ESP_RETURN_ON_ERROR(tinyusb_driver_install(&cfg), TAG, "driver");
    const tinyusb_config_cdcacm_t acm = {
        .cdc_port = TINYUSB_CDC_ACM_0,
        .callback_rx = on_rx,
    };
    ESP_RETURN_ON_ERROR(tinyusb_cdcacm_init(&acm), TAG, "CDC-ACM");
    ESP_LOGI(TAG, "USB CDC-ACM device ready (OTG HS port)");
    return ESP_OK;
}

int32_t supren_usb_cdc_write(const uint8_t *data, uint32_t len)
{
    size_t queued = tinyusb_cdcacm_write_queue(TINYUSB_CDC_ACM_0, data, len);
    if (queued > 0) {
        (void)tinyusb_cdcacm_write_flush(TINYUSB_CDC_ACM_0, 0);
    }
    return (int32_t)queued;
}
