/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::{
    CpuRamBus, CpuRegister, nes_copy_dma_page_parts, nes_prg_bank_byte, nes_prg_bank_slice,
};
use crate::nes::Machine;

fn nes_read_cpu(nes: &mut Machine, address: u16) -> u8 {
    let (cpu, mut bus) = nes.cpu_bus();
    super::nes_read_cpu(cpu, &mut bus, address)
}

fn nes_read_cpu_inner(nes: &mut Machine, address: u16) -> u8 {
    let (cpu, mut bus) = nes.cpu_bus();
    super::nes_read_cpu_inner(cpu, &mut bus, address)
}

fn nes_cpu_dma_read(nes: &mut Machine, address: u16) -> u8 {
    let pc = nes.cpu.pc;
    super::nes_cpu_dma_read(&mut nes.cart, pc, address)
}

fn nes_write_cpu(nes: &mut Machine, address: u16, data: u8) {
    let (cpu, mut bus) = nes.cpu_bus();
    super::nes_write_cpu(cpu, &mut bus, address, data)
}
use crate::{bus::BusHost, nes, nes_mapper, registers::CpuStatus};
use core::cell::RefCell;
use std::rc::Rc;
use std::vec::Vec;

struct MockBus {
    prg: Vec<u8>,
    ram: [u8; 8192],
    prg_reads: Vec<u32>,
    prg_prefetches: Vec<u32>,
    allow_prefetch: bool,
    clobber_failed_prefetch: bool,
    ram_reads: Vec<u16>,
    ram_writes: Vec<(u16, u8)>,
}

std::thread_local! {
    static ACTIVE_BUS: RefCell<Option<Rc<RefCell<MockBus>>>> = const { RefCell::new(None) };
}

fn active_bus() -> Rc<RefCell<MockBus>> {
    ACTIVE_BUS.with(|slot| Rc::clone(slot.borrow().as_ref().expect("CPU test bus installed")))
}

fn prg_read(_data: &mut (), offset: u32) -> u8 {
    let bus = active_bus();
    let mut bus = bus.borrow_mut();
    bus.prg_reads.push(offset);
    bus.prg[offset as usize]
}

fn prg_prefetch(_data: &mut (), offset: u32, out: &mut [u8; 16]) -> bool {
    let bus = active_bus();
    let mut bus = bus.borrow_mut();
    bus.prg_prefetches.push(offset);
    let start = offset as usize;
    let len = out.len();
    if !bus.allow_prefetch || start + len > bus.prg.len() {
        if bus.clobber_failed_prefetch {
            out[0] = 0xee;
        }
        return false;
    }
    out.copy_from_slice(&bus.prg[start..start + len]);
    true
}

fn ram_read(_data: &mut (), offset: u16) -> u8 {
    let bus = active_bus();
    let mut bus = bus.borrow_mut();
    bus.ram_reads.push(offset);
    bus.ram[offset as usize]
}

fn ram_write(_data: &mut (), offset: u16, value: u8) {
    let bus = active_bus();
    let mut bus = bus.borrow_mut();
    bus.ram_writes.push((offset, value));
    bus.ram[offset as usize] = value;
}

struct MockBusHost {
    prefetch: bool,
}
impl BusHost for MockBusHost {
    fn supports_prefetch(&self) -> bool {
        self.prefetch
    }
    fn prg_read(&self, offset: u32) -> u8 {
        prg_read(&mut (), offset)
    }
    fn ram_read(&self, offset: u16) -> u8 {
        ram_read(&mut (), offset)
    }
    fn ram_write(&self, offset: u16, value: u8) {
        ram_write(&mut (), offset, value)
    }
    fn prg_prefetch(&self, offset: u32, out: &mut [u8; 16]) -> bool {
        if self.prefetch {
            prg_prefetch(&mut (), offset, out)
        } else {
            false
        }
    }
    fn chr_read(&self, _: u32) -> u8 {
        panic!("CPU bus test unexpectedly read CHR")
    }
    fn chr_write(&self, _: u32, _: u8) {
        panic!("CPU bus test unexpectedly wrote CHR")
    }
}
static BUS_NO_PREFETCH: MockBusHost = MockBusHost { prefetch: false };
static BUS_PREFETCH: MockBusHost = MockBusHost { prefetch: true };

