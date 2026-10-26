/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* B5a: cartridge region selection and PAL noise/DMC periods. */
#include "test.h"

#define PRG_SIZE 0x4000u
#define CHR_SIZE 0x2000u
#define ROM_SIZE (16u + PRG_SIZE + CHR_SIZE)

static int failures;

static void check(int ok, const char* name) {
    printf("%s %s\n", ok ? "PASS" : "FAIL", name);
    failures += !ok;
}

static void make_rom(uint8_t* rom, int nes2, uint8_t region) {
    memset(rom, 0, ROM_SIZE);
    memcpy(rom, "NES\x1a", 4);
    rom[4] = 1; /* 16KB PRG */
    rom[5] = 1; /* 8KB CHR */
    if (nes2) {
        rom[7] = 0x08; /* NES 2.0 identifier */
        rom[12] = region;
    } else {
        rom[9] = region;
    }

    uint8_t* const prg = rom + 16;
    prg[0] = 0x4c; /* JMP $8000 */
    prg[1] = 0x00;
    prg[2] = 0x80;
    for (unsigned vector = 0x3ffau; vector < 0x4000u; vector += 2u) {
        prg[vector] = 0x00;
        prg[vector + 1u] = 0x80;
    }
}

static void check_timing(const nes_t* nes, int pal, const char* label) {
    const nes_timing_t* const t = &nes->timing;
    char name[96];

#define TIMING_CHECK(field, expected) do { \
    snprintf(name, sizeof name, "%s %s=%u", label, #field, (unsigned)(expected)); \
    check(t->field == (expected), name); \
} while (0)

    TIMING_CHECK(frame_rate, pal ? 50u : 60u);
    TIMING_CHECK(line_clocks, pal ? 106u : 113u);
    TIMING_CHECK(line_split, pal ? 80u : 85u);
    TIMING_CHECK(remainder_add, pal ? 9u : 2u);
    TIMING_CHECK(remainder_mod, pal ? 16u : 3u);
    TIMING_CHECK(vblank_lines, pal ? 70u : 20u);
    TIMING_CHECK(apu_frame_divisor, pal ? 78u : 66u);
    TIMING_CHECK(samples_per_frame, pal ? 882u : 735u);
    TIMING_CHECK(cpu_clock, pal ? 1662607u : 1789773u);
#undef TIMING_CHECK
}

static void load_and_check(nes_t* nes, uint8_t* rom, int nes2, uint8_t region,
                           int expected_pal, const char* label) {
    make_rom(rom, nes2, region);
    const int rc = nes_load_rom(nes, rom);
    char name[96];
    snprintf(name, sizeof name, "%s loads", label);
    check(rc == NES_OK, name);
    if (rc == NES_OK) {
        check_timing(nes, expected_pal, label);
        check(nes_unload_rom(nes) == NES_OK, "unload region fixture");
    }
}

static void test_header_region(void) {
    static uint8_t rom[ROM_SIZE];
    nes_t* nes = nes_init();
    check(nes != NULL, "allocate header fixture context");
    if (nes == NULL) return;

    check_timing(nes, 0, "fresh context defaults NTSC");
    load_and_check(nes, rom, 0, 1, 1, "iNES byte 9 selects PAL");
    load_and_check(nes, rom, 1, 1, 1, "NES 2.0 byte 12 selects PAL");
    load_and_check(nes, rom, 0, 0, 0, "iNES NTSC remains NTSC");
    load_and_check(nes, rom, 1, 2, 0, "NES 2.0 dual region defaults NTSC");

    make_rom(rom, 1, 3);
    const int dendy_rc = nes_load_rom(nes, rom);
    check(dendy_rc != NES_OK, "NES 2.0 Dendy is rejected");
    if (dendy_rc == NES_OK) check(nes_unload_rom(nes) == NES_OK, "unload Dendy fixture");

    make_rom(rom, 0, 1);
    const int pal_rc = nes_load_rom(nes, rom);
    check(pal_rc == NES_OK, "PAL-to-NTSC reuse setup loads PAL");
    if (pal_rc == NES_OK) {
        /* Explicitly establish PAL state even on the frozen header parser. */
        nes_timing_set_pal(nes);
        check_timing(nes, 1, "PAL-to-NTSC reuse starts PAL");
        check(nes_unload_rom(nes) == NES_OK, "unload PAL before NTSC reuse");
        make_rom(rom, 0, 0);
        const int ntsc_rc = nes_load_rom(nes, rom);
        check(ntsc_rc == NES_OK, "PAL-to-NTSC reuse loads NTSC");
        if (ntsc_rc == NES_OK) {
            check_timing(nes, 0, "PAL-to-NTSC context reuse resets timing");
            check(nes_unload_rom(nes) == NES_OK, "unload reused context");
        }
    }
    nes_deinit(nes);
}

