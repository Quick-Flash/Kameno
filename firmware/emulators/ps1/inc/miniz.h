/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* The HLE BIOS unpacks its Japanese font with miniz. src/lib.rs answers instead. */
#pragma once
typedef unsigned char Bytef;
typedef unsigned long uLong, uLongf;
typedef unsigned long mz_ulong;
#define Z_OK 0
#ifdef __cplusplus
extern "C" {
#endif
int mz_uncompress(unsigned char *dest, mz_ulong *dest_len, const unsigned char *source, mz_ulong source_len);
#define uncompress mz_uncompress
#ifdef __cplusplus
}
#endif
