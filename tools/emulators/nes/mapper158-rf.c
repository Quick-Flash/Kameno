/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* A3 regression (N2, docs/emulators/nes-mapper158-diagnosis.md): reduced
 * mapper 158 (Tengen 800037 / RAMBO-1) bank select cases. check.py --corrected
 * builds it against the frozen and the corrected PeakRacing tree. Exit 0
 * only when every case matches RAMBO-1: $8000 index 0-9 and 15 (RF) select
 * registers, 10-14 select none. */
#include "test.h"

static int failures;

static void report(int ok, const char* name, const char* expect, const char* actual) {
    printf("%s %-34s expect %-22s actual %s\n", ok ? "PASS" : "FAIL", name, expect, actual);
    failures += !ok;
}

/* The synthetic fill repeats every 8 KiB inside a 16 KiB unit, so each
 * 8 KiB bank gets its own tag byte at offset $0100 (main() writes it). */
#define TAG_OFFSET 0x0100u
static int visible_bank(nes_t* nes, uint16_t cpu) {
    return nes_test_cpu_read(nes, (uint16_t)(cpu + TAG_OFFSET)) - 0x40;
}

static void check_bank(nes_t* nes, const char* name, uint16_t cpu, int expect) {
    char e[32], a[32];
    int got = visible_bank(nes, cpu);
    snprintf(e, sizeof e, "$%04X=bank %d", cpu, expect);
    snprintf(a, sizeof a, "$%04X=bank %d", cpu, got);
    report(got == expect, name, e, a);
}

static const char* mirroring(nes_t* nes) {
    uint8_t** nt = nes->nes_ppu.name_table;
    if (nt[0] == nt[2] && nt[0] != nt[1]) return "vertical";
    if (nt[0] == nt[1] && nt[0] != nt[2]) return "horizontal";
    return "other";
}

int main(void) {
    test_platform_install();
    test_rom_spec_t spec;
    memset(&spec, 0, sizeof(spec));
    spec.mapper = 158;
    spec.prg_units = 4;          /* 8 x 8 KiB PRG banks, as in the write storm */
    spec.chr_units = 1;
    spec.save = 1;
    spec.fill = TEST_ROM_FILL_RANDOM;
    test_fixture_t f;
    if (!test_fixture_make(&f, &spec) || f.nes == NULL) {
        printf("fixture failed\n");
        return 2;
    }
    nes_t* nes = f.nes;
    for (int b = 0; b < nes->nes_rom.prg_rom_size * 2; ++b)
        nes->nes_rom.prg_rom[b * 8192 + TAG_OFFSET] = (uint8_t)(0x40 + b);

    /* Control: power-on layout ($C000 = second-last, kept by the patch). */
    check_bank(nes, "power-on $C000 (control)", 0xC000, 6);

    /* Case 1: reduced write-storm trigger. Index 12 selects no register,
     * so mirroring must stay as $A000 set it. Unpatched: bank_values[12]
     * (UBSan: index 12 out of bounds), lands on `mirroring`. */
    nes_test_cpu_write(nes, 0xA000, 0x00);           /* vertical */
    nes_test_cpu_write(nes, 0x8000, 0x0C);           /* select index 12 */
    nes_test_cpu_write(nes, 0x8001, 0x01);           /* data */
    report(strcmp(mirroring(nes), "vertical") == 0, "idx 12 write keeps mirroring",
           "vertical", mirroring(nes));

    /* Case 2: RF in PRG mode 0 maps $C000. */
    nes_test_cpu_write(nes, 0x8000, 0x0F);
    nes_test_cpu_write(nes, 0x8001, 0x03);
    check_bank(nes, "RF=3, P=0 -> $C000", 0xC000, 3);

    /* Case 3: RF in PRG mode 1 maps $8000; R6 moves to $C000. */
    nes_test_cpu_write(nes, 0x8000, 0x06);
    nes_test_cpu_write(nes, 0x8001, 0x02);           /* R6 = 2 (control) */
    check_bank(nes, "R6=2, P=0 -> $8000 (control)", 0x8000, 2);
    nes_test_cpu_write(nes, 0x8000, 0x4F);
    nes_test_cpu_write(nes, 0x8001, 0x05);
    check_bank(nes, "RF=5, P=1 -> $8000", 0x8000, 5);
    check_bank(nes, "R6=2, P=1 -> $C000 (control)", 0xC000, 2);

    test_fixture_free(&f);
    test_platform_uninstall();
    printf("%d failure(s)\n", failures);
    return failures ? 1 : 0;
}
