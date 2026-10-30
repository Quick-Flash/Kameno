/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::{Host, HostContext, Nes};
use crate::{cartridge::Mirroring, nes, nes_mapper};

use core::mem::MaybeUninit;

const PRG_BYTES: u32 = 16 * 16 * 1024;
const CHR_BYTES: u32 = 32 * 8 * 1024;

struct PatternHost {
    mapper: u8,
}

impl Host for PatternHost {
    fn rom_len(&self) -> u32 {
        16 + PRG_BYTES + CHR_BYTES
    }

    fn rom_read(&mut self, offset: u32) -> u8 {
        if offset >= 16 {
            return 0;
        }
        match offset {
            0..=3 => b"NES\x1a"[offset as usize],
            4 => 16,
            5 => 32,
            6 => (self.mapper & 0x0f) << 4 | 1,
            7 => self.mapper & 0xf0,
            _ => 0,
        }
    }

    fn prg_ram_len(&self) -> u32 {
        8192
    }
    fn prg_ram_read(&mut self, _: u16) -> u8 {
        0
    }
    fn prg_ram_write(&mut self, _: u16, _: u8) {}
    fn chr_ram_len(&self) -> u32 {
        8192
    }
    fn chr_ram_read(&mut self, _: u32) -> u8 {
        0
    }
    fn chr_ram_write(&mut self, _: u32, _: u8) {}
    fn draw_line(&mut self, _: u16, _: &[u8; 256], _: u8) {}
    fn audio(&mut self, _: &[u8]) {}
}

