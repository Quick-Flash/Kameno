/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* A3 regression (N1, docs/emulators/nes-cpu-diagnosis.md): reduced SHY abs,X /
 * SHX abs,Y cases from instr_test-v5 07-abs_xy. check.py --corrected builds it
 * against the frozen and the corrected PeakRacing tree. Exit 0 only when
 * every case matches the hardware rule: value = reg & (base_hi + 1); on a
 * page cross the written address high byte is replaced by that value. */
#include "test.h"

typedef struct {
    const char* name;
    uint8_t opcode;      /* 0x9C SHY abs,X or 0x9E SHX abs,Y */
    uint16_t base;       /* instruction operand */
    uint8_t x, y;
    uint16_t expect_addr; /* where hardware writes */
    uint8_t expect_byte;
} shx_case_t;

static const shx_case_t cases[] = {
    /* 07-abs_xy failing shapes: operand $02FE, in_x in {1,2}, in_y = in_x ^ 3. */
    { "SHY $02FE,X no cross", 0x9C, 0x02FE, 0x01, 0x02, 0x02FF, 0x02 },
    { "SHY $02FE,X cross",    0x9C, 0x02FE, 0x02, 0x01, 0x0100, 0x01 },
    { "SHX $02FE,Y no cross", 0x9E, 0x02FE, 0x02, 0x01, 0x02FF, 0x02 },
    { "SHX $02FE,Y cross",    0x9E, 0x02FE, 0x01, 0x02, 0x0100, 0x01 },
    /* Value-only discriminator without page cross: H+1 from base vs final is
     * the same here, so this one passes on both trees (control). */
    { "SHY $0400,X control",  0x9C, 0x0400, 0x10, 0xFF, 0x0410, 0x05 },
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
    for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); ++i) {
        const shx_case_t* c = &cases[i];
        nes_memset(nes->nes_cpu.cpu_ram, SENTINEL, NES_CPU_RAM_SIZE);
        nes_test_cpu_prepare(nes, 0x0700);
        nes->nes_cpu.X = c->x;
        nes->nes_cpu.Y = c->y;
        nes->nes_cpu.cpu_ram[0x0700] = c->opcode;
        nes->nes_cpu.cpu_ram[0x0701] = (uint8_t)c->base;
        nes->nes_cpu.cpu_ram[0x0702] = (uint8_t)(c->base >> 8);
        uint16_t cycles = 0;
        nes_test_cpu_step(nes, &cycles);
        /* Find every RAM byte the step changed (all targets are in $0000-$07FF). */
        int ok = cycles == 5;
        unsigned changed = 0, at = 0xFFFF, val = 0;
        for (unsigned a = 0; a < 0x0700; ++a) {
            if (nes->nes_cpu.cpu_ram[a] != SENTINEL) { changed++; at = a; val = nes->nes_cpu.cpu_ram[a]; }
        }
        /* Expected byte may coincidentally equal SENTINEL only if 0xA5; none do. */
        ok = ok && changed == 1 && at == c->expect_addr && val == c->expect_byte;
        printf("%s %-22s X=%02X Y=%02X base=%04X expect [%04X]=%02X actual ",
               ok ? "PASS" : "FAIL", c->name, c->x, c->y, c->base, c->expect_addr, c->expect_byte);
        if (changed == 1) printf("[%04X]=%02X", at, val);
        else if (changed == 0) printf("no write");
        else printf("%u bytes changed, last [%04X]=%02X", changed, at, val);
        printf(" cycles=%u\n", cycles);
        failures += !ok;
    }
    test_fixture_free(&f);
    test_platform_uninstall();
    printf("%d failure(s)\n", failures);
    return failures ? 1 : 0;
}
