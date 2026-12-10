/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#include "driver/uart.h"
#include "driver/uart_vfs.h"
#include "esp_chip_info.h"
#include "esp_log.h"
#include "esp_system.h"
#include "supren_shim.h"

static const char *TAG = "main";

/* Console output through the UART driver's transmit buffer: without it
 * every printf busy-waits about 87 us per character at 115200 baud, so each
 * log line stalled its core for several milliseconds (audible in games). */
static void buffered_console(void)
{
    const int uart = CONFIG_ESP_CONSOLE_UART_NUM;
    if (uart_driver_install(uart, 256, 8192, 0, NULL, 0) == ESP_OK) {
        uart_vfs_dev_use_driver(uart);
    }
}

void app_main(void)
{
    buffered_console();
    esp_chip_info_t chip;
    esp_chip_info(&chip);
    ESP_LOGI(TAG, "Supren P4: %d cores, chip revision v%d.%d", chip.cores,
             chip.revision / 100, chip.revision % 100);
    ESP_LOGI(TAG, "Reset reason: %d", esp_reset_reason());
    supren_start();
}
