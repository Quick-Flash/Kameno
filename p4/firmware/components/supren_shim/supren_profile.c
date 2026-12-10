/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Development PC sampler: a timer interrupt on each core records the
// interrupted program counter (mepc) in a per-core ring. Rust drains the
// rings and builds the histogram (supren-p4 feature `pc-profile`).

#include <stdint.h>
#include "driver/gptimer.h"
#include "esp_attr.h"
#include "esp_cpu.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"

#define RING 2048

// PSRAM: internal RAM is short, and this costs nothing unless sampling.
EXT_RAM_BSS_ATTR static uint32_t s_samples[2][RING];
static volatile uint32_t s_head[2];
static uint32_t s_hz;
static uint32_t s_enabled;

static bool IRAM_ATTR on_alarm(gptimer_handle_t timer, const gptimer_alarm_event_data_t *event, void *arg)
{
    if (__atomic_load_n(&s_enabled, __ATOMIC_RELAXED) == 0) {
        return false;
    }
    uint32_t core = esp_cpu_get_core_id();
    uint32_t pc;
    __asm__ volatile("csrr %0, mepc" : "=r"(pc));
    s_samples[core][s_head[core] & (RING - 1)] = pc;
    s_head[core] = s_head[core] + 1;
    return false;
}

// The interrupt is allocated on the core that enables the timer.
static void start_on_core(void *arg)
{
    gptimer_handle_t timer;
    gptimer_config_t config = {
        .clk_src = GPTIMER_CLK_SRC_DEFAULT,
        .direction = GPTIMER_COUNT_UP,
        .resolution_hz = 1000000,
    };
    gptimer_alarm_config_t alarm = {
        .alarm_count = 1000000 / s_hz,
        .reload_count = 0,
        .flags.auto_reload_on_alarm = true,
    };
    gptimer_event_callbacks_t callbacks = {.on_alarm = on_alarm};
    if (gptimer_new_timer(&config, &timer) == ESP_OK) {
        gptimer_set_alarm_action(timer, &alarm);
        gptimer_register_event_callbacks(timer, &callbacks, NULL);
        gptimer_enable(timer);
        gptimer_start(timer);
    }
    vTaskDelete(NULL);
}

void supren_profile_start(uint32_t hz)
{
    __atomic_store_n(&s_enabled, 0, __ATOMIC_RELAXED);
    s_hz = hz;
    xTaskCreatePinnedToCore(start_on_core, "prof0", 3072, NULL, 5, NULL, 0);
    xTaskCreatePinnedToCore(start_on_core, "prof1", 3072, NULL, 5, NULL, 1);
}

void supren_profile_set_enabled(uint32_t enabled)
{
    __atomic_store_n(&s_enabled, enabled != 0 ? 1u : 0u, __ATOMIC_RELAXED);
}

// Copy samples recorded since `*seen` into `out`; returns how many.
uint32_t supren_profile_drain(uint32_t core, uint32_t *seen, uint32_t *out, uint32_t max)
{
    uint32_t head = s_head[core & 1];
    uint32_t start = head - *seen > RING ? head - RING : *seen;
    uint32_t n = 0;
    for (uint32_t i = start; i != head && n < max; i++) {
        out[n++] = s_samples[core & 1][i & (RING - 1)];
    }
    *seen = start + n;
    return n;
}
