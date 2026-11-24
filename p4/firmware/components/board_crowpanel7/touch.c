/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* CrowPanel Advanced 7" touch: GT911 on I2C1 (SDA 45, SCL 46), reset IO40,
 * interrupt IO42 (Elecrow Lesson05). The bus is shared with the Crowtail
 * I2C connector. */

#include "driver/i2c_master.h"
#include "esp_check.h"
#include "esp_lcd_touch_gt911.h"
#include "esp_log.h"
#include "supren_board.h"

#define TOUCH_SDA 45
#define TOUCH_SCL 46
#define TOUCH_RST 40
#define TOUCH_INT 42
#define TOUCH_I2C_HZ 400000

static const char *TAG = "crowpanel7_touch";

static esp_lcd_touch_handle_t s_touch;

int32_t supren_touch_init(void)
{
    i2c_master_bus_handle_t bus = NULL;
    const i2c_master_bus_config_t bus_cfg = {
        .i2c_port = I2C_NUM_1,
        .sda_io_num = TOUCH_SDA,
        .scl_io_num = TOUCH_SCL,
        .clk_source = I2C_CLK_SRC_DEFAULT,
        .glitch_ignore_cnt = 7,
        .flags.enable_internal_pullup = true,
    };
    ESP_RETURN_ON_ERROR(i2c_new_master_bus(&bus_cfg, &bus), TAG, "I2C bus");

    /* The GT911 latches its address (0x5D or 0x14) from INT during reset.
     * Passing the address as driver_data makes the driver run that
     * selection; fall back to the other address as Elecrow's BSP does. */
    const uint8_t addrs[] = {ESP_LCD_TOUCH_IO_I2C_GT911_ADDRESS, ESP_LCD_TOUCH_IO_I2C_GT911_ADDRESS_BACKUP};
    esp_err_t err = ESP_FAIL;
    for (size_t i = 0; i < sizeof(addrs) && err != ESP_OK; i++) {
        esp_lcd_panel_io_handle_t io = NULL;
        esp_lcd_panel_io_i2c_config_t io_cfg = ESP_LCD_TOUCH_IO_I2C_GT911_CONFIG();
        io_cfg.dev_addr = addrs[i];
        io_cfg.scl_speed_hz = TOUCH_I2C_HZ;
        ESP_RETURN_ON_ERROR(esp_lcd_new_panel_io_i2c(bus, &io_cfg, &io), TAG, "touch IO");

        esp_lcd_touch_io_gt911_config_t gt911_cfg = {.dev_addr = addrs[i]};
        const esp_lcd_touch_config_t cfg = {
            .x_max = 1024,
            .y_max = 600,
            .rst_gpio_num = TOUCH_RST,
            .int_gpio_num = TOUCH_INT,
            .levels = {.reset = 0, .interrupt = 0},
            .driver_data = &gt911_cfg,
        };
        err = esp_lcd_touch_new_i2c_gt911(io, &cfg, &s_touch);
        if (err != ESP_OK) {
            ESP_LOGW(TAG, "GT911 not at 0x%02x", addrs[i]);
            esp_lcd_panel_io_del(io);
        }
    }
    ESP_RETURN_ON_ERROR(err, TAG, "GT911");
    ESP_LOGI(TAG, "GT911 ready");
    return ESP_OK;
}

int32_t supren_touch_read(supren_touch_point_t *points, uint32_t max)
{
    if (!s_touch) {
        return -ESP_ERR_INVALID_STATE;
    }
    esp_err_t err = esp_lcd_touch_read_data(s_touch);
    if (err != ESP_OK) {
        return -err;
    }
    esp_lcd_touch_point_data_t data[SUPREN_TOUCH_MAX_POINTS];
    uint8_t count = 0;
    uint8_t cap = max < SUPREN_TOUCH_MAX_POINTS ? (uint8_t)max : SUPREN_TOUCH_MAX_POINTS;
    err = esp_lcd_touch_get_data(s_touch, data, &count, cap);
    if (err != ESP_OK) {
        return -err;
    }
    for (uint8_t i = 0; i < count; i++) {
        points[i].x = data[i].x;
        points[i].y = data[i].y;
        points[i].strength = data[i].strength;
        points[i].id = data[i].track_id;
    }
    return count;
}
