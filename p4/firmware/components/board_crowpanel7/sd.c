/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* CrowPanel Advanced 7" microSD: SDMMC slot 0, 1-bit (CLK 43, CMD 44,
 * D0 39). D1-D3 are not wired to the card: IO40/IO42 are the touch
 * controller's reset and interrupt. Raw sector access only; the FAT
 * filesystem runs in Rust (embedded-fatfs), as on the RP2350 firmware. */

#include "driver/sdmmc_host.h"
#include "esp_check.h"
#include "esp_log.h"
#include "sdmmc_cmd.h"
#include "supren_board.h"

static const char *TAG = "crowpanel7_sd";

static sdmmc_card_t s_card;
static bool s_ready;

int32_t supren_sd_init(uint32_t *sector_count, uint32_t *sector_size)
{
    sdmmc_host_t host = SDMMC_HOST_DEFAULT();
    host.slot = SDMMC_HOST_SLOT_0;
    host.max_freq_khz = SDMMC_FREQ_DEFAULT;

    sdmmc_slot_config_t slot = SDMMC_SLOT_CONFIG_DEFAULT();
    slot.clk = GPIO_NUM_43;
    slot.cmd = GPIO_NUM_44;
    slot.d0 = GPIO_NUM_39;
    slot.width = 1;
    slot.flags |= SDMMC_SLOT_FLAG_INTERNAL_PULLUP;

    if (!s_ready) {
        ESP_RETURN_ON_ERROR(sdmmc_host_init(), TAG, "host");
        ESP_RETURN_ON_ERROR(sdmmc_host_init_slot(host.slot, &slot), TAG, "slot");
    }
    esp_err_t err = sdmmc_card_init(&host, &s_card);
    if (err != ESP_OK) {
        ESP_LOGW(TAG, "no card (%s)", esp_err_to_name(err));
        return err;
    }
    s_ready = true;
    sdmmc_card_print_info(stdout, &s_card);
    *sector_count = (uint32_t)s_card.csd.capacity;
    *sector_size = (uint32_t)s_card.csd.sector_size;
    return ESP_OK;
}

int32_t supren_sd_read(uint32_t lba, uint32_t count, void *buf)
{
    if (!s_ready) {
        return ESP_ERR_INVALID_STATE;
    }
    return sdmmc_read_sectors(&s_card, buf, lba, count);
}

int32_t supren_sd_write(uint32_t lba, uint32_t count, const void *buf)
{
    if (!s_ready) {
        return ESP_ERR_INVALID_STATE;
    }
    return sdmmc_write_sectors(&s_card, buf, lba, count);
}
