/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Rescue app entry: mount the SD card (CrowPanel 7" pins, as
 * board_crowpanel7/sd.c) and hand over to Rust (supren-rescue), which
 * installs a pending update and boots Supren. C only for the IDF config
 * structs. */

#include <stdbool.h>
#include "driver/sdmmc_host.h"
#include "esp_log.h"
#include "esp_vfs_fat.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "sdmmc_cmd.h"

void supren_rescue_run(bool sd_mounted);

static const char *TAG = "rescue";

static sdmmc_card_t *mount_sd(void)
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

    const esp_vfs_fat_sdmmc_mount_config_t mount = {
        .format_if_mount_failed = false,
        .max_files = 2,
        .allocation_unit_size = 16 * 1024,
    };
    sdmmc_card_t *card = NULL;
    esp_err_t err = esp_vfs_fat_sdmmc_mount("/sd", &host, &slot, &mount, &card);
    if (err != ESP_OK) {
        ESP_LOGW(TAG, "SD not mounted (%s)", esp_err_to_name(err));
        return NULL;
    }
    return card;
}

void app_main(void)
{
    for (;;) {
        sdmmc_card_t *card = mount_sd();
        supren_rescue_run(card != NULL);
        /* Only returns when there is no valid Supren image: try again. */
        if (card) {
            esp_vfs_fat_sdcard_unmount("/sd", card);
        }
        vTaskDelay(pdMS_TO_TICKS(5000));
    }
}
