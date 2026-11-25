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
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "lwip/sockets.h"
#include "supren_board.h"

static const char *TAG = "crowpanel7_wifi";
static esp_netif_t *ap_netif;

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
        case WIFI_EVENT_AP_STACONNECTED:
            ESP_LOGI(TAG, "hotspot client connected");
            break;
        case WIFI_EVENT_AP_STADISCONNECTED:
            ESP_LOGI(TAG, "hotspot client disconnected");
            break;
        default:
            break;
        }
    } else if (base == IP_EVENT && id == IP_EVENT_STA_GOT_IP) {
        const ip_event_got_ip_t *ip = data;
        supren_wifi_event(SUPREN_WIFI_EVENT_GOT_IP, ip ? ip->ip_info.ip.addr : 0);
    } else if (base == IP_EVENT && id == IP_EVENT_ASSIGNED_IP_TO_CLIENT && data) {
        const ip_event_assigned_ip_to_client_t *client = data;
        ESP_LOGI(TAG, "hotspot issued " IPSTR, IP2STR(&client->ip));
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
    ap_netif = esp_netif_create_default_wifi_ap();

    wifi_init_config_t cfg = WIFI_INIT_CONFIG_DEFAULT();
    ESP_RETURN_ON_ERROR(esp_wifi_init(&cfg), TAG, "wifi init (C6 link)");
    ESP_RETURN_ON_ERROR(esp_event_handler_register(WIFI_EVENT, ESP_EVENT_ANY_ID, on_event, NULL), TAG, "events");
    ESP_RETURN_ON_ERROR(esp_event_handler_register(IP_EVENT, IP_EVENT_STA_GOT_IP, on_event, NULL), TAG, "ip events");
    ESP_RETURN_ON_ERROR(esp_event_handler_register(IP_EVENT, IP_EVENT_ASSIGNED_IP_TO_CLIENT, on_event, NULL), TAG, "dhcp events");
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

/* Answer standard single-question DNS requests on the AP. AAAA and other
 * types receive an empty answer so clients can fall back to IPv4. */
static size_t portal_dns_reply(uint8_t *packet, size_t len, const esp_ip4_addr_t *ip)
{
    if (len < 17 || (packet[2] & 0xf8) || packet[4] != 0 || packet[5] != 1) {
        return 0;
    }
    size_t end = 12;
    while (end < len && packet[end] != 0) {
        if (packet[end] > 63) {
            return 0;
        }
        end += 1 + packet[end];
    }
    if (end + 5 > len) {
        return 0;
    }
    bool answer = packet[end + 1] == 0 && packet[end + 2] == 1 &&
                  packet[end + 3] == 0 && packet[end + 4] == 1;
    end += 5;
    packet[2] = 0x84 | (packet[2] & 1);
    packet[3] = 0;
    memset(packet + 6, 0, 6);
    if (answer) {
        const uint8_t record[] = {0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 0, 0, 4};
        packet[7] = 1;
        memcpy(packet + end, record, sizeof(record));
        end += sizeof(record);
        memcpy(packet + end, &ip->addr, sizeof(ip->addr));
        end += sizeof(ip->addr);
    }
    return end;
}

static void portal_dns(void *arg)
{
    esp_netif_ip_info_t info;
    int fd = -1;
    if (esp_netif_get_ip_info(arg, &info) == ESP_OK) {
        fd = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
        struct sockaddr_in addr = {
            .sin_family = AF_INET,
            .sin_port = htons(53),
            .sin_addr.s_addr = info.ip.addr,
        };
        if (fd >= 0 && bind(fd, (struct sockaddr *)&addr, sizeof(addr)) == 0) {
            ESP_LOGI(TAG, "captive DNS listening on " IPSTR, IP2STR(&info.ip));
            uint8_t packet[512 + 16];
            for (;;) {
                struct sockaddr_in peer;
                socklen_t peer_len = sizeof(peer);
                int len = recvfrom(fd, packet, 512, 0, (struct sockaddr *)&peer, &peer_len);
                if (len < 0) {
                    break;
                }
                size_t reply = portal_dns_reply(packet, len, &info.ip);
                if (reply > 0) {
                    sendto(fd, packet, reply, 0, (struct sockaddr *)&peer, peer_len);
                }
            }
        }
    }
    ESP_LOGW(TAG, "captive portal DNS stopped");
    if (fd >= 0) {
        close(fd);
    }
    vTaskDelete(NULL);
}

static esp_err_t stop_ap_dhcp(void)
{
    esp_err_t err = esp_netif_dhcps_stop(ap_netif);
    return err == ESP_ERR_ESP_NETIF_DHCP_ALREADY_STOPPED ? ESP_OK : err;
}

static esp_err_t start_portal_dns(void)
{
    esp_netif_ip_info_t info;
    ESP_RETURN_ON_ERROR(esp_netif_get_ip_info(ap_netif, &info), TAG, "ap ip");
    esp_netif_dns_info_t dns = {.ip.type = ESP_IPADDR_TYPE_V4, .ip.u_addr.ip4 = info.ip};
    ESP_RETURN_ON_ERROR(stop_ap_dhcp(), TAG, "stop ap dhcp");
    uint8_t offer_dns = 1;
    esp_err_t err = esp_netif_dhcps_option(ap_netif, ESP_NETIF_OP_SET, ESP_NETIF_DOMAIN_NAME_SERVER,
                                &offer_dns, sizeof(offer_dns));
    if (err == ESP_OK) {
        err = esp_netif_set_dns_info(ap_netif, ESP_NETIF_DNS_MAIN, &dns);
    }
    esp_err_t restart = esp_netif_dhcps_start(ap_netif);
    if (err != ESP_OK) {
        return err;
    }
    ESP_RETURN_ON_ERROR(restart, TAG, "ap dhcp");
    return xTaskCreate(portal_dns, "portal_dns", 4096, ap_netif, 4, NULL) == pdPASS ? ESP_OK : ESP_ERR_NO_MEM;
}

int32_t supren_wifi_start_ap(const char *ssid, const char *password, const char *address)
{
    wifi_config_t cfg = {0};
    strlcpy((char *)cfg.ap.ssid, ssid, sizeof(cfg.ap.ssid));
    strlcpy((char *)cfg.ap.password, password, sizeof(cfg.ap.password));
    cfg.ap.ssid_len = (uint8_t)strlen(ssid);
    cfg.ap.channel = 6;
    cfg.ap.max_connection = 4;
    cfg.ap.authmode = strlen(password) >= 8 ? WIFI_AUTH_WPA2_PSK : WIFI_AUTH_OPEN;
    esp_netif_ip_info_t ip = {0};
    ESP_RETURN_ON_ERROR(esp_netif_str_to_ip4(address, &ip.ip), TAG, "ap address");
    ip.gw = ip.ip;
    IP4_ADDR(&ip.netmask, 255, 255, 255, 0);
    ESP_RETURN_ON_ERROR(stop_ap_dhcp(), TAG, "stop ap dhcp before setting address");
    ESP_RETURN_ON_ERROR(esp_netif_set_ip_info(ap_netif, &ip), TAG, "set ap address");
    ESP_RETURN_ON_ERROR(esp_wifi_set_mode(WIFI_MODE_APSTA), TAG, "mode");
    ESP_RETURN_ON_ERROR(esp_wifi_set_config(WIFI_IF_AP, &cfg), TAG, "ap config");
    esp_err_t portal = start_portal_dns();
    if (portal != ESP_OK) {
        ESP_LOGW(TAG, "captive portal DNS unavailable: %s", esp_err_to_name(portal));
    }
    ESP_LOGI(TAG, "access point \"%s\" up", ssid);
    return ESP_OK;
}