fn install_bus(nes: &mut nes::Machine<'_>, bus: &Rc<RefCell<MockBus>>, prefetch: bool) {
    ACTIVE_BUS.with(|slot| slot.replace(Some(Rc::clone(bus))));
    nes.cart.prefetch_enabled = prefetch;
    nes.cart.bus = crate::bus::BusCallbacks {
        host: if prefetch {
            &BUS_PREFETCH
        } else {
            &BUS_NO_PREFETCH
        },
        prg_base: 0,
        chr_base: 0,
    };
}

fn new_context() -> alloc::boxed::Box<nes::Machine<'static>> {
    crate::nes::Machine::boxed()
}

#[test]
fn zero_page_asl_keeps_disjoint_bus_order() {
    let mut nes = new_context();
    let bus = Rc::new(RefCell::new(crate::cpu_test_bus::FlatBus::new()));
    {
        let mut memory = bus.borrow_mut();
        memory.initialize(0x8000, 0x06); // ASL $zp
        memory.initialize(0x8001, 0x42);
        memory.initialize(0x0042, 0x81);
    }
    nes.cpu.pc = 0x8000;
    nes.cpu.cycles = 0;
    let _active = crate::cpu_test_bus::activate(&bus);
    // SAFETY: active flat bus handles every CPU-visible access.
    nes.run_cpu(1);
    drop(_active);

    let memory = bus.borrow();
    assert_eq!(
        memory.accesses,
        [
            crate::cpu_test_bus::BusAccess {
                address: 0x8000,
                data: 0x06,
                write: false,
            },
            crate::cpu_test_bus::BusAccess {
                address: 0x8001,
                data: 0x42,
                write: false,
            },
            crate::cpu_test_bus::BusAccess {
                address: 0x0042,
                data: 0x81,
                write: false,
            },
            crate::cpu_test_bus::BusAccess {
                address: 0x0042,
                data: 0x81,
                write: true,
            },
            crate::cpu_test_bus::BusAccess {
                address: 0x0042,
                data: 0x02,
                write: true,
            },
        ]
    );
    assert_eq!(memory.memory[0x42], 0x02);
    assert!(nes.cpu.status.contains(CpuStatus::CARRY));
    assert!(!nes.cpu.status.contains(CpuStatus::NEGATIVE));
    assert!(!nes.cpu.status.contains(CpuStatus::ZERO));
    drop(memory);
    drop(nes);
}

#[test]
fn zero_page_undocumented_rmw_helpers_keep_bus_order() {
    for (opcode, initial, expected) in [
        (0xc7, 0x05, 0x04), // DCP $zp
        (0x67, 0x03, 0x81), // RRA $zp, carry set
        (0xe7, 0xff, 0x00), // ISC $zp
        (0xe6, 0x7f, 0x80), // INC $zp
    ] {
        let mut nes = new_context();
        let bus = Rc::new(RefCell::new(crate::cpu_test_bus::FlatBus::new()));
        {
            let mut memory = bus.borrow_mut();
            memory.initialize(0x8000, opcode);
            memory.initialize(0x8001, 0x42);
            memory.initialize(0x0042, initial);
        }
        nes.cpu.pc = 0x8000;
        nes.cpu.cycles = 0;
        nes.cpu.a = if opcode == 0xc7 { 0x04 } else { 0x01 };
        nes.cpu.status = CpuStatus::from_bits(if opcode == 0x67 {
            CpuStatus::CARRY
        } else {
            CpuStatus::UNUSED
        });
        let _active = crate::cpu_test_bus::activate(&bus);
        // SAFETY: active flat bus handles every CPU-visible access.
        nes.run_cpu(1);
        drop(_active);

        let memory = bus.borrow();
        assert_eq!(memory.memory[0x42], expected, "opcode {opcode:#04x}");
        assert_eq!(
            memory.accesses,
            [
                crate::cpu_test_bus::BusAccess {
                    address: 0x8000,
                    data: opcode,
                    write: false
                },
                crate::cpu_test_bus::BusAccess {
                    address: 0x8001,
                    data: 0x42,
                    write: false
                },
                crate::cpu_test_bus::BusAccess {
                    address: 0x0042,
                    data: initial,
                    write: false
                },
                crate::cpu_test_bus::BusAccess {
                    address: 0x0042,
                    data: initial,
                    write: true
                },
                crate::cpu_test_bus::BusAccess {
                    address: 0x0042,
                    data: expected,
                    write: true
                },
            ],
            "opcode {opcode:#04x}"
        );
        drop(memory);
        drop(nes);
    }
}

