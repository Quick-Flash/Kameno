/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* ESP32-P4 2D acceleration (PPA) for Rust drawing code. Chip-level, not
 * board-level: any P4 board's RGB565 frame buffers can use it. */

#include "driver/jpeg_decode.h"
#include "driver/ppa.h"
#include "esp_heap_caps.h"
#include "esp_cache.h"
#include "esp_check.h"
#include "esp_log.h"
#include "esp_timer.h"
#include "supren_gfx.h"

static const char *TAG = "supren_gfx";

/* Microseconds in CPU cache write-back before PPA operations, and in the
 * PPA operations themselves (driver cache maintenance included). */
static volatile uint32_t s_sync_us;
static volatile uint32_t s_ppa_us;

void supren_gfx_take_times(uint32_t *sync_us, uint32_t *ppa_us)
{
    *sync_us = s_sync_us;
    *ppa_us = s_ppa_us;
    s_sync_us = 0;
    s_ppa_us = 0;
}

static ppa_client_handle_t s_fill;
static ppa_client_handle_t s_srm;
static ppa_client_handle_t s_blend;
static jpeg_decoder_handle_t s_jpeg;

static esp_err_t writeback_rows(const uint16_t *buf, uint32_t pic_w, uint32_t y, uint32_t h);

int32_t supren_gfx_init(void)
{
    const ppa_client_config_t cfg = {
        .oper_type = PPA_OPERATION_FILL,
        .max_pending_trans_num = 1,
    };
    ESP_RETURN_ON_ERROR(ppa_register_client(&cfg, &s_fill), TAG, "PPA fill client");
    const ppa_client_config_t srm_cfg = {
        .oper_type = PPA_OPERATION_SRM,
        .max_pending_trans_num = 1,
    };
    ESP_RETURN_ON_ERROR(ppa_register_client(&srm_cfg, &s_srm), TAG, "PPA SRM client");
    const ppa_client_config_t blend_cfg = {
        .oper_type = PPA_OPERATION_BLEND,
        .max_pending_trans_num = 1,
    };
    ESP_RETURN_ON_ERROR(ppa_register_client(&blend_cfg, &s_blend), TAG, "PPA blend client");
    const jpeg_decode_engine_cfg_t jpeg_cfg = {.timeout_ms = 2000};
    ESP_RETURN_ON_ERROR(jpeg_new_decoder_engine(&jpeg_cfg, &s_jpeg), TAG, "JPEG decoder");
    return ESP_OK;
}

/* Write back CPU cache over the rows [y, y + h) of a picture, so a PPA
 * operation's invalidation of those rows cannot discard CPU drawing. */
static esp_err_t writeback_rows(const uint16_t *buf, uint32_t pic_w, uint32_t y, uint32_t h)
{
    int64_t t0 = esp_timer_get_time();
    uintptr_t start = (uintptr_t)(buf + (size_t)y * pic_w);
    uintptr_t end = (uintptr_t)(buf + (size_t)(y + h) * pic_w);
    const uintptr_t line = 128;
    start &= ~(line - 1);
    end = (end + line - 1) & ~(line - 1);
    esp_err_t err = esp_cache_msync((void *)start, end - start,
                                    ESP_CACHE_MSYNC_FLAG_DIR_C2M | ESP_CACHE_MSYNC_FLAG_UNALIGNED);
    s_sync_us += (uint32_t)(esp_timer_get_time() - t0);
    return err;
}

void *supren_psram_alloc(uint32_t size, uint32_t align)
{
    return heap_caps_aligned_alloc(align, size, MALLOC_CAP_SPIRAM | MALLOC_CAP_8BIT);
}

void supren_psram_free(void *ptr)
{
    heap_caps_free(ptr);
}

void *supren_jpeg_alloc(uint32_t size, uint32_t output, uint32_t *allocated)
{
    const jpeg_decode_memory_alloc_cfg_t cfg = {
        .buffer_direction = output ? JPEG_DEC_ALLOC_OUTPUT_BUFFER : JPEG_DEC_ALLOC_INPUT_BUFFER,
    };
    size_t got = 0;
    void *p = jpeg_alloc_decoder_mem(size, &cfg, &got);
    *allocated = (uint32_t)got;
    return p;
}

