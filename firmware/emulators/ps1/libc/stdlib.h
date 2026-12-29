/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Declarations only: what the PS1 core needs of a C library on the frame. */
#pragma once
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif
void *malloc(size_t),*calloc(size_t,size_t),*realloc(void*,size_t); void free(void*);
__attribute__((noreturn)) void abort(void); __attribute__((noreturn)) void exit(int);
int abs(int); long labs(long); int atoi(const char*); long strtol(const char*,char**,int); unsigned long strtoul(const char*,char**,int);
char *getenv(const char*); int rand(void); void qsort(void*,size_t,size_t,int(*)(const void*,const void*));
#define RAND_MAX 0x7fffffff
#define EXIT_FAILURE 1
#define EXIT_SUCCESS 0
#ifdef __cplusplus
}
#endif
