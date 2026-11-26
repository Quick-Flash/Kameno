/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* CrowPanel Advanced 7" display: EK79007 1024x600 over 2-lane MIPI-DSI.
 * Panel parameters and power rails follow Elecrow's ESP-IDF example
 * (example/V1.2/idf-code/Lesson07-Turn_on_the_screen). */

#include "driver/ledc.h"
#include "esp_attr.h"
#include "esp_check.h"
#include "esp_err.h"
#include "esp_lcd_ek79007.h"
#include "esp_lcd_mipi_dsi.h"
#include "esp_lcd_panel_io.h"
#include "esp_lcd_panel_ops.h"
#include "esp_ldo_regulator.h"
#include "esp_log.h"
#include "sdkconfig.h"
#include "supren_board.h"

#define H_RES 1024
#define V_RES 600
#define NUM_FBS 3

/* LDO3 2.5 V feeds the MIPI D-PHY; LDO4 3.3 V the panel IO domain. */
#define LDO_DPHY_CHAN 3
#define LDO_DPHY_MV 2500
#define LDO_IO_CHAN 4
#define LDO_IO_MV 3300

#define BACKLIGHT_GPIO 31
#define BACKLIGHT_HZ 30000

static const char *TAG = "crowpanel7";

static esp_lcd_panel_handle_t s_panel;
static uint16_t *s_fbs[NUM_FBS];

static bool IRAM_ATTR on_vsync(esp_lcd_panel_handle_t panel, esp_lcd_dpi_panel_event_data_t *edata,
                               void *ctx)
{
    (void)panel;
    (void)edata;
    (void)ctx;
    supren_display_vsync();
    return false;
}

static esp_err_t backlight_init(void)
{
    const ledc_timer_config_t timer = {
        .speed_mode = LEDC_LOW_SPEED_MODE,
        .duty_resolution = LEDC_TIMER_11_BIT,
        .timer_num = LEDC_TIMER_0,
        .freq_hz = BACKLIGHT_HZ,
        .clk_cfg = LEDC_AUTO_CLK,
    };
    ESP_RETURN_ON_ERROR(ledc_timer_config(&timer), TAG, "backlight timer");
    const ledc_channel_config_t channel = {
        .gpio_num = BACKLIGHT_GPIO,
        .speed_mode = LEDC_LOW_SPEED_MODE,
        .channel = LEDC_CHANNEL_0,
        .timer_sel = LEDC_TIMER_0,
        .duty = 0,
        .hpoint = 0,
    };
    return ledc_channel_config(&channel);
}

int32_t supren_display_backlight(uint32_t percent)
{
    if (percent > 100) {
        percent = 100;
    }
    /* Elecrow's curve: a floor so low settings stay visibly lit. */
    uint32_t duty = percent == 0 ? 0 : percent * 18 + 200;
    esp_err_t err = ledc_set_duty(LEDC_LOW_SPEED_MODE, LEDC_CHANNEL_0, duty);
    if (err == ESP_OK) {
        err = ledc_update_duty(LEDC_LOW_SPEED_MODE, LEDC_CHANNEL_0);
    }
    return err;
}

