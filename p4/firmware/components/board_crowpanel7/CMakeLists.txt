# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Elecrow CrowPanel Advanced 7" (DHE04107D): board drivers behind the
# board-neutral API in supren_shim/include/supren_board.h.
idf_component_register(
    SRCS "display.c" "touch.c" "sd.c" "audio.c" "wifi.c" "ble_gamepad.c" "usb_cdc.c"
    REQUIRES supren_shim esp_lcd esp_driver_ledc esp_driver_gpio esp_driver_i2c esp_driver_sdmmc sdmmc esp_driver_i2s esp_wifi esp_netif lwip esp_event nvs_flash bt esp_hid espressif__esp_hosted espressif__esp_tinyusb esp_hw_support
)

option(SUPREN_P4_PANEL_70HZ "Try the CrowPanel at a 60 MHz pixel clock" OFF)
if(SUPREN_P4_PANEL_70HZ)
    target_compile_definitions(${COMPONENT_LIB} PRIVATE SUPREN_P4_PANEL_70HZ=1)
endif()
