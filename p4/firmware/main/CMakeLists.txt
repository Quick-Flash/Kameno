# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

idf_component_register(
    SRCS "app_main.c"
    REQUIRES supren_shim supren_rust esp_system esp_driver_uart
)
