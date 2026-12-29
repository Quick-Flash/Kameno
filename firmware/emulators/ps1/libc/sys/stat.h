/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Declarations only: what the PS1 core needs of a C library on the frame. */
#pragma once
#include <sys/types.h>
struct stat{mode_t st_mode; long st_size; time_t st_mtime;};
int stat(const char*,struct stat*),fstat(int,struct stat*),mkdir(const char*,mode_t);
#define S_ISDIR(m) (((m)&0170000)==0040000)
#define S_ISREG(m) (((m)&0170000)==0100000)
