/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Declarations only: what the PS1 core needs of a C library on the frame. */
#pragma once
#include <sys/types.h>
struct tm{int tm_sec,tm_min,tm_hour,tm_mday,tm_mon,tm_year,tm_wday,tm_yday,tm_isdst;};
struct timeval{time_t tv_sec; long tv_usec;}; struct timespec{time_t tv_sec; long tv_nsec;};
time_t time(time_t*); struct tm *localtime(const time_t*),*gmtime(const time_t*);
