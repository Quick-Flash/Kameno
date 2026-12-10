# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Generate an original BIOS-free ARM/Thumb DMA and bitmap fixture."""

import argparse
import struct
from pathlib import Path


def cartridge():
    rom = bytearray(512)
    struct.pack_into("<I", rom, 0, 0xEA00002E)  # b 0xc0
    rom[0xA0:0xAC] = b"SUPREN PROBE"
    rom[0xAC:0xB0] = b"SUNE"
    rom[0xB2] = 0x96
    rom[0xBD] = (-sum(rom[0xA0:0xBD]) - 0x19) & 255

    # DMA3 fills mode 3 VRAM from one fixed source halfword.
    # Thumb code then writes two adjacent colors using halfword stores.
    thumb_entry = 0x130
    arm_start, literals_start = 0xC0, 0xF8
    arm, literals = [], []

    def load(register, value):
        pc = arm_start + len(arm) * 4 + 8
        literal = literals_start + len(literals) * 4
        arm.append(0xE59F0000 | register << 12 | (literal - pc))
        literals.append(value)

    load(0, 0x04000000)  # DISPCNT
    load(1, 0x00000403)  # mode 3, BG2 enabled
    arm.append(0xE1C010B0)  # strh r1, [r0]
    load(0, 0x03000000)  # fixed DMA source in internal work RAM
    arm.append(0xE3A0101F)  # mov r1, #red
    arm.append(0xE1C010B0)  # strh r1, [r0]
    load(0, 0x040000D4)  # DMA3SAD
    load(1, 0x03000000)
    load(2, 0x06000000)  # VRAM
    load(3, 0x81009600)  # enable, fixed source, 38400 halfwords
    arm.append(0xE880000E)  # stmia r0, {r1-r3}
    load(1, 0x08000000 | thumb_entry | 1)
    arm.append(0xE12FFF11)  # bx r1
    assert arm_start + len(arm) * 4 <= literals_start
    assert literals_start + len(literals) * 4 <= thumb_entry
    struct.pack_into(f"<{len(arm)}I", rom, arm_start, *arm)
    struct.pack_into(f"<{len(literals)}I", rom, literals_start, *literals)
    thumb = [
        0x4803,  # ldr r0, [pc, #12] (VRAM)
        0x4904,  # ldr r1, [pc, #16] (green)
        0x8001,  # strh r1, [r0]
        0x4904,  # ldr r1, [pc, #16] (blue)
        0x8041,  # strh r1, [r0, #2]
        0xE7FE,  # b .
    ]
    struct.pack_into(f"<{len(thumb)}H", rom, thumb_entry, *thumb)
    struct.pack_into("<III", rom, thumb_entry + 16, 0x06000000, 0x03E0, 0x7C00)
    return rom


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.parse_args().output.write_bytes(cartridge())
