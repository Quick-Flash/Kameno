/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* ESP32-P4 PPA helpers. Rust declarations: p4/rust/platform-idf/src/gfx.rs.
 * Buffers must be cache-line aligned (frame buffers from esp_lcd are). The
 * driver invalidates the CPU cache over the written block. */

#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

int32_t supren_gfx_init(void);
/* Blocking hardware fill of a block of an RGB565 picture. */
/* Blend the fg_w x fg_h block at column fg_x of fg (fg_pic_w wide, RGB565,
 * black = transparent) at half opacity over the block at (x, y) of buf, in
 * place. Blocks until done. */
int32_t supren_gfx_blend_half_keyed_rgb565(uint16_t *buf, uint32_t buf_bytes, uint32_t pic_w, uint32_t pic_h,
                                          uint32_t x, uint32_t y, const uint16_t *fg, uint32_t fg_pic_w,
                                          uint32_t fg_x, uint32_t fg_w, uint32_t fg_h);
/* Microseconds spent in cache write-back and in PPA operations since the
 * last call (then reset). */
void supren_gfx_take_times(uint32_t *sync_us, uint32_t *ppa_us);
int32_t supren_gfx_fill_rgb565(uint16_t *buf, uint32_t buf_bytes, uint32_t pic_w, uint32_t pic_h,
                               uint32_t x, uint32_t y, uint32_t w, uint32_t h, uint16_t color);

/* Scaled copy of a block of one RGB565 picture into another (PPA SRM). */
typedef struct {
    const uint16_t *src;
    uint32_t src_pic_w, src_pic_h;
    uint32_t src_x, src_y, src_w, src_h;
    uint16_t *dst;
    uint32_t dst_bytes;
    uint32_t dst_pic_w, dst_pic_h;
    uint32_t dst_x, dst_y;
    float scale_x, scale_y;
    /* Quarter turns counter-clockwise (the PPA's direction), then mirror
     * left-right; both after scaling. */
    uint32_t turns_ccw;
    uint32_t mirror_x;
} supren_blit_t;
int32_t supren_gfx_blit_scaled_rgb565(const supren_blit_t *blit);

/* PSRAM allocation (NULL on failure). */
void *supren_psram_alloc(uint32_t size, uint32_t align);
void supren_psram_free(void *ptr);

/* Hardware JPEG decoding. Buffers come from supren_jpeg_alloc (aligned,
 * DMA-capable); free them with supren_psram_free. Output is RGB565 with
 * width and height rounded up to multiples of 16. */
void *supren_jpeg_alloc(uint32_t size, uint32_t output, uint32_t *allocated);
int32_t supren_jpeg_info(const uint8_t *data, uint32_t len, uint32_t *width, uint32_t *height);
int32_t supren_jpeg_decode_rgb565(const uint8_t *data, uint32_t len, uint16_t *out, uint32_t out_bytes,
                                  uint32_t *written);

#ifdef __cplusplus
}
#endif
