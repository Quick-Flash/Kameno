/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#include <stdint.h>
#include <stdio.h>
#include "minigb_apu.h"
struct gb_s;
uint8_t audio_read(uint16_t address);
void audio_write(uint16_t address, uint8_t value);
#include "walnut_cgb.h"

static struct minigb_apu_ctx apu;
static uint8_t *rom;
static size_t rom_size;
static uint8_t ram[131072];
static uint16_t video[144][160];
static uint64_t pcm_hash = UINT64_C(14695981039346656037);

static uint64_t hash_byte(uint64_t hash, uint8_t value) {
    return (hash ^ value) * UINT64_C(1099511628211);
}
uint8_t audio_read(uint16_t address) { return minigb_apu_audio_read(&apu, address); }
void audio_write(uint16_t address, uint8_t value) { minigb_apu_audio_write(&apu, address, value); }
static uint8_t read_rom(struct gb_s *gb, uint_fast32_t address) {
    (void)gb;
    if (address >= rom_size) { fprintf(stderr, "ROM address %lu\n", (unsigned long)address); exit(2); }
    return rom[address];
}
static uint16_t read16(struct gb_s *gb, uint_fast32_t address) {
    return read_rom(gb, address) | ((uint16_t)read_rom(gb, address + 1) << 8);
}
static uint32_t read32(struct gb_s *gb, uint_fast32_t address) {
    return read16(gb, address) | ((uint32_t)read16(gb, address + 2) << 16);
}
static uint8_t read_ram(struct gb_s *gb, uint_fast32_t address) {
    (void)gb;
    if (address >= sizeof ram) abort();
    return ram[address];
}
static void write_ram(struct gb_s *gb, uint_fast32_t address, uint8_t value) {
    (void)gb;
    if (address >= sizeof ram) abort();
    ram[address] = value;
}
static void error(struct gb_s *gb, enum gb_error_e kind, uint16_t value) {
    (void)gb; fprintf(stderr, "core error %d %04x\n", kind, value); exit(2);
}
static void serial(struct gb_s *gb, uint8_t value) {
    (void)gb; fprintf(stderr, "%c", value);
}
static void line(struct gb_s *gb, const uint8_t *pixels, uint_fast8_t y) {
    if (y >= 144) abort();
    for (unsigned x = 0; x < 160; ++x) {
        unsigned p = pixels[x];
        /* Capture native CGB palette bits, before Walnut's RGB565 conversion. */
        if (gb->cgb.cgbMode) {
            const uint8_t *palette = p < 32 ? gb->cgb.BGPalette : gb->cgb.OAMPalette;
            unsigned offset = (p & 31) * 2;
            video[y][x] = palette[offset] | ((uint16_t)palette[offset + 1] << 8);
        } else video[y][x] = p & 3;
    }
}
int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "--sizes") == 0) {
        printf("gb_s=%zu apu=%zu framebuffer=%zu cart_ram=%zu uint_fast16_t=%zu uint_fast32_t=%zu\n",
               sizeof(struct gb_s), sizeof apu, sizeof video, sizeof ram,
               sizeof(uint_fast16_t), sizeof(uint_fast32_t));
        return 0;
    }
    if (argc != 3 && argc != 4) return 2;
    FILE *file = fopen(argv[1], "rb");
    if (!file || fseek(file, 0, SEEK_END)) return 2;
    long size = ftell(file);
    if (size < 0x150 || fseek(file, 0, SEEK_SET)) return 2;
    rom_size = (size_t)size;
    rom = malloc(rom_size);
    if (!rom || fread(rom, 1, rom_size, file) != rom_size) return 2;
    fclose(file);
    struct gb_s *gb = calloc(1, sizeof *gb);
    if (!gb) return 2;
    minigb_apu_audio_init(&apu);
    if (gb_init(gb, read_rom, read16, read32, read_ram, write_ram, error, NULL)) return 2;
    gb_init_lcd(gb, line);
    gb_init_serial(gb, serial, NULL);
    unsigned frames = (unsigned)strtoul(argv[2], NULL, 10);
    for (unsigned frame = 1; frame <= frames; ++frame) {
        gb_run_frame(gb);
        audio_sample_t samples[AUDIO_SAMPLES_TOTAL];
        memset(samples, 0, sizeof samples);
        minigb_apu_audio_callback(&apu, samples);
        for (unsigned i = 0; i < AUDIO_SAMPLES_TOTAL; ++i) {
            uint16_t sample = (uint16_t)samples[i];
            pcm_hash = hash_byte(hash_byte(pcm_hash, sample & 255), sample >> 8);
        }
        uint64_t hash = UINT64_C(14695981039346656037);
        for (unsigned y = 0; y < 144; ++y) for (unsigned x = 0; x < 160; ++x) {
            hash = hash_byte(hash_byte(hash, video[y][x] & 255), video[y][x] >> 8);
        }
        uint64_t memory = UINT64_C(14695981039346656037);
        for (unsigned i = 0; i < sizeof gb->wram; ++i) memory = hash_byte(memory, gb->wram[i]);
        for (unsigned i = 0; i < sizeof gb->vram; ++i) memory = hash_byte(memory, gb->vram[i]);
        for (unsigned i = 0; i < sizeof gb->hram_io; ++i) memory = hash_byte(memory, gb->hram_io[i]);
        for (unsigned i = 0; i < sizeof gb->oam; ++i) memory = hash_byte(memory, gb->oam[i]);
        for (unsigned i = 0; i < sizeof ram; ++i) memory = hash_byte(memory, ram[i]);
        printf("%u %04x %02x%02x %04x %04x %04x %04x %u %u %lu %lu %016llx %016llx %016llx\n",
               frame, gb->cpu_reg.pc.reg, gb->cpu_reg.a, gb->cpu_reg.f.reg,
               gb->cpu_reg.bc.reg, gb->cpu_reg.de.reg, gb->cpu_reg.hl.reg, gb->cpu_reg.sp.reg,
               gb->cgb.cgbMode, gb->cgb.doubleSpeed,
               (unsigned long)gb->counter.lcd_count, (unsigned long)gb->counter.div_count,
               (unsigned long long)memory, (unsigned long long)hash, (unsigned long long)pcm_hash);
    }
    if (ram[1] == 0xde && ram[2] == 0xb0 && ram[3] == 0x61) {
        fprintf(stderr, "\nstatus=%u ", ram[0]);
        for (unsigned i = 4; i < sizeof ram && ram[i]; ++i) fputc(ram[i], stderr);
        fputc('\n', stderr);
    }
    if (argc == 4) {
        FILE *output = fopen(argv[3], "wb");
        if (!output) return 2;
        for (unsigned y = 0; y < 144; ++y) for (unsigned x = 0; x < 160; ++x) {
            fputc(video[y][x] & 255, output); fputc(video[y][x] >> 8, output);
        }
        if (fclose(output)) return 2;
    }
    free(gb); free(rom);
    return 0;
}
