/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#include "esp_chip_info.h"
#include "esp_log.h"
#include "esp_system.h"
#include "supren_shim.h"

static const char *TAG = "main";

void app_main(void)
{
    esp_chip_info_t chip;
    esp_chip_info(&chip);
    ESP_LOGI(TAG, "Supren P4: %d cores, chip revision v%d.%d", chip.cores,
             chip.revision / 100, chip.revision % 100);
    ESP_LOGI(TAG, "Reset reason: %d", esp_reset_reason());
    supren_start();
}