#[test]
fn zero_page_indexed_loads_and_stores_wrap_through_disjoint_ram_bus() {
    for (opcode, index_register, index, value, expected_write) in [
        (0xb5, CpuRegister::X, 3, 0x80, false), // LDA $fe,X -> $01
        (0xb6, CpuRegister::Y, 2, 0x44, false), // LDX $ff,Y -> $01
        (0x96, CpuRegister::Y, 2, 0x55, true),  // STX $ff,Y -> $01
    ] {
        let mut nes = new_context();
        let bus = Rc::new(RefCell::new(crate::cpu_test_bus::FlatBus::new()));
        {
            let mut memory = bus.borrow_mut();
            memory.initialize(0x8000, opcode);
            memory.initialize(0x8001, if opcode == 0xb5 { 0xfe } else { 0xff });
            memory.initialize(0x0001, value);
        }
        nes.cpu.pc = 0x8000;
        nes.cpu.cycles = 0;
        nes.cpu.a = if expected_write { 0 } else { 0x11 };
        nes.cpu.x = if opcode == 0x96 { value } else { 0 };
        nes.cpu.y = 0;
        match index_register {
            CpuRegister::X => nes.cpu.x = index,
            CpuRegister::Y => nes.cpu.y = index,
            CpuRegister::Accumulator => unreachable!(),
        }
        // STX source differs from its Y index.
        if expected_write {
            nes.cpu.x = value;
        }
        let _active = crate::cpu_test_bus::activate(&bus);
        // SAFETY: active flat bus handles every CPU-visible access.
        nes.run_cpu(1);
        drop(_active);

        let mut expected = alloc::vec![
            crate::cpu_test_bus::BusAccess {
                address: 0x8000,
                data: opcode,
                write: false
            },
            crate::cpu_test_bus::BusAccess {
                address: 0x8001,
                data: if opcode == 0xb5 { 0xfe } else { 0xff },
                write: false
            },
        ];
        expected.push(crate::cpu_test_bus::BusAccess {
            address: 0x0001,
            data: value,
            write: expected_write,
        });
        assert_eq!(bus.borrow().accesses, expected, "opcode {opcode:#04x}");
        if opcode == 0xb5 {
            assert_eq!(nes.cpu.a, value);
            assert!(nes.cpu.status.contains(CpuStatus::NEGATIVE));
        } else if opcode == 0xb6 {
            assert_eq!(nes.cpu.x, value);
        }
        drop(nes);
    }
}

