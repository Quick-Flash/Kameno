/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* B1a regression (docs/emulators/nes-6502-vectors.md, B1a): reduced AHX/SHA
 * (zp),Y (93), AHX/SHA abs,Y (9F) and TAS abs,Y (9B) cases, the shapes the
 * SingleStepTests nes6502 vectors fail on. nes-corrected.py builds it against
 * the frozen and the corrected PeakRacing tree. Exit 0 only when every case
 * matches the rule A3 uses for SHX/SHY: H = base_hi + 1 from the unindexed
 * base (abs operand or (zp) pointer); value = A & X & H (TAS: S = A & X,
 * value = S & H); on a page cross the written address high byte is replaced
 * by value. */
#include "test.h"

typedef struct {
    const char* name;
    uint8_t opcode;       /* 0x93 AHX (zp),Y, 0x9F AHX abs,Y, 0x9B TAS abs,Y */
    uint16_t base;        /* abs operand, or the (zp) pointer at $0010 */
    uint8_t a, x, y;
    uint16_t expect_addr; /* where hardware writes; 0xFFFF = no RAM write */
    uint8_t expect_byte;
    uint8_t expect_s;     /* TAS only */
    uint16_t cycles;
} ahx_case_t;

#define ZP_POINTER 0x10u

static const ahx_case_t cases[] = {
    /* Base $02FE: Y = 1 stays in page $02, Y = 2 crosses to $0300. */
    { "AHX $02FE,Y no cross",  0x9F, 0x02FE, 0xFF, 0x01, 0x01, 0x02FF, 0x01, 0xFD, 5 },
    { "AHX $02FE,Y cross",     0x9F, 0x02FE, 0xFF, 0x01, 0x02, 0x0100, 0x01, 0xFD, 5 },
    { "AHX ($10),Y no cross",  0x93, 0x02FE, 0xFF, 0x01, 0x01, 0x02FF, 0x01, 0xFD, 6 },
    { "AHX ($10),Y cross",     0x93, 0x02FE, 0xFF, 0x01, 0x02, 0x0100, 0x01, 0xFD, 6 },
    { "TAS $02FE,Y no cross",  0x9B, 0x02FE, 0xFF, 0x01, 0x01, 0x02FF, 0x01, 0x01, 5 },
    { "TAS $02FE,Y cross",     0x9B, 0x02FE, 0xFF, 0x01, 0x02, 0x0100, 0x01, 0x01, 5 },
    /* Base page $FF: H = $00, so value = 0 and the cross wraps to page $00. */
    { "AHX $FFFE,Y wrap",      0x9F, 0xFFFE, 0xFF, 0xFF, 0x02, 0x0000, 0x00, 0xFD, 5 },
};

#define SENTINEL 0xA5u

int main(void) {
    int failures = 0;
    test_platform_install();
    test_rom_spec_t spec;
    memset(&spec, 0, sizeof(spec));
    spec.mapper = 0;
    spec.prg_units = 2;
    spec.chr_units = 1;
    spec.save = 1;
    spec.fill = TEST_ROM_FILL_STUB;
    test_fixture_t f;
    if (!test_fixture_make(&f, &spec) || f.nes == NULL) {
        printf("fixture failed\n");
        return 2;
    }
    nes_t* nes = f.nes;
    static uint8_t before[NES_CPU_RAM_SIZE];
    for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); ++i) {
        const ahx_case_t* c = &cases[i];
        nes_memset(nes->nes_cpu.cpu_ram, SENTINEL, NES_CPU_RAM_SIZE);
        nes_test_cpu_prepare(nes, 0x0700);
        nes->nes_cpu.A = c->a;
        nes->nes_cpu.X = c->x;
        nes->nes_cpu.Y = c->y;
        nes->nes_cpu.cpu_ram[0x0700] = c->opcode;
        if (c->opcode == 0x93) {
            nes->nes_cpu.cpu_ram[0x0701] = ZP_POINTER;
            nes->nes_cpu.cpu_ram[ZP_POINTER] = (uint8_t)c->base;
            nes->nes_cpu.cpu_ram[ZP_POINTER + 1] = (uint8_t)(c->base >> 8);
        } else {
            nes->nes_cpu.cpu_ram[0x0701] = (uint8_t)c->base;
            nes->nes_cpu.cpu_ram[0x0702] = (uint8_t)(c->base >> 8);
        }
        memcpy(before, nes->nes_cpu.cpu_ram, NES_CPU_RAM_SIZE);
        uint16_t cycles = 0;
        nes_test_cpu_step(nes, &cycles);
        /* Every target is in $0000-$06FF; find every byte the step changed. */
        unsigned changed = 0, at = 0xFFFF, val = 0;
        for (unsigned a = 0; a < 0x0700; ++a) {
            if (nes->nes_cpu.cpu_ram[a] != before[a]) { changed++; at = a; val = nes->nes_cpu.cpu_ram[a]; }
        }
        /* An expected byte equal to the old cell would hide the write; none is. */
        int ok = cycles == c->cycles && nes->nes_cpu.SP == c->expect_s && changed == 1
            && at == c->expect_addr && val == c->expect_byte;
        printf("%s %-21s A=%02X X=%02X Y=%02X base=%04X expect [%04X]=%02X S=%02X actual ",
               ok ? "PASS" : "FAIL", c->name, c->a, c->x, c->y, c->base, c->expect_addr,
               c->expect_byte, c->expect_s);
        if (changed == 1) printf("[%04X]=%02X", at, val);
        else if (changed == 0) printf("no write");
        else printf("%u bytes changed, last [%04X]=%02X", changed, at, val);
        printf(" S=%02X cycles=%u\n", nes->nes_cpu.SP, cycles);
        failures += !ok;
    }
    test_fixture_free(&f);
    test_platform_uninstall();
    printf("%d failure(s)\n", failures);
    return failures ? 1 : 0;
}
