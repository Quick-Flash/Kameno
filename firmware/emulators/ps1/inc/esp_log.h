/* SPDX-License-Identifier: GPL-3.0-or-later */
/* Stands in for the ESP-IDF header of this name, for `unai/`. */
#include <stdio.h>
#define ESP_LOGI(tag, format, ...) printf(tag ": " format "\n", ##__VA_ARGS__)
#define ESP_LOGE ESP_LOGI
#define ESP_LOGW ESP_LOGI
