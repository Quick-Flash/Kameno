/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* B2b: MMC1 WRAM protection, CHR-RAM 4KB banks, and SUROM PRG A18. */
#include "test.h"

static int failures;

static void check(int ok, const char* name) {
    printf("%s %s\n", ok ? "PASS" : "FAIL", name);
    failures += !ok;
}

static int fixture_make(test_fixture_t* fixture, uint16_t prg_units, uint16_t chr_units) {
    test_rom_spec_t spec;
    memset(&spec, 0, sizeof spec);
    spec.mapper = 1;
    spec.prg_units = prg_units;
    spec.chr_units = chr_units;
    spec.save = 1;
    spec.fill = TEST_ROM_FILL_RANDOM;
    return test_fixture_make(fixture, &spec) && fixture->nes != NULL;
}

static void mmc1_write(nes_t* nes, uint16_t address, uint8_t value) {
    for (uint8_t bit = 0; bit < 5; bit++) {
        nes_test_cpu_write(nes, address, (uint8_t)((value >> bit) & 1u));
    }
}

static void check_prg_slot(nes_t* nes, uint8_t slot, uint16_t bank, const char* name) {
    uint8_t* const actual = nes->nes_cpu.prg_banks[slot];
    uint8_t* const expected = nes->nes_rom.prg_rom + (size_t)bank * 8192u;
    if (actual != expected) {
        printf("  slot %u expected bank %u actual bank %u\n", slot, bank,
               (unsigned)((actual - nes->nes_rom.prg_rom) / 8192));
    }
    check(actual == expected, name);
}

static void check_chr_window(nes_t* nes, uint8_t window, uint8_t bank) {
    const uint16_t first = (uint16_t)((bank & 1u) * 4u);
    for (uint8_t i = 0; i < 4; i++) {
        check(nes->nes_ppu.pattern_table[window * 4u + i]
                  == nes->nes_rom.chr_rom + (size_t)(first + i) * 1024u,
              window == 0 ? "CHR-RAM $0000 4KB bank" : "CHR-RAM $1000 4KB bank");
    }
}

static void test_e000_disable(void) {
    test_fixture_t fixture;
    if (!fixture_make(&fixture, 8, 0)) {
        check(0, "MMC1 WRAM fixture");
        return;
    }
    nes_t* nes = fixture.nes;
    mmc1_write(nes, 0xE000, 0x0F);
    nes_test_cpu_write(nes, 0x6000, 0x6B);
    mmc1_write(nes, 0xE000, 0x1F);
    nes_test_cpu_write(nes, 0x6000, 0x80);
    mmc1_write(nes, 0xE000, 0x0F);
    check(nes_test_cpu_read(nes, 0x6000) == 0x6B, "$E000 bit 4 blocks WRAM write");
    test_fixture_free(&fixture);
}

static void test_snrom_disable(void) {
    test_fixture_t fixture;
    if (!fixture_make(&fixture, 8, 0)) {
        check(0, "SNROM WRAM fixture");
        return;
    }
    nes_t* nes = fixture.nes;
    mmc1_write(nes, 0xE000, 0x0F);
    nes_test_cpu_write(nes, 0x6000, 0x6B);
    mmc1_write(nes, 0xA000, 0x10);
    nes_test_cpu_write(nes, 0x6000, 0x80);
    mmc1_write(nes, 0xA000, 0x00);
    check(nes_test_cpu_read(nes, 0x6000) == 0x6B, "SNROM CHR0 bit 4 blocks WRAM write");
    test_fixture_free(&fixture);

    if (!fixture_make(&fixture, 8, 1)) {
        check(0, "CHR-ROM MMC1 WRAM fixture");
        return;
    }
    nes = fixture.nes;
    mmc1_write(nes, 0xE000, 0x0F);
    nes_test_cpu_write(nes, 0x6000, 0x6B);
    mmc1_write(nes, 0xA000, 0x10);
    nes_test_cpu_write(nes, 0x6000, 0x80);
    mmc1_write(nes, 0xA000, 0x00);
    check(nes_test_cpu_read(nes, 0x6000) == 0x80, "CHR-ROM board ignores SNROM WRAM disable");
    test_fixture_free(&fixture);

    if (!fixture_make(&fixture, 32, 0)) {
        check(0, "SUROM WRAM fixture");
        return;
    }
    nes = fixture.nes;
    mmc1_write(nes, 0xE000, 0x0F);
    nes_test_cpu_write(nes, 0x6000, 0x6B);
    mmc1_write(nes, 0xA000, 0x10);
    nes_test_cpu_write(nes, 0x6000, 0x80);
    mmc1_write(nes, 0xA000, 0x00);
    check(nes_test_cpu_read(nes, 0x6000) == 0x80, "SUROM CHR0 bit 4 does not disable WRAM");
    test_fixture_free(&fixture);
}

