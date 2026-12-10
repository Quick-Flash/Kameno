/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Supren platform shim: the small amount of ESP-IDF glue the Rust platform
 * layer (p4/rust/platform-idf) needs. Each function is a thin wrapper; the
 * design notes are in docs/esp32p4-port-plan.md. */

#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>

#include "esp_attr.h"
#include "esp_cpu.h"
#include "esp_heap_caps.h"
#include "esp_log.h"
#include "esp_timer.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "supren_shim.h"

#define SUPREN_CORES 2
/* Worker stack: task futures are static; this only holds the poll stack. */
#define SUPREN_WORKER_STACK (32 * 1024)
/* Above IDF's main task (1) and below driver service tasks (esp_timer 22,
 * Wi-Fi ~23, lwIP 18), so drivers preempt a busy worker. */
#define SUPREN_WORKER_PRIORITY 5

static const char *TAG = "supren";

/* ---- Critical section ------------------------------------------------- */

static portMUX_TYPE s_lock = portMUX_INITIALIZER_UNLOCKED;
/* Nesting depth and deferred-yield flag per core; only touched with this
 * core's interrupts masked, so no further synchronisation is needed. */
static uint32_t s_depth[SUPREN_CORES];
static bool s_yield_pending[SUPREN_CORES];

void IRAM_ATTR supren_cs_enter(void)
{
    portENTER_CRITICAL_SAFE(&s_lock);
    s_depth[esp_cpu_get_core_id()]++;
}

void IRAM_ATTR supren_cs_exit(void)
{
    uint32_t core = esp_cpu_get_core_id();
    bool yield = false;
    if (--s_depth[core] == 0 && s_yield_pending[core]) {
        s_yield_pending[core] = false;
        yield = true;
    }
    portEXIT_CRITICAL_SAFE(&s_lock);
    if (yield && !xPortInIsrContext()) {
        portYIELD();
    }
}

/* ---- Executor workers ------------------------------------------------- */

static TaskHandle_t s_workers[SUPREN_CORES];

void supren_exec_register_current(uint32_t core)
{
    if (core < SUPREN_CORES) {
        __atomic_store_n(&s_workers[core], xTaskGetCurrentTaskHandle(), __ATOMIC_RELEASE);
    }
}

void IRAM_ATTR supren_exec_wait(void)
{
    (void)ulTaskNotifyTake(pdTRUE, portMAX_DELAY);
}

/* Wake one worker. Embassy calls the pender from tasks, from ISRs and while
 * holding the critical section above (where FreeRTOS must not yield), so
 * the ISR-safe notify is always used and a yield it requests is either done
 * now or replayed at the outermost supren_cs_exit. A worker that is not
 * registered yet needs no wake: it polls before its first sleep. */
void IRAM_ATTR supren_exec_notify(uint32_t target)
{
    if (target >= SUPREN_CORES) {
        return;
    }
    TaskHandle_t t = __atomic_load_n(&s_workers[target], __ATOMIC_ACQUIRE);
    if (!t) {
        return;
    }
    BaseType_t woken = pdFALSE;
    if (xPortInIsrContext()) {
        vTaskNotifyGiveFromISR(t, &woken);
        if (woken) {
            portYIELD_FROM_ISR();
        }
        return;
    }

    /* Mask interrupts so the core ID and depth stay consistent. */
    portENTER_CRITICAL(&s_lock);
    uint32_t core = esp_cpu_get_core_id();
    vTaskNotifyGiveFromISR(t, &woken);
    bool yield_now = false;
    if (woken) {
        /* Depth counts supren_cs_enter only, not the lock taken above. */
        if (s_depth[core] == 0) {
            yield_now = true;
        } else {
            s_yield_pending[core] = true;
        }
    }
    portEXIT_CRITICAL(&s_lock);
    if (yield_now) {
        portYIELD();
    }
}

static void supren_worker_task(void *arg)
{
    supren_core_entry((uint32_t)(uintptr_t)arg);
}

