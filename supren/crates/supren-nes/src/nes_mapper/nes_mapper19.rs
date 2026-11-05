/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use crate::mapper_view::{MapperHooks, MapperView};
use crate::nes::Machine;

#[derive(Copy, Clone)]
#[repr(C)]
pub struct Mapper19 {
    pub prg: [u8; 3],
    pub chr: [u8; 8],
    pub nta: [u8; 4],
    pub chr_ram_enable: u8,
    pub sound_addr: u8,
    pub iram: [u8; 128],
    pub irq_enable: u8,
    pub irq_counter: u16,
}
pub const SRAM_SIZE: i32 = 0x2000_i32;
pub const NES_APU_EXP_N163: i32 = 3_i32;
pub const NES_OK: i32 = 0_i32;
impl Mapper19 {
    fn update_prg(&self, v: &mut MapperView<'_>) {
        let prg_count = v.rom.prg_rom_size.wrapping_mul(2) as u8;
        v.load_prgrom_8k(0_u8, u16::from(self.prg[0] % prg_count));
        v.load_prgrom_8k(1_u8, u16::from(self.prg[1] % prg_count));
        v.load_prgrom_8k(2_u8, u16::from(self.prg[2] % prg_count));
        v.load_prgrom_8k(3_u8, u16::from(prg_count.wrapping_sub(1)));
    }
    fn load_chr_bank(&self, v: &mut MapperView<'_>, slot: u8, bank: u8) {
        let chr_count: u16 = v.rom.chr_rom_size.wrapping_mul(8);
        if bank >= 0xe0
            && (self.chr_ram_enable >> (slot >> 2)) & 1 == 0
            && (chr_count == 0 || u16::from(bank) >= chr_count)
        {
            v.chr_offsets[slot as usize] = u32::from(bank & 1) * 1024;
            v.ppu.banks.pattern[slot as usize] = crate::nes::PpuPatternBank::Delegated;
        } else if chr_count > 0 {
            v.load_chrrom_1k(slot, u16::from(bank) % chr_count);
        }
    }
    fn update_chr(&self, v: &mut MapperView<'_>) {
        let mut i: u8 = 0_u8;
        while i < 8 {
            self.load_chr_bank(v, i, self.chr[i as usize]);
            i = i.wrapping_add(1);
        }
    }
    fn load_nt_bank(&self, v: &mut MapperView<'_>, slot: u8, bank: u8) {
        if bank >= 0xe0 || v.rom.chr_rom_size == 0 {
            v.ppu.banks.nametable[slot as usize] = crate::nes::PpuNameBank::Vram(bank & 1);
        } else {
            let chr_count: u16 = v.rom.chr_rom_size.wrapping_mul(8);
            let offset = u32::from(u16::from(bank) % chr_count) * 1024;
            v.ppu.banks.nametable[slot as usize] = crate::nes::PpuNameBank::ChrRom(offset);
        }
    }
    fn update_nt(&self, v: &mut MapperView<'_>) {
        let mut i: u8 = 0_u8;
        while i < 4 {
            self.load_nt_bank(v, i, self.nta[i as usize]);
            i = i.wrapping_add(1);
        }
    }
}
impl MapperHooks for Mapper19 {
    fn init(&mut self, v: &mut MapperView<'_>) {
        let m = &mut *self;
        *m = Mapper19 {
            prg: [0; 3],
            chr: [0; 8],
            nta: [0; 4],
            chr_ram_enable: 0,
            sound_addr: 0,
            iram: [0; 128],
            irq_enable: 0,
            irq_counter: 0,
        };
        m.prg[0_usize] = 0_u8;
        m.prg[1_usize] = 1_u8;
        m.prg[2_usize] = 2_u8;
        let mut i = 0_u8;
        while i < 8 {
            m.chr[usize::from(i)] = i;
            i += 1;
        }
        if v.rom.mirroring_type != 0 {
            m.nta[0_usize] = 0xe0_u8;
            m.nta[1_usize] = 0xe1_u8;
            m.nta[2_usize] = 0xe0_u8;
            m.nta[3_usize] = 0xe1_u8;
        } else {
            m.nta[0_usize] = 0xe0_u8;
            m.nta[1_usize] = 0xe0_u8;
            m.nta[2_usize] = 0xe1_u8;
            m.nta[3_usize] = 0xe1_u8;
        }
        self.update_prg(v);
        self.update_chr(v);
        self.update_nt(v);
    }

