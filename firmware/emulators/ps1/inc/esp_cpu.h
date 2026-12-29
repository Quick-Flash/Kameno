/* SPDX-License-Identifier: GPL-3.0-or-later */
/* Stands in for the ESP-IDF header of this name, for `unai/`. */
#include <stdint.h>
static inline uint32_t esp_cpu_get_cycle_count(void)
{
	uint32_t n;

	__asm__ volatile("csrr %0, mcycle" : "=r"(n));
	return n;
}
