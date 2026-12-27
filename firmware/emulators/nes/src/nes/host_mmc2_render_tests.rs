/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::{Machine, nes_background_line};
use crate::{bus::BusHost, nes_mapper, nes_ppu};
use core::cell::RefCell;
use std::rc::Rc;

struct MockChr {
    bytes: Vec<u8>,
    reads: Vec<u32>,
}

std::thread_local! {
    static ACTIVE_CHR: RefCell<Option<Rc<RefCell<MockChr>>>> = const { RefCell::new(None) };
}

fn chr_read(_data: &mut (), offset: u32) -> u8 {
    let chr = ACTIVE_CHR
        .with(|active| Rc::clone(active.borrow().as_ref().expect("CHR bus installed")));
    let mut chr = chr.borrow_mut();
    chr.reads.push(offset);
    chr.bytes[offset as usize]
}
fn chr_write(_data: &mut (), _offset: u32, _value: u8) {
    panic!("unexpected CHR write")
}
fn unused_prg_read(_data: &mut (), _offset: u32) -> u8 {
    panic!("unexpected PRG read")
}
fn unused_ram_read(_data: &mut (), _offset: u16) -> u8 {
    panic!("unexpected RAM read")
}
fn unused_ram_write(_data: &mut (), _offset: u16, _value: u8) {
    panic!("unexpected RAM write")
}
struct Mmc2BusHost;
impl BusHost for Mmc2BusHost {
    fn prg_read(&self, offset: u32) -> u8 {
        unused_prg_read(&mut (), offset)
    }
    fn ram_read(&self, offset: u16) -> u8 {
        unused_ram_read(&mut (), offset)
    }
    fn ram_write(&self, offset: u16, value: u8) {
        unused_ram_write(&mut (), offset, value)
    }
    fn chr_read(&self, offset: u32) -> u8 {
        chr_read(&mut (), offset)
    }
    fn chr_write(&self, offset: u32, value: u8) {
        chr_write(&mut (), offset, value)
    }
}
static BUS: Mmc2BusHost = Mmc2BusHost;

#[test]
fn mmc2_reads_fd_from_old_bank_and_fe_from_latched_bank() {
    let mut context = Machine::boxed();
    let chr = Rc::new(RefCell::new(MockChr {
        bytes: (0..32768)
            .map(|offset| 0x10 + (offset / 4096) as u8)
            .collect(),
        reads: Vec::new(),
    }));
    ACTIVE_CHR.with(|active| active.replace(Some(Rc::clone(&chr))));
    context.cart.bus.host = &BUS;
    context.cart.rom.chr_rom_size = 4;
    nes_mapper::nes_load_chrrom_4k(0, 1, &mut context);
    nes_mapper::nes_load_chrrom_4k(1, 2, &mut context);
    context.ppu.banks.pattern.fill(crate::nes::PpuPatternBank::Delegated);
    nes_ppu::nes_ppu_init(&mut context.ppu, &context.cart.rom);
    context.ppu.ppu_vram[0][0] = 0xfd;
    context.ppu.ppu_vram[0][1] = 0xfe;

    context.cart.rom.mapper_number = 9;
    assert_eq!(context.load_mapper(), 0);
    nes_mapper::nes_load_chrrom_4k(0, 1, &mut context);
    nes_mapper::nes_load_chrrom_4k(1, 2, &mut context);
    context.cart.mapper.state =
        crate::mapper_state::MapperState::Mapper9(crate::nes_mapper::nes_mapper9::Mapper9 {
            prg: 0,
            creg: [0, 1, 2, 3],
            latch0: 1,
            latch1: 1,
        });

    let mut line = [0u8; 256];
    let mut job = crate::output::LineJob::default();
    let (ppu, mut bus) = context.ppu_bus();
    nes_background_line::<true>(ppu, &mut bus, 0, &mut line, &raw mut job);

    assert_eq!(&chr.borrow().reads[..4], &[8144, 8152, 4064, 4072]);
    assert_eq!(chr.borrow().bytes[8144], 0x11);
    assert_eq!(chr.borrow().bytes[4064], 0x10);
    assert_eq!(job.background[0].lo, 0x11);
    assert_eq!(job.background[0].hi, 0x11);
    assert_eq!(job.background[1].lo, 0x10);
    assert_eq!(job.background[1].hi, 0x10);

    drop(context);
}
