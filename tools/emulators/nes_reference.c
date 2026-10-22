/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */
#include "nes.h"
#include <stdlib.h>

static unsigned frames, limit;
static uint64_t pcm_hash = UINT64_C(14695981039346656037);
int nes_initex(nes_t *nes) { (void)nes; return 0; }
int nes_deinitex(nes_t *nes) { (void)nes; return 0; }
int nes_draw(int x1, int y1, int x2, int y2, nes_color_t *data) {
    (void)x1; (void)y1; (void)x2; (void)y2; (void)data; return 0;
}
int nes_sound_output(uint8_t *data, size_t len) {
    for (size_t i = 0; i < len; ++i) pcm_hash = (pcm_hash ^ data[i]) * UINT64_C(1099511628211);
    return 0;
}
void nes_frame(nes_t *nes) {
    uint64_t hash = UINT64_C(14695981039346656037);
    for (unsigned i = 0; i < NES_DRAW_SIZE; ++i) {
        uint32_t p = nes->nes_draw_data[i];
        for (unsigned shift = 0; shift < 32; shift += 8)
            hash = (hash ^ ((p >> shift) & 255)) * UINT64_C(1099511628211);
    }
    uint64_t memory = UINT64_C(14695981039346656037);
    for (unsigned i = 0; i < sizeof nes->nes_cpu.cpu_ram; ++i)
        memory = (memory ^ nes->nes_cpu.cpu_ram[i]) * UINT64_C(1099511628211);
    if (nes->nes_rom.sram) for (unsigned i = 0; i < 8192; ++i)
        memory = (memory ^ nes->nes_rom.sram[i]) * UINT64_C(1099511628211);
    printf("%u %04x %02x %02x %02x %02x %02x %u %016llx %016llx %016llx", ++frames,
           nes->nes_cpu.PC, nes->nes_cpu.A, nes->nes_cpu.X, nes->nes_cpu.Y,
           nes->nes_cpu.P, nes->nes_cpu.SP, nes->nes_cpu.cycles,
           (unsigned long long)memory, (unsigned long long)hash, (unsigned long long)pcm_hash);
    if (nes->nes_rom.sram) {
        printf(" %02x%02x%02x%02x", nes->nes_rom.sram[0], nes->nes_rom.sram[1],
               nes->nes_rom.sram[2], nes->nes_rom.sram[3]);
        if (nes->nes_rom.sram[1] == 0xde && nes->nes_rom.sram[2] == 0xb0 && nes->nes_rom.sram[3] == 0x61) {
            fprintf(stderr, "status=%u ", nes->nes_rom.sram[0]);
            for (unsigned i = 4; i < 8192 && nes->nes_rom.sram[i]; ++i) fputc(nes->nes_rom.sram[i], stderr);
            fputc('\n', stderr);
        }
    }
    putchar('\n');
    if (frames >= limit) nes->nes_quit = 1;
}
int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "--sizes") == 0) {
        printf("nes_t=%zu framebuffer=%zu\n", sizeof(nes_t), sizeof(((nes_t *)0)->nes_draw_data));
        return 0;
    }
    if (argc != 3) return 2;
    FILE *file = fopen(argv[1], "rb");
    if (!file || fseek(file, 0, SEEK_END)) return 2;
    long size = ftell(file);
    if (size < 16 || fseek(file, 0, SEEK_SET)) return 2;
    uint8_t *rom = malloc((size_t)size);
    if (!rom || fread(rom, 1, (size_t)size, file) != (size_t)size) return 2;
    fclose(file);
    /* Fixture hashes and iNES lengths are verified by host harness before entry. */
    limit = (unsigned)strtoul(argv[2], NULL, 10);
    nes_t *nes = nes_init();
    if (!nes || nes_load_rom(nes, rom) != NES_OK) return 2;
    nes_run(nes);
    nes_unload_rom(nes); nes_deinit(nes); free(rom);
    return 0;
}