#[test]
fn nmi_state_push_uses_disjoint_order_and_wrapping_stack() {
    let mut cpu = crate::nes::Machine::boxed();
    cpu.cpu.sp = 0;
    cpu.cpu.pc = 0x8123;
    cpu.cpu.status = CpuStatus::from_bits(CpuStatus::BREAK | CpuStatus::CARRY);
    let bus = Rc::new(RefCell::new(crate::cpu_test_bus::FlatBus::new()));
    let _active = crate::cpu_test_bus::activate(&bus);
    let state = &mut cpu.cpu;
    let mut memory = CpuRamBus {
        ram: &mut cpu.cpu_ram,
    };
    super::nes_push_nmi_state(&mut state.sp, state.pc, &mut state.status, &mut memory);
    drop(_active);

    let memory = bus.borrow();
    assert_eq!(
        memory.accesses,
        [
            crate::cpu_test_bus::BusAccess {
                address: 0x0100,
                data: 0x81,
                write: true,
            },
            crate::cpu_test_bus::BusAccess {
                address: 0x01ff,
                data: 0x23,
                write: true,
            },
            crate::cpu_test_bus::BusAccess {
                address: 0x01fe,
                data: 0x21,
                write: true,
            },
        ]
    );
    assert_eq!(cpu.cpu.sp, 0xfd);
    assert!(cpu.cpu.status.contains(CpuStatus::UNUSED));
    assert!(!cpu.cpu.status.contains(CpuStatus::BREAK));
    assert!(cpu.cpu.status.contains(CpuStatus::INTERRUPT_DISABLE));
    assert!(cpu.cpu.status.contains(CpuStatus::CARRY));
    drop(memory);
    drop(cpu);
}

#[test]
fn prg_bank_accessors_validate_bank_and_page_ranges() {
    let mut nes = new_context();
    assert!(nes_prg_bank_slice(&nes, 0).is_none());
    assert!(nes_prg_bank_slice(&nes, 4).is_none());
    assert_eq!(nes_prg_bank_byte(&nes, 0, 0), None);

    nes.cart.prg_banks[0] = crate::nes::PrgBank::Rom(0);
    assert!(nes_prg_bank_slice(&nes, 0).is_none());

    #[cfg(feature = "mapper-all")]
    {
        nes.cart.mapper.state.select(31);
        if let crate::mapper_state::MapperState::Mapper31(mapper) = &mut nes.cart.mapper.state {
            mapper.prg_buf[3 * 0x2000..].fill(0x5a);
        }
        nes.cart.prg_banks[3] = crate::nes::PrgBank::Mapper31(3);
        let bank = nes_prg_bank_slice(&nes, 3).expect("last Mapper 31 bank");
        assert_eq!(bank.len(), 0x2000);
        assert_eq!(bank[0], 0x5a);
        assert_eq!(nes_prg_bank_byte(&nes, 3, 0x1fff), Some(0x5a));
        assert_eq!(nes_prg_bank_byte(&nes, 3, 0x2000), None);

        nes.cart.prg_banks[3] = crate::nes::PrgBank::Mapper31(4);
        assert!(nes_prg_bank_slice(&nes, 3).is_none());
    }

    drop(nes);
}

fn prefetch_bus(allow_prefetch: bool) -> Rc<RefCell<MockBus>> {
    Rc::new(RefCell::new(MockBus {
        prg: (0..8 * 8192)
            .map(|offset| (offset / 8192 + 0x10) as u8)
            .collect(),
        ram: [0; 8192],
        prg_reads: Vec::new(),
        prg_prefetches: Vec::new(),
        allow_prefetch,
        clobber_failed_prefetch: false,
        ram_reads: Vec::new(),
        ram_writes: Vec::new(),
    }))
}

