# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

idf_component_register(
    SRCS "supren_shim.c" "supren_gfx.c" "supren_storage.c" "supren_profile.c"
    INCLUDE_DIRS "include"
    REQUIRES esp_driver_gptimer esp_timer esp_hw_support esp_mm freertos log heap esp_driver_ppa esp_driver_jpeg esp_partition
)
