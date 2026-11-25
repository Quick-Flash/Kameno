# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

idf_component_register(
    SRCS "rescue_main.c"
    REQUIRES rescue_rust fatfs sdmmc esp_driver_sdmmc vfs
)