static void test_chr_ram_windows(void) {
    test_fixture_t fixture;
    if (!fixture_make(&fixture, 8, 0)) {
        check(0, "MMC1 CHR-RAM fixture");
        return;
    }
    nes_t* nes = fixture.nes;
    mmc1_write(nes, 0x8000, 0x1C);
    mmc1_write(nes, 0xA000, 0x01);
    mmc1_write(nes, 0xC000, 0x00);
    check_chr_window(nes, 0, 1);
    check_chr_window(nes, 1, 0);

    mmc1_write(nes, 0x8000, 0x0C);
    for (uint8_t i = 0; i < 8; i++) {
        check(nes->nes_ppu.pattern_table[i] == nes->nes_rom.chr_rom + (size_t)i * 1024u,
              "CHR-RAM 8KB mode restores full window");
    }
    mmc1_write(nes, 0x8000, 0x1C);
    check_chr_window(nes, 0, 1);
    check_chr_window(nes, 1, 0);
    test_fixture_free(&fixture);
}

static void test_surom_prg_banks(void) {
    test_fixture_t fixture;
    if (!fixture_make(&fixture, 32, 0)) {
        check(0, "SUROM PRG fixture");
        return;
    }
    nes_t* nes = fixture.nes;
    /* Select upper half at power-on: Holy Mapperel duplicates reset entry there. */
    check_prg_slot(nes, 0, 32, "SUROM power-on selects duplicated upper-half reset entry");
    check_prg_slot(nes, 2, 62, "SUROM power-on fixed bank stays in upper half");

    mmc1_write(nes, 0x8000, 0x00);
    mmc1_write(nes, 0xE000, 0x02);
    mmc1_write(nes, 0xA000, 0x10);
    for (uint8_t i = 0; i < 4; i++) check_prg_slot(nes, i, (uint16_t)(36u + i), "SUROM 32KB upper half");

    mmc1_write(nes, 0x8000, 0x08);
    mmc1_write(nes, 0xE000, 0x03);
    check_prg_slot(nes, 0, 32, "SUROM P=2 fixed first bank");
    check_prg_slot(nes, 1, 33, "SUROM P=2 fixed first bank high");
    check_prg_slot(nes, 2, 38, "SUROM P=2 switch bank in upper half");
    check_prg_slot(nes, 3, 39, "SUROM P=2 switch bank high in upper half");

    mmc1_write(nes, 0x8000, 0x0C);
    check_prg_slot(nes, 0, 38, "SUROM P=3 switch bank in upper half");
    check_prg_slot(nes, 1, 39, "SUROM P=3 switch bank high in upper half");
    check_prg_slot(nes, 2, 62, "SUROM P=3 fixed last bank in upper half");
    check_prg_slot(nes, 3, 63, "SUROM P=3 fixed last bank high in upper half");

    mmc1_write(nes, 0xA000, 0x00);
    check_prg_slot(nes, 0, 6, "SUROM CHR0 bit 4 returns switch bank to lower half");
    check_prg_slot(nes, 2, 30, "SUROM CHR0 bit 4 returns fixed bank to lower half");
    test_fixture_free(&fixture);

    if (!fixture_make(&fixture, 32, 1)) {
        check(0, "MMC1 CHR-ROM large PRG fixture");
        return;
    }
    nes = fixture.nes;
    mmc1_write(nes, 0xA000, 0x10);
    check_prg_slot(nes, 2, 62, "CHR-ROM MMC1 keeps global fixed bank");
    test_fixture_free(&fixture);
}

int main(void) {
    test_platform_install();
    test_e000_disable();
    test_snrom_disable();
    test_chr_ram_windows();
    test_surom_prg_banks();
    test_platform_uninstall();
    printf("%d failure(s)\n", failures);
    return failures ? 1 : 0;
}
