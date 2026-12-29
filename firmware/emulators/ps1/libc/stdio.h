/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* Declarations only: what the PS1 core needs of a C library on the frame. */
#pragma once
#include <stddef.h>
#include <stdarg.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct FILE FILE; extern FILE *stdin,*stdout,*stderr;
#define EOF (-1)
#define SEEK_SET 0
#define SEEK_CUR 1
#define SEEK_END 2
FILE *fopen(const char*,const char*),*fdopen(int,const char*); int fclose(FILE*),fflush(FILE*),fseek(FILE*,long,int),feof(FILE*),ferror(FILE*),fileno(FILE*),fgetc(FILE*),fputc(int,FILE*),fputs(const char*,FILE*),getchar(void),puts(const char*),putchar(int),remove(const char*),setvbuf(FILE*,char*,int,size_t);
typedef long off_t; int fseeko(FILE*,off_t,int); off_t ftello(FILE*); long ftell(FILE*); char *fgets(char*,int,FILE*);
size_t fread(void*,size_t,size_t,FILE*),fwrite(const void*,size_t,size_t,FILE*);
int printf(const char*,...),fprintf(FILE*,const char*,...),sprintf(char*,const char*,...),snprintf(char*,size_t,const char*,...),vsnprintf(char*,size_t,const char*,va_list),vsprintf(char*,const char*,va_list),vprintf(const char*,va_list),vfprintf(FILE*,const char*,va_list),sscanf(const char*,const char*,...);
#define _IONBF 2
#ifdef __cplusplus
}
#endif
