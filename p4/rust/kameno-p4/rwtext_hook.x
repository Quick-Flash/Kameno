/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Code that always runs from internal RAM. That of the emulators is in overlay.x. esp-hal includes this
   inside its `.rwtext` output section when ESP_HAL_CONFIG_USE_RWTEXT_LD_HOOK is set (.cargo/config.toml). */
*(.data.ramfunc .data.ramfunc.*)
