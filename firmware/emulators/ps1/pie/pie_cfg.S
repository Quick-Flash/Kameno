/* SPDX-License-Identifier: GPL-3.0-or-later */

/* `pie_cfg.h` outside ESP-IDF: the PIE CFG register of this core. */

	.text
	.global pie_cfg_read
pie_cfg_read:
	esp.movx.r.cfg a0
	ret

	.global pie_cfg_write
pie_cfg_write:
	esp.movx.w.cfg a0
	ret