#[test]
fn host_prg_banking_and_dma_use_normalized_offsets() {
    let bus = Rc::new(RefCell::new(MockBus {
        prg: (0..8 * 8192)
            .map(|offset| (offset / 8192 + 0x10) as u8)
            .collect(),
        ram: [0; 8192],
        prg_reads: Vec::new(),
        prg_prefetches: Vec::new(),
        allow_prefetch: true,
        clobber_failed_prefetch: false,
        ram_reads: Vec::new(),
        ram_writes: Vec::new(),
    }));
    let mut nes = new_context();
    nes.cart.rom.prg_rom_size = 4;
    install_bus(&mut nes, &bus, false);

    nes_mapper::nes_load_prgrom_8k(0, 1, &mut nes);
    assert!(matches!(
        nes.cart.prg_banks[0],
        crate::nes::PrgBank::Unmapped
    ));
    assert_eq!(nes.cart.prg_offsets[0], 8192);
    assert_eq!(nes_read_cpu_inner(&mut nes, 0x8000), 0x11);

    nes_mapper::nes_load_prgrom_8k(0, 2, &mut nes);
    assert_eq!(nes.cart.prg_offsets[0], 16384);
    assert_eq!(nes_read_cpu_inner(&mut nes, 0x8000), 0x12);
    assert_eq!(bus.borrow().prg_reads, [8192, 16384]);

    assert_eq!(nes_cpu_dma_read(&mut nes, 0x8005), 0x12);
    assert_eq!(*bus.borrow().prg_reads.last().unwrap(), 16389);

    nes.cpu.cycles = 0;
    nes_write_cpu(&mut nes, 0x4014, 0x80);
    assert_eq!(nes.cpu.cycles, 513);
    for index in 0..256 {
        assert_eq!(nes.ppu.oam.read(index as u8), 0x12);
    }

    for (index, byte) in bus.borrow_mut().ram.iter_mut().enumerate() {
        *byte = index as u8;
    }
    nes_write_cpu(&mut nes, 0x4014, 0x60);
    assert_eq!(nes.cpu.cycles, 1027);
    for index in 0..256 {
        assert_eq!(nes.ppu.oam.read(index as u8), index as u8);
    }
    assert_eq!(bus.borrow().prg_reads.len(), 2 + 1 + 256);
    assert_eq!(bus.borrow().ram_reads.len(), 256);
    drop(nes);
}

#[test]
fn direct_ram_dma_copy_wraps_at_oam_address() {
    let context = new_context();
    let mut cpu_ram = [0; 2048];
    for (index, byte) in cpu_ram[0x300..0x400].iter_mut().enumerate() {
        *byte = index as u8;
    }
    let mut oam = crate::registers::Oam::default();
    assert!(nes_copy_dma_page_parts(&cpu_ram, &mut oam, 0xfe, 3,));
    for index in 0_usize..256 {
        assert_eq!(oam.read(index as u8), (index.wrapping_add(2)) as u8);
    }
    drop(context);
}

#[test]
fn reset_refreshes_cached_host_prefetch_capability() {
    let bus = prefetch_bus(true);
    let mut nes = new_context();
    install_bus(&mut nes, &bus, true);
    nes.cart.prefetch_enabled = false;
    nes.reset_cpu();
    assert!(nes.cart.prefetch_enabled);
    install_bus(&mut nes, &bus, false);
    nes.cart.prefetch_enabled = true;
    nes.reset_cpu();
    assert!(!nes.cart.prefetch_enabled);
    drop(nes);
}

#[test]
fn inline_ram_reads_keep_mirrors_and_vector_bus_override() {
    let mut nes = new_context();
    nes.cpu_ram[7] = 0x42;
    nes.cart.fetch_bytes[7] = 0xff;
    for address in [7, 0x807, 0x1007, 0x1807] {
        assert_eq!(nes_read_cpu(&mut nes, address), 0x42);
    }
    let flat = Rc::new(RefCell::new(crate::cpu_test_bus::FlatBus::new()));
    flat.borrow_mut().initialize(7, 0x93);
    {
        let _guard = crate::cpu_test_bus::activate(&flat);
        assert_eq!(nes_read_cpu(&mut nes, 7), 0x93);
        assert_eq!(flat.borrow().accesses.len(), 1);
    }
    drop(nes);
}