int32_t supren_jpeg_info(const uint8_t *data, uint32_t len, uint32_t *width, uint32_t *height)
{
    jpeg_decode_picture_info_t info;
    esp_err_t err = jpeg_decoder_get_info(data, len, &info);
    if (err == ESP_OK) {
        *width = info.width;
        *height = info.height;
    }
    return err;
}

int32_t supren_jpeg_decode_rgb565(const uint8_t *data, uint32_t len, uint16_t *out, uint32_t out_bytes,
                                  uint32_t *written)
{
    if (!s_jpeg) {
        return ESP_ERR_INVALID_STATE;
    }
    const jpeg_decode_cfg_t cfg = {
        .output_format = JPEG_DECODE_OUT_FORMAT_RGB565,
        .rgb_order = JPEG_DEC_RGB_ELEMENT_ORDER_BGR,
        .conv_std = JPEG_YUV_RGB_CONV_STD_BT601,
    };
    return jpeg_decoder_process(s_jpeg, &cfg, data, len, (uint8_t *)out, out_bytes, written);
}

int32_t supren_gfx_blit_scaled_rgb565(const supren_blit_t *b)
{
    if (!s_srm) {
        return ESP_ERR_INVALID_STATE;
    }
    /* A quarter turn makes the source's width the output's height. */
    bool sideways = b->turns_ccw % 2 == 1;
    uint32_t out_h = (uint32_t)((float)(sideways ? b->src_w : b->src_h) * b->scale_y + 0.5f);
    esp_err_t err = writeback_rows(b->dst, b->dst_pic_w, b->dst_y,
                                   b->dst_y + out_h > b->dst_pic_h ? b->dst_pic_h - b->dst_y : out_h);
    if (err != ESP_OK) {
        return err;
    }
    const ppa_srm_oper_config_t op = {
        .in = {
            .buffer = b->src,
            .pic_w = b->src_pic_w,
            .pic_h = b->src_pic_h,
            .block_w = b->src_w,
            .block_h = b->src_h,
            .block_offset_x = b->src_x,
            .block_offset_y = b->src_y,
            .srm_cm = PPA_SRM_COLOR_MODE_RGB565,
        },
        .out = {
            .buffer = b->dst,
            .buffer_size = b->dst_bytes,
            .pic_w = b->dst_pic_w,
            .pic_h = b->dst_pic_h,
            .block_offset_x = b->dst_x,
            .block_offset_y = b->dst_y,
            .srm_cm = PPA_SRM_COLOR_MODE_RGB565,
        },
        .rotation_angle = (ppa_srm_rotation_angle_t)(b->turns_ccw % 4),
        .mirror_x = b->mirror_x != 0,
        .scale_x = b->scale_x,
        .scale_y = b->scale_y,
        .mode = PPA_TRANS_MODE_BLOCKING,
    };
    int64_t t0 = esp_timer_get_time();
    err = ppa_do_scale_rotate_mirror(s_srm, &op);
    s_ppa_us += (uint32_t)(esp_timer_get_time() - t0);
    return err;
}