    fn write(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        let reg = address & 0xf800;
        v.expansion_write(address, data);
        if (0x8000..=0xb800).contains(&reg) {
            let slot = ((reg - 0x8000) >> 11) as u8;
            self.chr[slot as usize] = data;
            self.load_chr_bank(v, slot, data);
            return;
        }
        let m = &mut *self;
        match reg {
            49152 | 51200 | 53248 | 55296 => {
                let slot_0 = ((reg - 0xc000) >> 11) as u8;
                m.nta[slot_0 as usize] = data;
                self.load_nt_bank(v, slot_0, data);
            }
            57344 => {
                m.prg[0_usize] = data & 0x3f;
                self.update_prg(v);
            }
            59392 => {
                m.prg[1_usize] = data & 0x3f;
                m.chr_ram_enable = data >> 6;
                self.update_prg(v);
                self.update_chr(v);
            }
            61440 => {
                m.prg[2_usize] = data & 0x3f;
                self.update_prg(v);
            }
            63488 => {
                m.sound_addr = data;
            }
            _ => {}
        };
    }

    fn apu(&mut self, v: &mut MapperView<'_>, address: u16, data: u8) {
        v.expansion_write(address, data);
        match address & 0xf800 {
            18432 => {
                let m = &mut *self;
                m.iram[usize::from(m.sound_addr & 0x7f)] = data;
                if m.sound_addr & 0x80 != 0 {
                    m.sound_addr = m.sound_addr & 0x80 | m.sound_addr.wrapping_add(1) & 0x7f;
                }
            }
            20480 => {
                let m = &mut *self;
                m.irq_counter = (m.irq_counter & 0x7f00) | u16::from(data);
                v.cpu.irq_pending = 0_u8;
            }
            22528 => {
                let m = &mut *self;
                m.irq_counter = (m.irq_counter & 0x00ff) | (u16::from(data & 0x7f) << 8);
                m.irq_enable = data & 0x80;
                v.cpu.irq_pending = 0_u8;
            }
            _ => {}
        };
    }

    fn read_apu(&mut self, _v: &mut MapperView<'_>, address: u16) -> u8 {
        let m = &mut *self;
        match address & 0xf800 {
            18432 => {
                let data: u8 = m.iram[usize::from(m.sound_addr & 0x7f)];
                if m.sound_addr & 0x80 != 0 {
                    m.sound_addr = m.sound_addr & 0x80 | m.sound_addr.wrapping_add(1) & 0x7f;
                }
                data
            }
            20480 => m.irq_counter as u8,
            22528 => (m.irq_counter >> 8) as u8 | m.irq_enable,
            _ => 0_u8,
        }
    }

    fn cpu_clock(&mut self, v: &mut MapperView<'_>, cycles: u16) {
        if self.irq_enable == 0 {
            return;
        }
        if 0x7fff_u16 - (self.irq_counter & 0x7fff) <= cycles {
            let m = &mut *self;
            m.irq_counter = 0x7fff_u16;
            m.irq_enable = 0_u8;
            v.irq();
        } else {
            self.irq_counter = self.irq_counter.wrapping_add(cycles) & 0x7fff;
        };
    }

    fn state_reapply(&mut self, v: &mut MapperView<'_>) {
        self.update_prg(v);
        self.update_chr(v);
        self.update_nt(v);
    }
}
pub fn nes_mapper19_init(nes: &mut Machine) -> i32 {
    nes.mapper.mapper_init = Some(crate::hooks::InitHook::Typed);
    nes.mapper.mapper_write = Some(crate::hooks::WriteHook::Typed);
    nes.mapper.mapper_apu = Some(crate::hooks::ApuHook::Typed);
    nes.mapper.mapper_read_apu = Some(crate::hooks::ReadApuHook::Typed);
    nes.mapper.mapper_cpu_clock = Some(crate::hooks::CpuClockHook::Typed);
    nes.mapper.mapper_state_reapply = Some(crate::hooks::StateReapplyHook::Typed);
    nes.mapper.mapper_audio = NES_APU_EXP_N163 as u8;
    NES_OK
}