#[test]
fn prg_prefetch_hit_skips_callback_and_rom_data_read_keeps_line() {
    let bus = prefetch_bus(true);
    let mut nes = new_context();
    nes.cart.rom.prg_rom_size = 4;
    install_bus(&mut nes, &bus, true);
    nes_mapper::nes_load_prgrom_8k(0, 1, &mut nes);

    nes.cpu.pc = 0x8001;
    assert_eq!(nes_read_cpu(&mut nes, 0x8000), 0x11);
    assert_eq!(nes.cart.fetch_base, 0x8000);
    assert_eq!(bus.borrow().prg_prefetches, [8192]);
    assert!(bus.borrow().prg_reads.is_empty());

    nes.cpu.pc = 0x8002;
    assert_eq!(nes_read_cpu(&mut nes, 0x8001), 0x11);
    assert_eq!(bus.borrow().prg_prefetches, [8192]);
    assert!(bus.borrow().prg_reads.is_empty());

    nes.cpu.pc = 0x9000;
    assert_eq!(nes_read_cpu(&mut nes, 0x9000), 0x11);
    assert_eq!(bus.borrow().prg_reads, [12288]);
    assert_eq!(bus.borrow().prg_prefetches, [8192]);
    assert_eq!(nes.cart.fetch_base, 0x8000);

    nes.cpu.pc = 0x8003;
    assert_eq!(nes_read_cpu(&mut nes, 0x8002), 0x11);
    assert_eq!(bus.borrow().prg_prefetches, [8192]);
    assert!(bus.borrow().prg_reads.len() == 1);
    drop(nes);
}

#[test]
fn prg_prefetch_fallback_retries_and_bank_remap_invalidates() {
    let bus = prefetch_bus(false);
    let mut nes = new_context();
    nes.cart.rom.prg_rom_size = 4;
    install_bus(&mut nes, &bus, true);
    nes_mapper::nes_load_prgrom_8k(0, 1, &mut nes);

    nes.cpu.pc = 0x8001;
    assert_eq!(nes_read_cpu(&mut nes, 0x8000), 0x11);
    assert_eq!(nes.cart.fetch_base, 0);
    assert_eq!(bus.borrow().prg_prefetches, [8192]);
    assert_eq!(bus.borrow().prg_reads, [8192]);

    bus.borrow_mut().allow_prefetch = true;
    nes.cpu.pc = 0x8001;
    assert_eq!(nes_read_cpu(&mut nes, 0x8000), 0x11);
    assert_eq!(nes.cart.fetch_base, 0x8000);
    assert_eq!(bus.borrow().prg_prefetches, [8192, 8192]);
    assert_eq!(bus.borrow().prg_reads, [8192]);

    nes_mapper::nes_load_prgrom_8k(0, 1, &mut nes);
    assert_eq!(nes.cart.fetch_base, 0x8000);
    nes.cpu.pc = 0x8002;
    assert_eq!(nes_read_cpu(&mut nes, 0x8001), 0x11);
    assert_eq!(bus.borrow().prg_prefetches, [8192, 8192]);

    nes_mapper::nes_load_prgrom_8k(0, 2, &mut nes);
    assert_eq!(nes.cart.fetch_base, 0);
    nes.cpu.pc = 0x8001;
    assert_eq!(nes_read_cpu(&mut nes, 0x8000), 0x12);
    assert_eq!(bus.borrow().prg_prefetches, [8192, 8192, 16384]);
    drop(nes);
}

