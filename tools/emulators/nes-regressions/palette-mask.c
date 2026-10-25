/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/* B6: PPUMASK grayscale and deterministic RGB emphasis approximation. */
#include "test.h"

static int failures;

static void check(int ok, const char* name) {
    printf("%s %s\n", ok ? "PASS" : "FAIL", name);
    failures += !ok;
}

int main(void) {
    static const uint32_t ntsc_white[8] = {
        0xffffffffu, 0xffffbfbfu, 0xffbfffbfu, 0xffbfbf8fu,
        0xffbfbfffu, 0xffbf8fbfu, 0xff8fbfbfu, 0xff8f8f8fu,
    };
    static const uint32_t pal_white[8] = {
        0xffffffffu, 0xffbfffbfu, 0xffffbfbfu, 0xffbfbf8fu,
        0xffbfbfffu, 0xff8fbfbfu, 0xffbf8fbfu, 0xff8f8f8fu,
    };
    static const uint32_t grayscale[4] = {
        0xff757575u, 0xffbcbcbcu, 0xffffffffu, 0xffffffffu,
    };
    nes_t nes = {0};
    for (unsigned i = 0; i < 32; ++i) nes.nes_ppu.palette_indexes[i] = 0x30u;

    nes.timing.frame_rate = 60u;
    for (unsigned tint = 0; tint < 8; ++tint) {
        nes.nes_ppu.ppu_mask = (uint8_t)(tint << 5);
        nes_palette_generate(&nes);
        char name[64];
        snprintf(name, sizeof name, "NTSC white tint %u", tint);
        check(nes.nes_ppu.palette[0] == ntsc_white[tint], name);
    }

    nes.timing.frame_rate = 50u;
    for (unsigned tint = 0; tint < 8; ++tint) {
        nes.nes_ppu.ppu_mask = (uint8_t)(tint << 5);
        nes_palette_generate(&nes);
        char name[64];
        snprintf(name, sizeof name, "PAL white tint %u", tint);
        check(nes.nes_ppu.palette[0] == pal_white[tint], name);
    }

    nes.timing.frame_rate = 60u;
    nes.nes_ppu.ppu_mask = 1u;
    for (unsigned index = 0; index < 64; ++index) {
        nes.nes_ppu.palette_indexes[0] = (uint8_t)index;
        nes_palette_generate(&nes);
        char name[64];
        snprintf(name, sizeof name, "grayscale palette index %u", index);
        check(nes.nes_ppu.palette[0] == grayscale[(index >> 4) & 3u], name);
    }

    nes.nes_ppu.palette_indexes[0] = 0x3fu;
    nes.nes_ppu.ppu_mask = 0u;
    nes_palette_generate(&nes);
    check(nes.nes_ppu.palette[0] == 0xff000000u, "mask zero keeps raw index 3f black");
    nes_write_ppu_register(&nes, 0x2001u, 1u);
    check(nes.nes_ppu.palette[0] == 0xffffffffu, "$2001 grayscale refreshes cache without palette write");

    printf("\n%d failure(s)\n", failures);
    return failures ? 1 : 0;
}