fn with_mapper<R>(mapper: u8, test: impl FnOnce(&mut Nes<'_, PatternHost>) -> R) -> R {
    let context = HostContext::new(PatternHost { mapper });
    let mut slot = MaybeUninit::<Nes<'_, PatternHost>>::uninit();
    let result = {
        let mut nes = unsafe { Nes::init_in_place(&mut slot, &context) }
            .expect("synthetic supported mapper image");
        test(nes)
    };
    unsafe { slot.assume_init_drop() };
    result
}

unsafe fn core_mut<'vm, 'host, H: Host>(nes: &'vm mut Nes<'host, H>) -> &'vm mut nes::nes<'host> {
    &mut nes.core
}

// Mapper tables below assert logical bank positions. Runtime tables include
// the host's file-header base so byte callbacks need no repeated addition.
fn prg_bank_offsets(core: &nes::nes<'_>) -> [u32; 4] {
    core.prg_offsets.map(|offset| offset - core.bus.prg_base)
}

fn chr_bank_offsets(core: &nes::nes<'_>) -> [u32; 8] {
    core.chr_offsets.map(|offset| offset - core.bus.chr_base)
}

unsafe fn mapper_write(core: &mut nes::nes<'_>, address: u16, value: u8) {
    unsafe {
        let write = core.nes_mapper.mapper_write.expect("mapper write callback");
        write.call(core, address, value);
    }
}

fn mirror_slots(core: &nes::nes<'_>) -> [usize; 4] {
    let names = core.nes_ppu.banks.nametable;
    core::array::from_fn(|i| match names[i] {
        crate::nes::PpuNameBank::Vram(page) => usize::from(page),
        _ => usize::MAX,
    })
}

#[test]
fn bank_helpers_preserve_wrap_zero_and_edge_slot_semantics() {
    with_mapper(0, |mut nes| unsafe {
        let core = core_mut(nes);
        let prg_base = core.bus.prg_base;
        let chr_base = core.bus.chr_base;

        core.nes_rom.prg_rom_size = 16;
        assert_eq!(
            nes_mapper::nes_load_prgrom_8k(3, 31, core),
            nes_mapper::NES_STREAM_OK
        );
        assert_eq!(core.prg_offsets[3] - prg_base, 31 * 8192);
        assert_eq!(
            nes_mapper::nes_load_prgrom_16k(1, 15, core),
            nes_mapper::NES_STREAM_OK
        );
        assert_eq!(&prg_bank_offsets(core)[2..], &[30 * 8192, 31 * 8192]);
        assert_eq!(
            nes_mapper::nes_load_prgrom_32k(0, 7, core),
            nes_mapper::NES_STREAM_OK
        );
        assert_eq!(
            prg_bank_offsets(core),
            [28 * 8192, 29 * 8192, 30 * 8192, 31 * 8192]
        );

        core.nes_rom.prg_rom_size = 0;
        assert_eq!(
            nes_mapper::nes_load_prgrom_8k(0, 7, core),
            nes_mapper::NES_STREAM_OK
        );
        assert_eq!(core.prg_offsets[0] - prg_base, 0);

        core.nes_rom.chr_rom_size = 32;
        assert_eq!(
            nes_mapper::nes_load_chrrom_1k(7, 255, core),
            nes_mapper::NES_STREAM_OK
        );
        assert_eq!(core.chr_offsets[7] - chr_base, 255 * 1024);
        assert_eq!(
            nes_mapper::nes_load_chrrom_4k(1, 63, core),
            nes_mapper::NES_STREAM_OK
        );
        assert_eq!(
            &chr_bank_offsets(core)[4..],
            &[
                63 * 4096,
                63 * 4096 + 1024,
                63 * 4096 + 2048,
                63 * 4096 + 3072
            ]
        );
        assert_eq!(
            nes_mapper::nes_load_chrrom_8k(0, 31, core),
            nes_mapper::NES_STREAM_OK
        );
        assert_eq!(
            chr_bank_offsets(core),
            [
                31 * 8192,
                31 * 8192 + 1024,
                31 * 8192 + 2048,
                31 * 8192 + 3072,
                31 * 8192 + 4096,
                31 * 8192 + 5120,
                31 * 8192 + 6144,
                31 * 8192 + 7168
            ]
        );

        let previous_offsets = core.chr_offsets;
        let previous_banks = core.nes_ppu.banks.pattern;
        assert_eq!(
            nes_mapper::nes_load_chrrom_4k(2, 0, core),
            nes_mapper::NES_STREAM_ERR_READ
        );
        assert_eq!(core.chr_offsets, previous_offsets);
        assert!(core.nes_ppu.banks.pattern == previous_banks);

        core.nes_rom.chr_rom_size = 0;
        assert_eq!(
            nes_mapper::nes_load_chrrom_1k(7, 99, core),
            nes_mapper::NES_STREAM_OK
        );
        assert_eq!(core.chr_offsets[7] - chr_base, 7 * 1024);
        assert_eq!(
            nes_mapper::nes_load_chrrom_4k(1, 99, core),
            nes_mapper::NES_STREAM_OK
        );
        assert_eq!(
            &chr_bank_offsets(core)[4..],
            &[4 * 1024, 5 * 1024, 6 * 1024, 7 * 1024]
        );
        assert_eq!(
            nes_mapper::nes_load_chrrom_8k(0, 99, core),
            nes_mapper::NES_STREAM_OK
        );
        assert_eq!(
            chr_bank_offsets(core),
            [0, 1024, 2048, 3072, 4096, 5120, 6144, 7168]
        );
    });
}

unsafe fn write_mmc1(core: &mut nes::nes<'_>, address: u16, value: u8) {
    unsafe {
        for bit in 0..5 {
            mapper_write(core, address, (value >> bit) & 1);
        }
    }
}

#[cfg(any(feature = "mapper-all", feature = "mapper1"))]
#[test]
fn mmc1_serial_registers_select_prg_chr_and_mirroring_tables() {
    with_mapper(1, |mut nes| unsafe {
        let core = core_mut(nes);
        assert_eq!(
            prg_bank_offsets(core),
            [0, 8192, 15 * 16 * 1024, 15 * 16 * 1024 + 8192]
        );

        // Control: horizontal mirroring, fixed last 16 KiB, switch lower 16 KiB.
        write_mmc1(core, 0x8000, 0x0f);
        write_mmc1(core, 0xe000, 5);
        assert_eq!(
            prg_bank_offsets(core),
            [
                5 * 16 * 1024,
                5 * 16 * 1024 + 8192,
                15 * 16 * 1024,
                15 * 16 * 1024 + 8192
            ]
        );
        assert_eq!(mirror_slots(core), [0, 0, 1, 1]);

        // Control mode 2 fixes first 16 KiB and switches upper 16 KiB.
        write_mmc1(core, 0x8000, 0x08);
        write_mmc1(core, 0xe000, 3);
        assert_eq!(
            prg_bank_offsets(core),
            [0, 8192, 3 * 16 * 1024, 3 * 16 * 1024 + 8192]
        );

        // 4 KiB CHR mode selects independent 4 KiB banks.
        write_mmc1(core, 0x8000, 0x1c);
        write_mmc1(core, 0xa000, 3);
        write_mmc1(core, 0xc000, 5);
        assert_eq!(
            chr_bank_offsets(core),
            [
                12 * 1024,
                13 * 1024,
                14 * 1024,
                15 * 1024,
                20 * 1024,
                21 * 1024,
                22 * 1024,
                23 * 1024
            ]
        );

        // Reset serial shift register; reset selects fixed-last-bank mode.
        mapper_write(core, 0x8000, 0x80);
        assert_eq!(
            prg_bank_offsets(core),
            [
                3 * 16 * 1024,
                3 * 16 * 1024 + 8192,
                15 * 16 * 1024,
                15 * 16 * 1024 + 8192
            ]
        );
    });
}

#[cfg(any(feature = "mapper-all", feature = "mapper2"))]
#[test]
fn uxrom_switches_lower_prg_and_keeps_last_bank_fixed() {
    with_mapper(2, |mut nes| unsafe {
        let core = core_mut(nes);
        assert_eq!(
            prg_bank_offsets(core),
            [0, 8192, 15 * 16 * 1024, 16 * 16 * 1024 - 8192]
        );
        mapper_write(core, 0x8000, 6);
        assert_eq!(
            prg_bank_offsets(core),
            [
                6 * 16 * 1024,
                6 * 16 * 1024 + 8192,
                15 * 16 * 1024,
                16 * 16 * 1024 - 8192
            ]
        );
    });
}

#[cfg(any(feature = "mapper-all", feature = "mapper3"))]
#[test]
fn cnrom_selects_chr_8k_bank_without_changing_prg() {
    with_mapper(3, |mut nes| unsafe {
        let core = core_mut(nes);
        let prg = prg_bank_offsets(core);
        mapper_write(core, 0x8000, 3);
        assert_eq!(
            chr_bank_offsets(core),
            [
                24 * 1024,
                25 * 1024,
                26 * 1024,
                27 * 1024,
                28 * 1024,
                29 * 1024,
                30 * 1024,
                31 * 1024
            ]
        );
        assert_eq!(prg_bank_offsets(core), prg);
    });
}

#[cfg(any(feature = "mapper-all", feature = "mapper4"))]
#[test]
fn mmc3_prg_chr_modes_mirroring_and_a12_irq_tables() {
    with_mapper(4, |mut nes| unsafe {
        let core = core_mut(nes);
        mapper_write(core, 0x8000, 0x06);
        mapper_write(core, 0x8001, 5);
        assert_eq!(
            prg_bank_offsets(core),
            [5 * 8192, 8192, 30 * 8192, 31 * 8192]
        );

        mapper_write(core, 0x8000, 0x46);
        mapper_write(core, 0x8001, 5);
        assert_eq!(
            prg_bank_offsets(core),
            [30 * 8192, 8192, 5 * 8192, 31 * 8192]
        );

        mapper_write(core, 0x8000, 0x00);
        mapper_write(core, 0x8001, 6);
        mapper_write(core, 0x8000, 0x01);
        mapper_write(core, 0x8001, 8);
        assert_eq!(
            chr_bank_offsets(core),
            [6 * 1024, 7 * 1024, 8 * 1024, 9 * 1024, 0, 0, 0, 0]
        );

        mapper_write(core, 0x8000, 0x82);
        for (register, bank) in [(2, 10), (3, 11), (4, 12), (5, 13)] {
            mapper_write(core, 0x8000, 0x80 | register);
            mapper_write(core, 0x8001, bank);
        }
        assert_eq!(
            chr_bank_offsets(core),
            [
                10 * 1024,
                11 * 1024,
                12 * 1024,
                13 * 1024,
                6 * 1024,
                7 * 1024,
                8 * 1024,
                9 * 1024
            ]
        );
        mapper_write(core, 0xa000, 1);
        assert_eq!(mirror_slots(core), [0, 0, 1, 1]);

        // Qualified A12 rises clock IRQ counter after the core's low-cycle filter.
        mapper_write(core, 0xc000, 1);
        mapper_write(core, 0xc001, 0);
        mapper_write(core, 0xe001, 0);
        nes_mapper::nes_mapper4::nes_mapper4_ppu_address(core, 0x0000);
        nes_mapper::nes_mapper4::nes_mapper4_ppu_address(core, 0x1000);
        assert_eq!(core.nes_mapper.state.mapper4_ref().irq_counter, 1);
        nes_mapper::nes_mapper4::nes_mapper4_ppu_address(core, 0x0000);
        assert_eq!(core.nes_mapper.state.mapper4_ref().a12_low_cycles, 0);
        assert!(core.nes_mapper.mapper_cpu_clock.is_some());
        core.nes_mapper.mapper_cpu_clock.unwrap().call(core, 1);
        assert_eq!(core.nes_mapper.state.mapper4_ref().a12_low_cycles, 1);
        assert!(core.nes_mapper.mapper_cpu_clock.is_some());
        core.nes_mapper.mapper_cpu_clock.unwrap().call(core, 1);
        assert_eq!(core.nes_mapper.state.mapper4_ref().a12_low_cycles, 2);
        assert!(core.nes_mapper.mapper_cpu_clock.is_some());
        core.nes_mapper.mapper_cpu_clock.unwrap().call(core, 1);
        assert_eq!(core.nes_mapper.state.mapper4_ref().a12_low_cycles, 3);
        assert!(core.nes_mapper.mapper_cpu_clock.is_none());
        core.nes_mapper.mapper_state_reapply.unwrap().call(core);
        assert!(core.nes_mapper.mapper_cpu_clock.is_none());
        nes_mapper::nes_mapper4::nes_mapper4_ppu_address(core, 0x1000);
        assert_eq!(core.nes_mapper.state.mapper4_ref().irq_counter, 0);
        assert_eq!(core.nes_cpu.irq_pending, 1);
        assert!(core.nes_mapper.mapper_cpu_clock.is_none());
        nes_mapper::nes_mapper4::nes_mapper4_ppu_address(core, 0x0000);
        assert_eq!(core.nes_mapper.state.mapper4_ref().a12_low_cycles, 0);
        assert!(core.nes_mapper.mapper_cpu_clock.is_some());
        core.nes_mapper.mapper_state_reapply.unwrap().call(core);
        assert!(core.nes_mapper.mapper_cpu_clock.is_some());
    });
}

#[cfg(any(feature = "mapper-all", feature = "mapper7"))]
#[test]
fn axrom_selects_32k_prg_and_one_screen_page() {
    with_mapper(7, |mut nes| unsafe {
        let core = core_mut(nes);
        mapper_write(core, 0x8000, 0x13);
        assert_eq!(
            prg_bank_offsets(core),
            [
                3 * 32 * 1024,
                3 * 32 * 1024 + 8192,
                3 * 32 * 1024 + 16 * 1024,
                3 * 32 * 1024 + 24 * 1024
            ]
        );
        assert_eq!(mirror_slots(core), [1, 1, 1, 1]);
        mapper_write(core, 0x8000, 2);
        assert_eq!(mirror_slots(core), [0, 0, 0, 0]);
    });
}

#[cfg(any(feature = "mapper-all", feature = "mapper9"))]
#[test]
fn mmc2_registers_select_latch_banks_and_mirroring() {
    with_mapper(9, |mut nes| unsafe {
        let core = core_mut(nes);
        mapper_write(core, 0xa000, 5);
        assert_eq!(
            prg_bank_offsets(core),
            [5 * 8192, 29 * 8192, 30 * 8192, 31 * 8192]
        );

        for (address, bank) in [(0xb000, 3), (0xc000, 4), (0xd000, 5), (0xe000, 6)] {
            mapper_write(core, address, bank);
        }
        assert_eq!(
            chr_bank_offsets(core),
            [
                4 * 4096,
                4 * 4096 + 1024,
                4 * 4096 + 2 * 1024,
                4 * 4096 + 3 * 1024,
                6 * 4096,
                6 * 4096 + 1024,
                6 * 4096 + 2 * 1024,
                6 * 4096 + 3 * 1024
            ]
        );
        let ppu_access = core.nes_mapper.mapper_ppu.unwrap();
        // MMC2 low-table switches occur at exact FD8/FE8 addresses.
        ppu_access.call(core, 0x0fd9);
        ppu_access.call(core, 0x0fdf);
        let chr_offsets = chr_bank_offsets(core);
        assert_eq!(chr_offsets[0], 4 * 4096);
        ppu_access.call(core, 0x0fd8);
        let chr_offsets = chr_bank_offsets(core);
        assert_eq!(
            chr_offsets[0..4],
            [3 * 4096, 3 * 4096 + 1024, 3 * 4096 + 2048, 3 * 4096 + 3072]
        );
        ppu_access.call(core, 0x0fef);
        let chr_offsets = chr_bank_offsets(core);
        assert_eq!(
            chr_offsets[0..4],
            [3 * 4096, 3 * 4096 + 1024, 3 * 4096 + 2048, 3 * 4096 + 3072]
        );
        ppu_access.call(core, 0x0fe8);
        let chr_offsets = chr_bank_offsets(core);
        assert_eq!(
            chr_offsets[0..4],
            [4 * 4096, 4 * 4096 + 1024, 4 * 4096 + 2048, 4 * 4096 + 3072]
        );

        ppu_access.call(core, 0x1fd7);
        let chr_offsets = chr_bank_offsets(core);
        assert_eq!(chr_offsets[4], 6 * 4096);
        ppu_access.call(core, 0x1fdf);
        let chr_offsets = chr_bank_offsets(core);
        assert_eq!(
            chr_offsets[4..8],
            [5 * 4096, 5 * 4096 + 1024, 5 * 4096 + 2048, 5 * 4096 + 3072]
        );
        ppu_access.call(core, 0x1ff0);
        let chr_offsets = chr_bank_offsets(core);
        assert_eq!(chr_offsets[4], 5 * 4096);
        ppu_access.call(core, 0x1fef);
        let chr_offsets = chr_bank_offsets(core);
        assert_eq!(
            chr_offsets[4..8],
            [6 * 4096, 6 * 4096 + 1024, 6 * 4096 + 2048, 6 * 4096 + 3072]
        );
        mapper_write(core, 0xf000, 1);
        assert_eq!(mirror_slots(core), [0, 0, 1, 1]);
        assert_eq!(nes.cartridge().mirroring, Mirroring::Vertical);
    });
}
