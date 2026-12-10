/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#include <errno.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "libretro.h"

enum { SUITE_COUNT = 14, DEFAULT_MAX_FRAMES = 36000 };

enum input_stage {
    INPUT_BOOT,
    INPUT_WAIT_RESULT,
    INPUT_EXIT_SUITE,
    INPUT_RELEASE_EXIT,
    INPUT_NEXT_SUITE,
    INPUT_RELEASE_NEXT,
    INPUT_ENTER_NEXT,
    INPUT_DONE,
};

static FILE *log_file;
static enum retro_pixel_format pixel_format;
static enum input_stage stage = INPUT_BOOT;
static unsigned long frame_number;
static unsigned long event_frame;
static unsigned long max_frames = DEFAULT_MAX_FRAMES;
static unsigned suite_results;
static unsigned suite_begins;
static unsigned failures;
static unsigned frame_button;

static void write_log(enum retro_log_level level, const char *format, ...);

static bool environment(unsigned command, void *data) {
    if (command == RETRO_ENVIRONMENT_SET_PIXEL_FORMAT) {
        pixel_format = *(enum retro_pixel_format *)data;
        return pixel_format == RETRO_PIXEL_FORMAT_RGB565;
    }
    if (command == RETRO_ENVIRONMENT_GET_LOG_INTERFACE) {
        struct retro_log_callback *callback = data;
        callback->log = write_log;
        return true;
    }
    if (command == RETRO_ENVIRONMENT_GET_VARIABLE) {
        struct retro_variable *variable = data;
        if (strcmp(variable->key, "mgba_skip_bios") == 0) {
            variable->value = "ON";
            return true;
        }
        if (strcmp(variable->key, "mgba_use_bios") == 0) {
            variable->value = "OFF";
            return true;
        }
    }
    return false;
}

static void write_log(enum retro_log_level level, const char *format, ...) {
    (void)level;
    char line[1024];
    va_list args;
    va_start(args, format);
    vsnprintf(line, sizeof(line), format, args);
    va_end(args);
    if (log_file != NULL) {
        fputs(line, log_file);
        fflush(log_file);
    }
    if (strstr(line, "BEGIN:") != NULL) {
        ++suite_begins;
    }
    if (strstr(line, "FAIL:") != NULL) {
        ++failures;
    }
    const char *end = strstr(line, "END:");
    if (end != NULL) {
        unsigned passed = 0;
        unsigned total = 0;
        if (sscanf(end, "END: %u/%u", &passed, &total) == 2) {
            ++suite_results;
            fprintf(stderr, "suite %u/%u: %u/%u\n", suite_results,
                    SUITE_COUNT, passed, total);
            if (suite_results == SUITE_COUNT) {
                stage = INPUT_EXIT_SUITE;
                event_frame = frame_number;
            } else {
                stage = INPUT_EXIT_SUITE;
                event_frame = frame_number;
            }
        }
    }
}

static void video(const void *data, unsigned width, unsigned height, size_t pitch) {
    (void)data;
    (void)width;
    (void)height;
    (void)pitch;
}

static size_t audio_batch(const int16_t *data, size_t frames) {
    (void)data;
    return frames;
}

static void audio_sample(int16_t left, int16_t right) {
    (void)left;
    (void)right;
}

static void input_poll(void) {}

static unsigned button_for_frame(void) {
    switch (stage) {
    case INPUT_BOOT:
        return frame_number >= 2 ? 1u << RETRO_DEVICE_ID_JOYPAD_A : 0;
    case INPUT_WAIT_RESULT:
    case INPUT_DONE:
        return 0;
    case INPUT_EXIT_SUITE:
        return frame_number > event_frame ? 1u << RETRO_DEVICE_ID_JOYPAD_B : 0;
    case INPUT_RELEASE_EXIT:
        return 0;
    case INPUT_NEXT_SUITE:
        return 1u << RETRO_DEVICE_ID_JOYPAD_DOWN;
    case INPUT_RELEASE_NEXT:
        return 0;
    case INPUT_ENTER_NEXT:
        return 1u << RETRO_DEVICE_ID_JOYPAD_A;
    }
    return 0;
}

static int16_t input_state(unsigned port, unsigned device, unsigned index,
                           unsigned id) {
    (void)index;
    if (port != 0 || device != RETRO_DEVICE_JOYPAD || id >= 16) {
        return 0;
    }
    return (frame_button & (1u << id)) ? 1 : 0;
}

static void advance_stage(void) {
    switch (stage) {
    case INPUT_BOOT:
        if (frame_button == (1u << RETRO_DEVICE_ID_JOYPAD_A)) {
            stage = INPUT_WAIT_RESULT;
        }
        break;
    case INPUT_WAIT_RESULT:
    case INPUT_DONE:
        break;
    case INPUT_EXIT_SUITE:
        if (frame_button == (1u << RETRO_DEVICE_ID_JOYPAD_B)) {
            stage = suite_results == SUITE_COUNT ? INPUT_DONE : INPUT_RELEASE_EXIT;
        }
        break;
    case INPUT_RELEASE_EXIT:
        stage = INPUT_NEXT_SUITE;
        break;
    case INPUT_NEXT_SUITE:
        stage = INPUT_RELEASE_NEXT;
        break;
    case INPUT_RELEASE_NEXT:
        stage = INPUT_ENTER_NEXT;
        break;
    case INPUT_ENTER_NEXT:
        stage = INPUT_WAIT_RESULT;
        break;
    }
}

int main(int argc, char **argv) {
    if (argc < 2 || argc > 4) {
        fprintf(stderr, "usage: %s ROM [LOG] [MAX_FRAMES]\n", argv[0]);
        return EXIT_FAILURE;
    }
    if (argc >= 3) {
        log_file = fopen(argv[2], "wb");
        if (log_file == NULL) {
            perror(argv[2]);
            return EXIT_FAILURE;
        }
    }
    if (argc == 4) {
        char *end = NULL;
        errno = 0;
        max_frames = strtoul(argv[3], &end, 10);
        if (errno != 0 || end == argv[3] || *end != '\0' || max_frames == 0) {
            fprintf(stderr, "invalid MAX_FRAMES: %s\n", argv[3]);
            return EXIT_FAILURE;
        }
    }

    retro_set_environment(environment);
    retro_set_video_refresh(video);
    retro_set_audio_sample(audio_sample);
    retro_set_audio_sample_batch(audio_batch);
    retro_set_input_poll(input_poll);
    retro_set_input_state(input_state);
    retro_init();
    struct retro_game_info game = {.path = argv[1]};
    if (!retro_load_game(&game)) {
        fprintf(stderr, "mGBA could not load %s\n", argv[1]);
        retro_deinit();
        return EXIT_FAILURE;
    }

    while (frame_number < max_frames && suite_results < SUITE_COUNT) {
        frame_button = button_for_frame();
        retro_run();
        advance_stage();
        ++frame_number;
    }

    retro_unload_game();
    retro_deinit();
    if (log_file != NULL) {
        fclose(log_file);
    }
    fprintf(stderr, "completed %u/%u suites (%u BEGIN records); %u observed FAIL records; %lu frames\n",
            suite_results, SUITE_COUNT, suite_begins, failures, frame_number);
    return suite_results == SUITE_COUNT && suite_begins == SUITE_COUNT &&
                   failures == 0
               ? EXIT_SUCCESS
               : EXIT_FAILURE;
}