/* ---- Time ------------------------------------------------------------- */

static esp_timer_handle_t s_alarm;

uint64_t IRAM_ATTR supren_time_now_us(void)
{
    return (uint64_t)esp_timer_get_time();
}

static void supren_alarm_cb(void *arg)
{
    (void)arg;
    supren_alarm_fired();
}

void IRAM_ATTR supren_alarm_set(uint64_t at_us)
{
    (void)esp_timer_stop(s_alarm);
    if (at_us == UINT64_MAX) {
        return;
    }
    int64_t now = esp_timer_get_time();
    uint64_t delta = at_us > (uint64_t)now ? at_us - (uint64_t)now : 1;
    (void)esp_timer_start_once(s_alarm, delta);
}

/* ---- CPU / console ---------------------------------------------------- */

uint32_t IRAM_ATTR supren_cpu_core_id(void)
{
    return (uint32_t)esp_cpu_get_core_id();
}

uint32_t IRAM_ATTR supren_cpu_cycles(void)
{
    return (uint32_t)esp_cpu_get_cycle_count();
}

void supren_log_write(uint32_t level, const uint8_t *ptr, size_t len)
{
    static const char LETTERS[] = "?EWIDV";
    char letter = level < sizeof(LETTERS) - 1 ? LETTERS[level] : '?';
    printf("%c (%lu) %.*s\n", letter, (unsigned long)esp_log_timestamp(), (int)len,
           (const char *)ptr);
}

void supren_abort(const uint8_t *ptr, size_t len)
{
    printf("\nRust panic: %.*s\n", (int)len, (const char *)ptr);
    abort();
}

/* ---- Memory ----------------------------------------------------------- */

void supren_heap_stats(supren_heap_stats_t *out)
{
    out->internal_free = heap_caps_get_free_size(MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT);
    out->internal_min_free = heap_caps_get_minimum_free_size(MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT);
    out->internal_largest = heap_caps_get_largest_free_block(MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT);
    out->internal_total = heap_caps_get_total_size(MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT);
    out->psram_free = heap_caps_get_free_size(MALLOC_CAP_SPIRAM);
    out->psram_min_free = heap_caps_get_minimum_free_size(MALLOC_CAP_SPIRAM);
    out->psram_largest = heap_caps_get_largest_free_block(MALLOC_CAP_SPIRAM);
    out->psram_total = heap_caps_get_total_size(MALLOC_CAP_SPIRAM);
}

/* ---- Boot ------------------------------------------------------------- */

void supren_start(void)
{
    const esp_timer_create_args_t alarm_args = {
        .callback = supren_alarm_cb,
        /* The Rust alarm queue and its wake callbacks use flash code.
         * Task dispatch defers them while a settings write suspends the cache. */
        .dispatch_method = ESP_TIMER_TASK,
        .name = "supren_alarm",
        .skip_unhandled_events = false,
    };
    ESP_ERROR_CHECK(esp_timer_create(&alarm_args, &s_alarm));

    /* Start the idle secondary worker before core 0 initializes drivers
     * and consumes internal heap needed for the second worker's stack. */
    for (uint32_t next = SUPREN_CORES; next > 0; next--) {
        const uint32_t core = next - 1;
        char name[] = "supren0";
        name[6] = (char)('0' + core);
        BaseType_t ok = xTaskCreatePinnedToCore(supren_worker_task, name, SUPREN_WORKER_STACK,
                                                (void *)(uintptr_t)core, SUPREN_WORKER_PRIORITY,
                                                NULL, (BaseType_t)core);
        if (ok != pdPASS) {
            ESP_LOGE(TAG, "failed to start worker %lu, largest internal block %u",
                     (unsigned long)core,
                     (unsigned)heap_caps_get_largest_free_block(MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT));
            abort();
        }
    }
    ESP_LOGI(TAG, "executor workers started on %d cores", SUPREN_CORES);
}