static void set_ntsc_timing(nes_t* nes) {
    nes->timing.line_clocks = 113;
    nes->timing.line_split = 85;
    nes->timing.remainder_add = 2;
    nes->timing.remainder_mod = 3;
    nes->timing.vblank_lines = 20;
    nes->timing.apu_frame_divisor = 66;
    nes->timing.cpu_clock = 1789773;
    nes->timing.samples_per_frame = 735;
    nes->timing.frame_rate = 60;
}

static void test_dmc_rates(void) {
    /* Independent literal periods from NESdev APU_DMC. */
    static const uint16_t ntsc[16] = {
        428, 380, 340, 320, 286, 254, 226, 214,
        190, 160, 142, 128, 106, 84, 72, 54,
    };
    static const uint16_t pal[16] = {
        398, 354, 316, 298, 276, 236, 210, 198,
        176, 148, 132, 118, 98, 78, 66, 50,
    };

    for (unsigned region = 0; region < 2; ++region) {
        nes_t nes = {0};
        if (region) nes_timing_set_pal(&nes);
        else set_ntsc_timing(&nes);
        nes_apu_init(&nes);
        const uint16_t* const expected = region ? pal : ntsc;
        char name[80];
        snprintf(name, sizeof name, "%s DMC init rate 0", region ? "PAL" : "NTSC");
        check(nes.nes_apu.dmc.timer_period == expected[0], name);
        for (uint8_t rate = 0; rate < 16; ++rate) {
            nes_write_apu_register(&nes, 0x4010, rate);
            snprintf(name, sizeof name, "%s DMC rate %u", region ? "PAL" : "NTSC", rate);
            check(nes.nes_apu.dmc.timer_period == expected[rate], name);
        }
    }
}

static void test_noise_lfsr(void) {
    /* Independent PAL/NTSC period tables from NESdev APU_Noise. Expected
       states apply floor(samples * CPU / (44100 * period)) shifts from 1,
       with feedback bit 0 XOR bit 1 shifted into bit 14. */
    static const uint16_t ntsc[16] = {
        13093, 32083, 8189, 383, 2079, 13056, 8199, 30720,
        640, 16387, 3072, 2, 64, 256, 4096, 16384,
    };
    static const uint16_t pal[16] = {
        21519, 24582, 10654, 864, 6168, 2720, 34, 30,
        24578, 1280, 192, 12288, 16, 128, 2048, 8192,
    };

    for (unsigned region = 0; region < 2; ++region) {
        const uint16_t* const expected = region ? pal : ntsc;
        for (uint8_t period = 0; period < 16; ++period) {
            nes_t nes = {0};
            if (region) nes_timing_set_pal(&nes);
            else set_ntsc_timing(&nes);
            nes_apu_init(&nes);
            nes.nes_apu.status_noise = 1;
            nes.nes_apu.noise.length_counter = 1;
            nes.nes_apu.noise.constant_volume = 1;
            nes.nes_apu.noise.volume_envelope = 15;
            nes.nes_apu.noise.noise_period = period;
            nes.nes_apu.noise.lfsr = 1;
            nes.nes_apu.noise.lfsr_acc = 0;
            nes_apu_frame(&nes);

            char name[80];
            snprintf(name, sizeof name, "%s noise LFSR period %u after one APU segment",
                     region ? "PAL" : "NTSC", period);
            check(nes.nes_apu.noise.lfsr == expected[period], name);
        }
    }
}

int main(void) {
    test_header_region();
    test_dmc_rates();
    test_noise_lfsr();
    printf("\n%d failure(s)\n", failures);
    return failures ? 1 : 0;
}
