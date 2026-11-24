/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Raw access to the "storage" flash partition (partitions.csv), which
 * holds Supren's sequential-storage key-value map, as PERSISTENT_FLASH
 * does on the RP2350. */

#include "esp_partition.h"
#include "supren_shim.h"

static const esp_partition_t *s_part;

int32_t supren_storage_open(uint32_t *size, uint32_t *erase_size)
{
    s_part = esp_partition_find_first(ESP_PARTITION_TYPE_DATA, ESP_PARTITION_SUBTYPE_ANY, "storage");
    if (!s_part) {
        return ESP_ERR_NOT_FOUND;
    }
    *size = s_part->size;
    *erase_size = s_part->erase_size;
    return ESP_OK;
}

int32_t supren_storage_read(uint32_t offset, uint8_t *buf, uint32_t len)
{
    return s_part ? esp_partition_read(s_part, offset, buf, len) : ESP_ERR_INVALID_STATE;
}

int32_t supren_storage_write(uint32_t offset, const uint8_t *buf, uint32_t len)
{
    return s_part ? esp_partition_write(s_part, offset, buf, len) : ESP_ERR_INVALID_STATE;
}

int32_t supren_storage_erase(uint32_t offset, uint32_t len)
{
    return s_part ? esp_partition_erase_range(s_part, offset, len) : ESP_ERR_INVALID_STATE;
}
