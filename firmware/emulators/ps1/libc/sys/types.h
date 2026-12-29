/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Declarations only: what the PS1 core needs of a C library on the frame. */
#pragma once
#include <stddef.h>
#include <stdint.h>
typedef int ssize_t; typedef long long off64_t; typedef unsigned mode_t; typedef long time_t;
#ifndef _OFF_T
#define _OFF_T
typedef long off_t;
#endif
