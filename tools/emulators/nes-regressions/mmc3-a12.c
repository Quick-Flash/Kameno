/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* B2a: CPU-driven A12 clocks and MMC3B reload-to-zero IRQ. Uses public
 * PPU register path, so frozen core fails without any new exported symbols.
 * Instruction-level low-time filter is tested in CPU-cycle units. */
#include "test.h"

static int failures;

static void check(int ok, const char* name) {
    printf("%s %s\n", ok ? "PASS" : "FAIL", name);
    failures += !ok;
}

static void tick(nes_t* nes, uint16_t cycles) {
    if (nes->nes_mapper.mapper_cpu_clock)
        nes->nes_mapper.mapper_cpu_clock(nes, cycles);
}

static void address(nes_t* nes, uint16_t value) {
    nes->nes_ppu.w = 0;
    nes_write_ppu_register(nes, 0x2006, (uint8_t)(value >> 8));
    nes_write_ppu_register(nes, 0x2006, (uint8_t)value);
}

static void acknowledge(nes_t* nes) {
    nes_test_cpu_write(nes, 0xE000, 0);
    nes_test_cpu_write(nes, 0xE001, 0);
}

int main(void) {
    test_platform_install();
    test_rom_spec_t spec;
    memset(&spec, 0, sizeof spec);
    spec.mapper = 4;
    spec.prg_units = 2;
    spec.chr_units = 1;
    spec.fill = TEST_ROM_FILL_RANDOM;
    test_fixture_t fixture;
    if (!test_fixture_make(&fixture, &spec) || fixture.nes == NULL)
        return 2;
    nes_t* nes = fixture.nes;
    nes->nes_ppu.ppu_mask = 0;
    nes_test_cpu_write(nes, 0xC000, 0);
    nes_test_cpu_write(nes, 0xC001, 0);
    acknowledge(nes);

    address(nes, 0);
    tick(nes, 3);
    nes_write_ppu_register(nes, 0x2006, 0x10);
    check(!nes->nes_cpu.irq_pending, "first PPUADDR write does not drive A12");
    nes_write_ppu_register(nes, 0x2006, 0);
    check(nes->nes_cpu.irq_pending, "second PPUADDR write clocks reload-zero IRQ with rendering off");
    acknowledge(nes);
    address(nes, 0x1001);
    tick(nes, 8);
    address(nes, 0x1002);
    check(!nes->nes_cpu.irq_pending, "repeated high address never clocks");

    address(nes, 0);
    tick(nes, 2);
    address(nes, 0x1000);
    check(!nes->nes_cpu.irq_pending, "short low interval rejected");
    address(nes, 0);
    tick(nes, 3);
    address(nes, 0x1000);
    check(nes->nes_cpu.irq_pending, "qualified low interval accepted");
    acknowledge(nes);

    address(nes, 0x0FFF);
    tick(nes, 3);
    (void)nes_read_ppu_register(nes, 0x2007);
    check(nes->nes_cpu.irq_pending, "PPUDATA read increment drives A12");
    acknowledge(nes);
    address(nes, 0x0FFF);
    tick(nes, 3);
    nes_write_ppu_register(nes, 0x2007, 0);
    check(nes->nes_cpu.irq_pending, "PPUDATA write increment drives A12");
    acknowledge(nes);

    nes_test_cpu_write(nes, 0xC000, 1);
    nes_test_cpu_write(nes, 0xC001, 0);
    address(nes, 0);
    tick(nes, 3);
    address(nes, 0x1000);
    check(!nes->nes_cpu.irq_pending, "reload-one does not assert IRQ");
    address(nes, 0);
    tick(nes, 3);
    address(nes, 0x1000);
    check(nes->nes_cpu.irq_pending, "next clock decrements one to zero");
    acknowledge(nes);

    nes_test_cpu_write(nes, 0xC000, 0);
    nes_test_cpu_write(nes, 0xC001, 0);
    nes->nes_ppu.MASK_b = 1;
    nes->nes_mapper.mapper_hsync(nes);
    check(nes->nes_cpu.irq_pending, "rendering scanline uses same MMC3B clock");
    acknowledge(nes);
    nes->nes_ppu.ppu_mask = 0;
    nes->nes_mapper.mapper_hsync(nes);
    check(!nes->nes_cpu.irq_pending, "disabled rendering does not synthesize scanline clock");

    test_fixture_free(&fixture);
    test_platform_uninstall();
    printf("%d failure(s)\n", failures);
    return failures ? 1 : 0;
}
