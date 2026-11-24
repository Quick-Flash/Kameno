/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Wi-Fi through the on-board ESP32-C6: esp_wifi_remote over ESP-Hosted
 * (SDIO, see sdkconfig.defaults.crowpanel7). The standard esp_wifi API is
 * forwarded to the C6; events arrive on the default event loop and are
 * passed to Rust through supren_wifi_event. */

#include <stdlib.h>
#include <string.h>

#include "esp_check.h"
#include "esp_event.h"
#include "esp_log.h"
#include "esp_netif.h"
#include "esp_wifi.h"
#include "nvs_flash.h"
#include "supren_board.h"

static const char *TAG = "crowpanel7_wifi";

static void on_event(void *arg, esp_event_base_t base, int32_t id, void *data)
{
    (void)arg;
    if (base == WIFI_EVENT) {
        switch (id) {
        case WIFI_EVENT_SCAN_DONE:
            supren_wifi_event(SUPREN_WIFI_EVENT_SCAN_DONE, 0);
            break;
        case WIFI_EVENT_STA_CONNECTED:
            supren_wifi_event(SUPREN_WIFI_EVENT_CONNECTED, 0);
            break;
        case WIFI_EVENT_STA_DISCONNECTED: {
            const wifi_event_sta_disconnected_t *d = data;
            supren_wifi_event(SUPREN_WIFI_EVENT_DISCONNECTED, d ? d->reason : 0);
            break;
        }
        default:
            break;
        }
    } else if (base == IP_EVENT && id == IP_EVENT_STA_GOT_IP) {
        const ip_event_got_ip_t *ip = data;
        supren_wifi_event(SUPREN_WIFI_EVENT_GOT_IP, ip ? ip->ip_info.ip.addr : 0);
    }
}

int32_t supren_wifi_init(void)
{
    esp_err_t err = nvs_flash_init();
    if (err == ESP_ERR_NVS_NO_FREE_PAGES || err == ESP_ERR_NVS_NEW_VERSION_FOUND) {
        ESP_RETURN_ON_ERROR(nvs_flash_erase(), TAG, "nvs erase");
        err = nvs_flash_init();
    }
    ESP_RETURN_ON_ERROR(err, TAG, "nvs");
    ESP_RETURN_ON_ERROR(esp_netif_init(), TAG, "netif");
    err = esp_event_loop_create_default();
    if (err != ESP_OK && err != ESP_ERR_INVALID_STATE) {
        return err;
    }
    esp_netif_create_default_wifi_sta();
    esp_netif_create_default_wifi_ap();

    wifi_init_config_t cfg = WIFI_INIT_CONFIG_DEFAULT();
    ESP_RETURN_ON_ERROR(esp_wifi_init(&cfg), TAG, "wifi init (C6 link)");
    ESP_RETURN_ON_ERROR(esp_event_handler_register(WIFI_EVENT, ESP_EVENT_ANY_ID, on_event, NULL), TAG, "events");
    ESP_RETURN_ON_ERROR(esp_event_handler_register(IP_EVENT, IP_EVENT_STA_GOT_IP, on_event, NULL), TAG, "ip events");
    ESP_RETURN_ON_ERROR(esp_wifi_set_mode(WIFI_MODE_STA), TAG, "mode");
    ESP_RETURN_ON_ERROR(esp_wifi_start(), TAG, "start");
    ESP_LOGI(TAG, "Wi-Fi started via ESP32-C6");
    return ESP_OK;
}

int32_t supren_wifi_scan_start(void)
{
    const wifi_scan_config_t cfg = {0};
    return esp_wifi_scan_start(&cfg, false);
}

int32_t supren_wifi_scan_results(supren_wifi_ap_t *out, uint32_t max)
{
    uint16_t n = (uint16_t)(max > 64 ? 64 : max);
    wifi_ap_record_t *recs = calloc(n ? n : 1, sizeof(*recs));
    if (!recs) {
        return -ESP_ERR_NO_MEM;
    }
    esp_err_t err = esp_wifi_scan_get_ap_records(&n, recs);
    if (err != ESP_OK) {
        free(recs);
        return -err;
    }
    for (uint16_t i = 0; i < n; i++) {
        memset(&out[i], 0, sizeof(out[i]));
        memcpy(out[i].ssid, recs[i].ssid, sizeof(out[i].ssid) - 1);
        out[i].rssi = recs[i].rssi;
        out[i].channel = recs[i].primary;
        out[i].auth = (uint8_t)recs[i].authmode;
    }
    free(recs);
    return n;
}

int32_t supren_wifi_connect(const char *ssid, const char *password)
{
    wifi_config_t cfg = {0};
    strlcpy((char *)cfg.sta.ssid, ssid, sizeof(cfg.sta.ssid));
    strlcpy((char *)cfg.sta.password, password, sizeof(cfg.sta.password));
    ESP_RETURN_ON_ERROR(esp_wifi_set_config(WIFI_IF_STA, &cfg), TAG, "config");
    return esp_wifi_connect();
}

int32_t supren_wifi_start_ap(const char *ssid, const char *password)
{
    wifi_config_t cfg = {0};
    strlcpy((char *)cfg.ap.ssid, ssid, sizeof(cfg.ap.ssid));
    strlcpy((char *)cfg.ap.password, password, sizeof(cfg.ap.password));
    cfg.ap.ssid_len = (uint8_t)strlen(ssid);
    cfg.ap.channel = 6;
    cfg.ap.max_connection = 4;
    cfg.ap.authmode = strlen(password) >= 8 ? WIFI_AUTH_WPA2_PSK : WIFI_AUTH_OPEN;
    ESP_RETURN_ON_ERROR(esp_wifi_set_mode(WIFI_MODE_APSTA), TAG, "mode");
    ESP_RETURN_ON_ERROR(esp_wifi_set_config(WIFI_IF_AP, &cfg), TAG, "ap config");
    ESP_LOGI(TAG, "access point \"%s\" up", ssid);
    return ESP_OK;
}
