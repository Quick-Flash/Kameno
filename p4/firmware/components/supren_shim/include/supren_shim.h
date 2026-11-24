/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* C side of the Supren platform layer. Rust declarations of these live in
 * p4/rust/platform-idf/src/ffi.rs; keep both in sync. */

#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ---- Implemented in C (called from Rust) ---------------------------- */

/* Executor workers: one FreeRTOS task per HP core. */
void supren_exec_register_current(uint32_t core);
void supren_exec_wait(void);
void supren_exec_notify(uint32_t core);

/* Global nestable spinlock critical section, ISR-safe. */
void supren_cs_enter(void);
void supren_cs_exit(void);

/* Time: esp_timer microseconds; one-shot alarm calling supren_alarm_fired. */
uint64_t supren_time_now_us(void);
void supren_alarm_set(uint64_t at_us);

/* CPU. */
uint32_t supren_cpu_core_id(void);
uint32_t supren_cpu_cycles(void);

/* Console. */
void supren_log_write(uint32_t level, const uint8_t *ptr, size_t len);
void supren_abort(const uint8_t *ptr, size_t len) __attribute__((noreturn));

/* Heap usage (bytes). Internal = on-chip SRAM, PSRAM = in-package 32 MB. */
typedef struct {
    uint32_t internal_free, internal_min_free, internal_largest, internal_total;
    uint32_t psram_free, psram_min_free, psram_largest, psram_total;
} supren_heap_stats_t;
void supren_heap_stats(supren_heap_stats_t *out);

/* "storage" partition (settings). Offsets are partition-relative. */
int32_t supren_storage_open(uint32_t *size, uint32_t *erase_size);
int32_t supren_storage_read(uint32_t offset, uint8_t *buf, uint32_t len);
int32_t supren_storage_write(uint32_t offset, const uint8_t *buf, uint32_t len);
int32_t supren_storage_erase(uint32_t offset, uint32_t len);

/* Starts both executor worker tasks. Called once from app_main. */
void supren_start(void);

/* ---- Implemented in Rust (called from C) ---------------------------- */

void supren_core_entry(uint32_t core) __attribute__((noreturn));
void supren_alarm_fired(void);

#ifdef __cplusplus
}
#endif
