/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Declarations only: what the PS1 core needs of a C library on the frame. */
#pragma once
extern int errno;
#define ENOENT 2
#define EIO 5
#define ENOMEM 12
#define EEXIST 17
#define EINVAL 22
