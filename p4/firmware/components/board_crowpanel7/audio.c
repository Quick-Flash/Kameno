/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* CrowPanel Advanced 7" speaker output: NS4168 I2S class-D amplifier on
 * I2S1 (LRCLK 21, BCLK 22, DATA 23), amplifier enable IO30 (active low),
 * per Elecrow Lesson12. Writes never block: Rust writes what fits and waits
 * for supren_audio_tx_ready (DMA buffer sent, ISR context). */

#include "driver/gpio.h"
#include "driver/i2s_std.h"
#include "esp_attr.h"
#include "esp_check.h"
#include "esp_log.h"
#include "supren_board.h"

#define AUDIO_LRCLK 21
#define AUDIO_BCLK 22
#define AUDIO_DATA 23
#define AUDIO_AMP_EN 30 /* low = amplifier on */

static const char *TAG = "crowpanel7_audio";

static i2s_chan_handle_t s_tx;

static bool IRAM_ATTR on_sent(i2s_chan_handle_t handle, i2s_event_data_t *event, void *ctx)
{
    (void)handle;
    (void)event;
    (void)ctx;
    supren_audio_tx_ready();
    return false;
}

int32_t supren_audio_init(uint32_t sample_rate)
{
    const gpio_config_t amp = {
        .pin_bit_mask = 1ULL << AUDIO_AMP_EN,
        .mode = GPIO_MODE_OUTPUT,
    };
    ESP_RETURN_ON_ERROR(gpio_config(&amp), TAG, "amp gpio");
    gpio_set_level(AUDIO_AMP_EN, 1);

    i2s_chan_config_t chan_cfg = I2S_CHANNEL_DEFAULT_CONFIG(I2S_NUM_1, I2S_ROLE_MASTER);
    /* 8 x 240 frames: about 58 ms at 32768 Hz. Emulators keep this nearly
     * full (the I2S clock paces them), so it is both the cushion against
     * slow frames and the added audio latency. */
    chan_cfg.dma_desc_num = 8;
    chan_cfg.dma_frame_num = 240;
    chan_cfg.auto_clear_before_cb = true;
    ESP_RETURN_ON_ERROR(i2s_new_channel(&chan_cfg, &s_tx, NULL), TAG, "channel");

    const i2s_std_config_t std_cfg = {
        .clk_cfg = I2S_STD_CLK_DEFAULT_CONFIG(sample_rate),
        .slot_cfg = I2S_STD_PHILIPS_SLOT_DEFAULT_CONFIG(I2S_DATA_BIT_WIDTH_16BIT, I2S_SLOT_MODE_STEREO),
        .gpio_cfg = {
            .mclk = I2S_GPIO_UNUSED,
            .bclk = AUDIO_BCLK,
            .ws = AUDIO_LRCLK,
            .dout = AUDIO_DATA,
            .din = I2S_GPIO_UNUSED,
        },
    };
    ESP_RETURN_ON_ERROR(i2s_channel_init_std_mode(s_tx, &std_cfg), TAG, "std mode");
    const i2s_event_callbacks_t cbs = {.on_sent = on_sent};
    ESP_RETURN_ON_ERROR(i2s_channel_register_event_callback(s_tx, &cbs, NULL), TAG, "callbacks");
    ESP_RETURN_ON_ERROR(i2s_channel_enable(s_tx), TAG, "enable");
    ESP_LOGI(TAG, "I2S up at %lu Hz", (unsigned long)sample_rate);
    return ESP_OK;
}

int32_t supren_audio_amp(uint32_t on)
{
    return gpio_set_level(AUDIO_AMP_EN, on ? 0 : 1);
}

int32_t supren_audio_write(const int16_t *stereo, uint32_t bytes)
{
    if (!s_tx) {
        return -ESP_ERR_INVALID_STATE;
    }
    size_t written = 0;
    esp_err_t err = i2s_channel_write(s_tx, stereo, bytes, &written, 0);
    if (err != ESP_OK && err != ESP_ERR_TIMEOUT) {
        return -err;
    }
    return (int32_t)written;
}

int32_t supren_audio_set_rate(uint32_t sample_rate)
{
    if (!s_tx) {
        return ESP_ERR_INVALID_STATE;
    }
    const i2s_std_clk_config_t clk = I2S_STD_CLK_DEFAULT_CONFIG(sample_rate);
    ESP_RETURN_ON_ERROR(i2s_channel_disable(s_tx), TAG, "disable");
    ESP_RETURN_ON_ERROR(i2s_channel_reconfig_std_clock(s_tx, &clk), TAG, "clock");
    return i2s_channel_enable(s_tx);
}
