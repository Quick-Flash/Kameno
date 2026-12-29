/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Declarations only: what the PS1 core needs of a C library on the frame. */
#pragma once
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif
void *memcpy(void*,const void*,size_t),*memmove(void*,const void*,size_t),*memset(void*,int,size_t),*memchr(const void*,int,size_t);
int memcmp(const void*,const void*,size_t),strcmp(const char*,const char*),strncmp(const char*,const char*,size_t),strcasecmp(const char*,const char*),strncasecmp(const char*,const char*,size_t);
size_t strlen(const char*);
char *strcpy(char*,const char*),*strncpy(char*,const char*,size_t),*strcat(char*,const char*),*strncat(char*,const char*,size_t),*strchr(const char*,int),*strrchr(const char*,int),*strstr(const char*,const char*),*strdup(const char*),*strtok(char*,const char*),*strerror(int);
#ifdef __cplusplus
}
#endif