int32_t supren_gfx_blend_half_keyed_rgb565(uint16_t *buf, uint32_t buf_bytes, uint32_t pic_w, uint32_t pic_h,
                                          uint32_t x, uint32_t y, const uint16_t *fg, uint32_t fg_pic_w,
                                          uint32_t fg_x, uint32_t fg_w, uint32_t fg_h)
{
    if (!s_blend) {
        return ESP_ERR_INVALID_STATE;
    }
    if (fg_w == 0 || fg_h == 0) {
        return ESP_OK;
    }
    /* The driver invalidates the output rows; keep CPU drawing there. The
     * foreground was drawn by the CPU too: write it back for the DMA. */
    esp_err_t err = writeback_rows(buf, pic_w, y, fg_h);
    if (err != ESP_OK) {
        return err;
    }
    err = writeback_rows(fg, fg_pic_w, 0, fg_h);
    if (err != ESP_OK) {
        return err;
    }
    /* Hand the driver only the block's rows: it maintains the cache over
     * the whole buffer it is given, which for a full frame buffer costs
     * more than the blend. Rows are 2 KiB apart, so cache-line aligned. */
    (void)buf_bytes;
    (void)pic_h;
    uint16_t *rows = buf + (size_t)y * pic_w;
    const uint32_t rows_bytes = pic_w * fg_h * 2;
    const ppa_blend_oper_config_t op = {
        .in_bg = {
            .buffer = rows, .pic_w = pic_w, .pic_h = fg_h,
            .block_w = fg_w, .block_h = fg_h, .block_offset_x = x, .block_offset_y = 0,
            .blend_cm = PPA_BLEND_COLOR_MODE_RGB565,
        },
        .in_fg = {
            .buffer = fg, .pic_w = fg_pic_w, .pic_h = fg_h,
            .block_w = fg_w, .block_h = fg_h, .block_offset_x = fg_x,
            .blend_cm = PPA_BLEND_COLOR_MODE_RGB565,
        },
        .out = {
            .buffer = rows, .buffer_size = rows_bytes, .pic_w = pic_w, .pic_h = fg_h,
            .block_offset_x = x, .block_offset_y = 0,
            .blend_cm = PPA_BLEND_COLOR_MODE_RGB565,
        },
        /* Foreground at half opacity over an opaque background; black
         * foreground pixels are transparent (color key). */
        .bg_alpha_update_mode = PPA_ALPHA_FIX_VALUE,
        .bg_alpha_fix_val = 255,
        .fg_alpha_update_mode = PPA_ALPHA_FIX_VALUE,
        .fg_alpha_fix_val = 128,
        .fg_ck_en = true,
        .fg_ck_rgb_low_thres = {.r = 0, .g = 0, .b = 0},
        .fg_ck_rgb_high_thres = {.r = 0, .g = 0, .b = 0},
        .mode = PPA_TRANS_MODE_BLOCKING,
    };
    int64_t t0 = esp_timer_get_time();
    err = ppa_do_blend(s_blend, &op);
    s_ppa_us += (uint32_t)(esp_timer_get_time() - t0);
    return err;
}

int32_t supren_gfx_fill_rgb565(uint16_t *buf, uint32_t buf_bytes, uint32_t pic_w, uint32_t pic_h,
                               uint32_t x, uint32_t y, uint32_t w, uint32_t h, uint16_t color)
{
    if (!s_fill) {
        return ESP_ERR_INVALID_STATE;
    }
    if (w == 0 || h == 0) {
        return ESP_OK;
    }
    /* The driver invalidates the cache over every row the block touches;
     * write back CPU drawing in those rows first (see writeback_rows). */
    esp_err_t err = writeback_rows(buf, pic_w, y, h);
    if (err != ESP_OK) {
        return err;
    }

    ppa_fill_oper_config_t op = {
        .out = {
            .buffer = buf,
            .buffer_size = buf_bytes,
            .pic_w = pic_w,
            .pic_h = pic_h,
            .block_offset_x = x,
            .block_offset_y = y,
            .fill_cm = PPA_FILL_COLOR_MODE_RGB565,
        },
        .fill_block_w = w,
        .fill_block_h = h,
        .mode = PPA_TRANS_MODE_BLOCKING,
    };
    /* RGB565 -> RGB888, replicating high bits into the low ones. */
    uint32_t r5 = (color >> 11) & 0x1f, g6 = (color >> 5) & 0x3f, b5 = color & 0x1f;
    op.fill_argb_color.r = (uint8_t)((r5 << 3) | (r5 >> 2));
    op.fill_argb_color.g = (uint8_t)((g6 << 2) | (g6 >> 4));
    op.fill_argb_color.b = (uint8_t)((b5 << 3) | (b5 >> 2));
    op.fill_argb_color.a = 0xff;
    return ppa_do_fill(s_fill, &op);
}