#[test]
fn failed_prefetch_cannot_keep_stale_valid_tag_after_partial_copy() {
    let bus = prefetch_bus(true);
    let mut nes = new_context();
    nes.cart.rom.prg_rom_size = 4;
    install_bus(&mut nes, &bus, true);
    nes_mapper::nes_load_prgrom_8k(0, 1, &mut nes);

    nes.cpu.pc = 0x8001;
    assert_eq!(nes_read_cpu(&mut nes, 0x8000), 0x11);
    assert_eq!(nes.cart.fetch_base, 0x8000);

    bus.borrow_mut().allow_prefetch = false;
    bus.borrow_mut().clobber_failed_prefetch = true;
    nes.cpu.pc = 0x8011;
    assert_eq!(nes_read_cpu(&mut nes, 0x8010), 0x11);
    assert_eq!(nes.cart.fetch_base, 0);
    assert_eq!(bus.borrow().prg_reads, [8192 + 0x10]);

    nes.cpu.pc = 0x9000;
    assert_eq!(nes_read_cpu(&mut nes, 0x8000), 0x11);
    assert_eq!(bus.borrow().prg_reads, [8192 + 0x10, 8192]);
    drop(nes);
}

#[test]
fn prg_prefetch_handles_sector_edge_and_writable_ram_without_cache() {
    let bus = prefetch_bus(true);
    let mut nes = new_context();
    nes.cart.rom.prg_rom_size = 4;
    install_bus(&mut nes, &bus, true);
    nes_mapper::nes_load_prgrom_8k(0, 1, &mut nes);

    nes.cpu.pc = 0x81f1;
    assert_eq!(nes_read_cpu(&mut nes, 0x81f0), 0x11);
    assert_eq!(bus.borrow().prg_prefetches, [8192 + 0x1f0]);
    nes.cpu.pc = 0x8200;
    assert_eq!(nes_read_cpu(&mut nes, 0x81ff), 0x11);
    assert_eq!(bus.borrow().prg_prefetches.len(), 1);
    nes.cpu.pc = 0x8201;
    assert_eq!(nes_read_cpu(&mut nes, 0x8200), 0x11);
    assert_eq!(bus.borrow().prg_prefetches, [8192 + 0x1f0, 8192 + 0x200]);

    nes_write_cpu(&mut nes, 0x6000, 0xa6);
    assert_eq!(nes_read_cpu(&mut nes, 0x6000), 0xa6);
    assert_eq!(bus.borrow().ram_reads, [0]);
    assert_eq!(bus.borrow().ram_writes, [(0, 0xa6)]);
    assert_eq!(bus.borrow().prg_prefetches.len(), 2);
    assert!(bus.borrow().prg_reads.is_empty());
    drop(nes);
}

#[cfg(any(feature = "mapper-all", feature = "mapper1"))]
#[test]
fn host_sram_callbacks_follow_mmc1_write_protection() {
    let bus = Rc::new(RefCell::new(MockBus {
        prg: vec![0; 8 * 8192],
        ram: [0x5a; 8192],
        prg_reads: Vec::new(),
        prg_prefetches: Vec::new(),
        allow_prefetch: true,
        clobber_failed_prefetch: false,
        ram_reads: Vec::new(),
        ram_writes: Vec::new(),
    }));
    let mut nes = new_context();
    nes.cart.rom.mapper_number = 1;
    nes.cart.mapper.state.select(1);
    if let crate::mapper_state::MapperState::Mapper1(mapper) = &mut nes.cart.mapper.state {
        mapper.prg_bank = 0x10;
    }
    install_bus(&mut nes, &bus, false);

    assert_eq!(nes_read_cpu(&mut nes, 0x6000), 0);
    nes_write_cpu(&mut nes, 0x6000, 0x33);
    assert!(bus.borrow().ram_reads.is_empty());
    assert!(bus.borrow().ram_writes.is_empty());

    if let crate::mapper_state::MapperState::Mapper1(mapper) = &mut nes.cart.mapper.state {
        mapper.prg_bank = 0;
    }
    assert_eq!(nes_read_cpu(&mut nes, 0x6000), 0x5a);
    nes_write_cpu(&mut nes, 0x6001, 0x33);
    assert_eq!(bus.borrow().ram_writes, [(1, 0x33)]);
    assert_eq!(bus.borrow().ram[1], 0x33);
    assert_eq!(nes.cart.rom.sram_dirty, 1);
    drop(nes);
}