int32_t supren_display_init(supren_display_info_t *info)
{
    esp_ldo_channel_handle_t ldo_dphy = NULL;
    esp_ldo_channel_handle_t ldo_io = NULL;
    const esp_ldo_channel_config_t dphy_cfg = {.chan_id = LDO_DPHY_CHAN, .voltage_mv = LDO_DPHY_MV};
    const esp_ldo_channel_config_t io_cfg = {.chan_id = LDO_IO_CHAN, .voltage_mv = LDO_IO_MV};
    ESP_RETURN_ON_ERROR(esp_ldo_acquire_channel(&dphy_cfg, &ldo_dphy), TAG, "LDO3");
    ESP_RETURN_ON_ERROR(esp_ldo_acquire_channel(&io_cfg, &ldo_io), TAG, "LDO4");

    ESP_RETURN_ON_ERROR(backlight_init(), TAG, "backlight");

    esp_lcd_dsi_bus_handle_t bus = NULL;
    const esp_lcd_dsi_bus_config_t bus_cfg = {
        .bus_id = 0,
        .num_data_lanes = 2,
#if CONFIG_ESP32P4_SELECTS_REV_LESS_V3
        /* Pre-v3 silicon needs the legacy PLL_F20M reference. */
        .phy_clk_src = MIPI_DSI_PHY_PLLREF_CLK_SRC_DEFAULT_LEGACY,
#else
        .phy_clk_src = MIPI_DSI_PHY_PLLREF_CLK_SRC_DEFAULT,
#endif
        .lane_bit_rate_mbps = 900,
    };
    ESP_RETURN_ON_ERROR(esp_lcd_new_dsi_bus(&bus_cfg, &bus), TAG, "DSI bus");

    esp_lcd_panel_io_handle_t io = NULL;
    const esp_lcd_dbi_io_config_t dbi_cfg = {
        .virtual_channel = 0,
        .lcd_cmd_bits = 8,
        .lcd_param_bits = 8,
    };
    ESP_RETURN_ON_ERROR(esp_lcd_new_panel_io_dbi(bus, &dbi_cfg, &io), TAG, "DBI IO");

    /* 60.0 Hz, for 60 fps games (Game Boy 59.7, NES 60.1): PLL_F160M / 3 =
     * 53.33 MHz over 1378 x 645 total pixels. Sync pulses and vertical
     * porches are Elecrow's (V1.2 example): with the much shorter pulses of
     * Espressif's EK79007 driver (hsync 10, vsync 1) the panel kept a fading
     * ghost of a picture shown for minutes. The horizontal porches are 142
     * instead of Elecrow's 160 to reach 60 Hz (Elecrow's 51 MHz request only
     * comes out of the default PLL_F240M as 48 MHz). Each lane carries
     * ~640 Mb/s of RGB888, under the 900 Mb/s lane rate. */
    const esp_lcd_dpi_panel_config_t dpi_cfg = {
        .virtual_channel = 0,
#ifdef SUPREN_P4_PANEL_70HZ
        /* Same timing at 60 MHz gives about 67.5 Hz. */
        .dpi_clk_src = MIPI_DSI_DPI_CLK_SRC_PLL_F240M,
        .dpi_clock_freq_mhz = 60.0f,
#else
        .dpi_clk_src = MIPI_DSI_DPI_CLK_SRC_PLL_F160M,
        .dpi_clock_freq_mhz = 53.33f,
#endif
        .in_color_format = LCD_COLOR_FMT_RGB565,
        .num_fbs = NUM_FBS,
        .video_timing = {
            .h_size = H_RES,
            .v_size = V_RES,
            .hsync_pulse_width = 70,
            .hsync_back_porch = 142,
            .hsync_front_porch = 142,
            .vsync_pulse_width = 10,
            .vsync_back_porch = 23,
            .vsync_front_porch = 12,
        },
    };
    const ek79007_vendor_config_t vendor = {
        .mipi_config = {
            .dsi_bus = bus,
            .dpi_config = &dpi_cfg,
            .lane_num = 2,
        },
    };
    const esp_lcd_panel_dev_config_t panel_cfg = {
        .reset_gpio_num = -1,
        .rgb_ele_order = LCD_RGB_ELEMENT_ORDER_RGB,
        .bits_per_pixel = 16,
        .vendor_config = (void *)&vendor,
    };
    ESP_RETURN_ON_ERROR(esp_lcd_new_panel_ek79007(io, &panel_cfg, &s_panel), TAG, "EK79007");
    ESP_RETURN_ON_ERROR(esp_lcd_panel_reset(s_panel), TAG, "panel reset");
    ESP_RETURN_ON_ERROR(esp_lcd_panel_init(s_panel), TAG, "panel init");

    void *fb0 = NULL;
    void *fb1 = NULL;
    void *fb2 = NULL;
    ESP_RETURN_ON_ERROR(esp_lcd_dpi_panel_get_frame_buffer(s_panel, NUM_FBS, &fb0, &fb1, &fb2), TAG,
                        "frame buffers");
    s_fbs[0] = fb0;
    s_fbs[1] = fb1;
    s_fbs[2] = fb2;

    const esp_lcd_dpi_panel_event_callbacks_t cbs = {.on_vsync = on_vsync};
    ESP_RETURN_ON_ERROR(esp_lcd_dpi_panel_register_event_callbacks(s_panel, &cbs, NULL), TAG,
                        "callbacks");

    info->width = H_RES;
    info->height = V_RES;
    info->stride_bytes = H_RES * 2;
    info->num_fbs = NUM_FBS;
    for (int i = 0; i < NUM_FBS; i++) {
        info->fbs[i] = s_fbs[i];
    }
    ESP_LOGI(TAG, "display up: %dx%d, %d frame buffers", H_RES, V_RES, NUM_FBS);
    return ESP_OK;
}

int32_t supren_display_present(uint32_t index)
{
    if (index >= NUM_FBS || !s_panel) {
        return ESP_ERR_INVALID_ARG;
    }
    /* Passing one of the driver's own frame buffers switches scanout to it
     * (after a cache write-back) instead of copying. */
    return esp_lcd_panel_draw_bitmap(s_panel, 0, 0, H_RES, V_RES, s_fbs[index]);
}
