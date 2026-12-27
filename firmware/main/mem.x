/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* esp-rom-sys sets these to the ROM's, which are slow byte loops: ours are in
   hardware/esp32p4/src/mem.rs. */
memcpy = kameno_memcpy;
memmove = kameno_memmove;
memset = kameno_memset;
