/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "libretro.h"

enum { WIDTH = 240, HEIGHT = 160 };
static uint8_t frame[WIDTH * HEIGHT * 2];
static unsigned captured;
static bool rgb565;

static bool environment(unsigned what, void *data) {
    if (what == RETRO_ENVIRONMENT_SET_PIXEL_FORMAT) {
        rgb565 = *(enum retro_pixel_format *)data == RETRO_PIXEL_FORMAT_RGB565;
        return rgb565;
    }

    if (what == RETRO_ENVIRONMENT_GET_VARIABLE) {
        struct retro_variable *var = data;
        if (strcmp(var->key, "mgba_skip_bios") == 0) {
            var->value = "ON";
            return true;
        }
        if (strcmp(var->key, "mgba_use_bios") == 0) {
            var->value = "OFF";
            return true;
        }
    }
    return false;
}

static void video(const void *pixels, unsigned width, unsigned height, size_t stride) {
    if (!pixels || !rgb565 || width != WIDTH || height != HEIGHT || stride < WIDTH * 2)
        return;
    for (unsigned y = 0; y < height; ++y) {
        const uint8_t *row = (const uint8_t *)pixels + y * stride;
        for (unsigned x = 0; x < width; ++x) {
            uint16_t color;
            memcpy(&color, row + x * 2, sizeof(color));
            uint16_t rgb555 = (color >> 11) | ((color >> 1) & 0x03E0) | ((color & 31) << 10);
            size_t offset = (y * WIDTH + x) * 2;
            frame[offset] = (uint8_t)rgb555;
            frame[offset + 1] = (uint8_t)(rgb555 >> 8);
        }
    }
    ++captured;
}

static size_t audio(const int16_t *samples, size_t count) {
    (void)samples;
    return count;
}

static void poll(void) {}

static int16_t input(unsigned port, unsigned device, unsigned index, unsigned id) {
    (void)port;
    (void)device;
    (void)index;
    (void)id;
    return 0;
}

int main(int argc, char **argv) {
    if (argc != 4) {
        fprintf(stderr, "usage: %s ROM FRAMES RGB555_OUTPUT\n", argv[0]);
        return EXIT_FAILURE;
    }
    char *end;
    unsigned long frames = strtoul(argv[2], &end, 10);
    if (!frames || *end || frames > 1000000)
        return EXIT_FAILURE;

    retro_set_environment(environment);
    retro_set_video_refresh(video);
    retro_set_audio_sample_batch(audio);
    retro_set_input_poll(poll);
    retro_set_input_state(input);
    retro_init();
    struct retro_game_info game = { .path = argv[1] };
    if (!retro_load_game(&game)) {
        fprintf(stderr, "Failed to load %s\n", argv[1]);
        retro_deinit();
        return EXIT_FAILURE;
    }
    clock_t start = clock();
    for (unsigned long i = 0; i < frames; ++i)
        retro_run();
    fprintf(stderr, "%lu frames in %.3f seconds of CPU time\n", frames,
            (double)(clock() - start) / CLOCKS_PER_SEC);
    retro_unload_game();
    retro_deinit();
    if (captured != frames) {
        fprintf(stderr, "Captured %u of %lu frames\n", captured, frames);
        return EXIT_FAILURE;
    }
    FILE *out = fopen(argv[3], "wb");
    if (!out)
        return EXIT_FAILURE;
    size_t written = fwrite(frame, 1, sizeof(frame), out);
    int closed = fclose(out);
    return written == sizeof(frame) && closed == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
}
