/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

#[cfg_attr(
    target_os = "none",
    unsafe(link_section = ".nes_ramfunc.cpu.nes_opcode")
)]
pub(crate) fn nes_opcode(cpu: &mut Cpu, bus: &mut CpuBus, ticks: u16) {
    while ticks > cpu.cycles {
        let cpu_cycles_before: u16 = cpu.cycles;
        let mut prev_i = cpu.status.contains(CpuStatus::INTERRUPT_DISABLE);
        let fresh0 = cpu.pc;
        cpu.pc = cpu.pc.wrapping_add(1);
        cpu.opcode = nes_read_cpu(cpu, bus, fresh0);
        bus.cart.write_burst = 0_u8;
        match cpu.opcode {
            0 => {
                nes_brk(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            1 => {
                let address = nes_izx(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Ora);
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            3 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            4 => {
                nes_nop(nes_zp(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            5 => {
                let address = nes_zp(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_logic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    LogicOperation::Ora,
                );
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            6 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Asl,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            7 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.a,
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Asl,
                        LogicOperation::Ora,
                    )
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            8 => {
                nes_php(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            9 => {
                let address = nes_imm(&mut cpu.pc);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Ora);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            10 => {
                nes_shift_register(&mut cpu.a, &mut cpu.status, ShiftOperation::Asl);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            11 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_anc_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            12 => {
                nes_nop(nes_abs(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            13 => {
                let address = nes_abs(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Ora);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            14 => {
                {
                    let address = nes_abs(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Asl);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            15 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            16 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = !cpu.status.contains(CpuStatus::NEGATIVE);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            17 => {
                let address = nes_izy(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Ora);
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            19 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            20 => {
                nes_nop(nes_zpx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            21 => {
                let address = nes_zpx(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_logic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    LogicOperation::Ora,
                );
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            22 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Asl,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            23 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.a,
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Asl,
                        LogicOperation::Ora,
                    )
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            24 => {
                nes_set_flag(&mut cpu.status, CpuStatus::CARRY, false);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            25 => {
                let address = nes_aby(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Ora);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            26 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            27 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            28 => {
                nes_nop(nes_abx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            29 => {
                let address = nes_abx(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Ora);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            30 => {
                {
                    let address = nes_abx2(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Asl);
                }
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            31 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    let arg1 = ShiftOperation::Asl;
                    let arg2 = LogicOperation::Ora;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            32 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_jsr(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            33 => {
                let address = nes_izx(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::And);
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            35 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            36 => {
                {
                    let arg0 = nes_zp(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_bit_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            37 => {
                let address = nes_zp(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_logic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    LogicOperation::And,
                );
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            38 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Rol,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            39 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.a,
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Rol,
                        LogicOperation::And,
                    )
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            40 => {
                nes_plp(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            41 => {
                let address = nes_imm(&mut cpu.pc);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::And);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            42 => {
                nes_shift_register(&mut cpu.a, &mut cpu.status, ShiftOperation::Rol);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            43 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_anc_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            44 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_bit_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            45 => {
                let address = nes_abs(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::And);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            46 => {
                {
                    let address = nes_abs(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Rol);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            47 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            48 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = cpu.status.contains(CpuStatus::NEGATIVE);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            49 => {
                let address = nes_izy(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::And);
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            51 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            52 => {
                nes_nop(nes_zpx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            53 => {
                let address = nes_zpx(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_logic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    LogicOperation::And,
                );
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            54 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Rol,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            55 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.a,
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Rol,
                        LogicOperation::And,
                    )
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            56 => {
                nes_set_flag(&mut cpu.status, CpuStatus::CARRY, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            57 => {
                let address = nes_aby(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::And);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            58 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            59 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            60 => {
                nes_nop(nes_abx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            61 => {
                let address = nes_abx(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::And);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            62 => {
                {
                    let address = nes_abx2(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Rol);
                }
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            63 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    let arg1 = ShiftOperation::Rol;
                    let arg2 = LogicOperation::And;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            64 => {
                nes_rti(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            65 => {
                let address = nes_izx(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Eor);
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            67 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            68 => {
                nes_nop(nes_zp(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            69 => {
                let address = nes_zp(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_logic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    LogicOperation::Eor,
                );
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            70 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Lsr,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            71 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.a,
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Lsr,
                        LogicOperation::Eor,
                    )
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            72 => {
                nes_pha(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            73 => {
                let address = nes_imm(&mut cpu.pc);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Eor);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            74 => {
                nes_shift_register(&mut cpu.a, &mut cpu.status, ShiftOperation::Lsr);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            75 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_alr_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            76 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_jmp(cpu, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            77 => {
                let address = nes_abs(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Eor);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            78 => {
                {
                    let address = nes_abs(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Lsr);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            79 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            80 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = !cpu.status.contains(CpuStatus::OVERFLOW);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            81 => {
                let address = nes_izy(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Eor);
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            83 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            84 => {
                nes_nop(nes_zpx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            85 => {
                let address = nes_zpx(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_logic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    LogicOperation::Eor,
                );
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            86 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Lsr,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            87 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_shift_logic_zero_page(
                        &mut cpu.a,
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Lsr,
                        LogicOperation::Eor,
                    )
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            88 => {
                nes_set_flag(&mut cpu.status, CpuStatus::INTERRUPT_DISABLE, false);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            89 => {
                let address = nes_aby(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Eor);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            90 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            91 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            92 => {
                nes_nop(nes_abx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            93 => {
                let address = nes_abx(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_logic_value(&mut cpu.a, &mut cpu.status, value, LogicOperation::Eor);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            94 => {
                {
                    let address = nes_abx2(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Lsr);
                }
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            95 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    let arg1 = ShiftOperation::Lsr;
                    let arg2 = LogicOperation::Eor;
                    nes_rmw_shift_logic(cpu, bus, arg0, arg1, arg2)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            96 => {
                nes_rts(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            97 => {
                {
                    let address = nes_izx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            99 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    nes_rmw_rra(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            100 => {
                nes_nop(nes_zp(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            101 => {
                let address = nes_zp(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_arithmetic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    ArithmeticOperation::Adc,
                );
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            102 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Ror,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            103 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_rra_zero_page(&mut cpu.a, &mut cpu.status, &mut ram_bus, address)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            104 => {
                nes_pla(cpu, bus, 0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            105 => {
                let address = nes_imm(&mut cpu.pc);
                let value = nes_read_cpu(cpu, bus, address);
                nes_arithmetic_value(&mut cpu.a, &mut cpu.status, value, ArithmeticOperation::Adc);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            106 => {
                nes_shift_register(&mut cpu.a, &mut cpu.status, ShiftOperation::Ror);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            107 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_arr_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            108 => {
                {
                    let arg0 = nes_ind(cpu, bus);
                    nes_jmp(cpu, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            109 => {
                let address = nes_abs(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_arithmetic_value(&mut cpu.a, &mut cpu.status, value, ArithmeticOperation::Adc);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            110 => {
                {
                    let address = nes_abs(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Ror);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            111 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_rmw_rra(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            112 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = cpu.status.contains(CpuStatus::OVERFLOW);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            113 => {
                {
                    let address = nes_izy(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            115 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    nes_rmw_rra(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            116 => {
                nes_nop(nes_zpx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            117 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            118 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_shift_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        ShiftOperation::Ror,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            119 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_rra_zero_page(&mut cpu.a, &mut cpu.status, &mut ram_bus, address)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            120 => {
                nes_set_flag(&mut cpu.status, CpuStatus::INTERRUPT_DISABLE, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            121 => {
                {
                    let address = nes_aby(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            122 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            123 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    nes_rmw_rra(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            124 => {
                nes_nop(nes_abx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            125 => {
                {
                    let address = nes_abx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Adc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            126 => {
                {
                    let address = nes_abx2(cpu, bus);
                    nes_shift_memory(cpu, bus, address, ShiftOperation::Ror);
                }
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            127 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    nes_rmw_rra(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            128 => {
                nes_nop(nes_imm(&mut cpu.pc));
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            129 => {
                {
                    let address = nes_izx(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Accumulator);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            130 => {
                nes_nop(nes_imm(&mut cpu.pc));
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            131 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    {
                        {
                            let value = nes_sax_value(cpu);
                            nes_write_cpu(cpu, bus, arg0, value)
                        }
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            132 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let value = nes_store_value(cpu, CpuRegister::Y);
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_store_zero_page(value, &mut ram_bus, address);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            133 => {
                let address = nes_zp(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_store_zero_page(cpu.a, &mut ram_bus, address);
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            134 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let value = nes_store_value(cpu, CpuRegister::X);
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_store_zero_page(value, &mut ram_bus, address);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            135 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let value = nes_sax_value(cpu);
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_store_zero_page(value, &mut ram_bus, address);
                };
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            136 => {
                nes_increment_register(&mut cpu.y, &mut cpu.status, IncrementOperation::Decrement);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            137 => {
                nes_nop(nes_imm(&mut cpu.pc));
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            138 => {
                nes_transfer_register(&mut cpu.a, &mut cpu.status, cpu.x, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            139 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_xaa_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            140 => {
                {
                    let address = nes_abs(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Y);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            141 => {
                {
                    let address = nes_abs(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Accumulator);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            142 => {
                {
                    let address = nes_abs(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::X);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            143 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    {
                        {
                            let value = nes_sax_value(cpu);
                            nes_write_cpu(cpu, bus, arg0, value)
                        }
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            144 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = !cpu.status.contains(CpuStatus::CARRY);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            145 => {
                {
                    let address = nes_izy2(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Accumulator);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            147 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    nes_ahx(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            148 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let value = nes_store_value(cpu, CpuRegister::Y);
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_store_zero_page(value, &mut ram_bus, address);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            149 => {
                {
                    let address = nes_zpx(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Accumulator);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            150 => {
                {
                    let address = nes_zpy(cpu, bus) as u8;
                    let value = nes_store_value(cpu, CpuRegister::X);
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_store_zero_page(value, &mut ram_bus, address);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            151 => {
                {
                    let address = nes_zpy(cpu, bus) as u8;
                    let value = nes_sax_value(cpu);
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_store_zero_page(value, &mut ram_bus, address);
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            152 => {
                nes_transfer_register(&mut cpu.a, &mut cpu.status, cpu.y, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            153 => {
                {
                    let address = nes_aby2(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Accumulator);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            154 => {
                nes_transfer_register(&mut cpu.sp, &mut cpu.status, cpu.x, false);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            155 => {
                let address = nes_aby2(cpu, bus);
                nesas(cpu, bus, address);
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            156 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_shy(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            157 => {
                {
                    let address = nes_abx2(cpu, bus);
                    let value = nes_store_value(cpu, CpuRegister::Accumulator);
                    nes_write_cpu(cpu, bus, address, value);
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            158 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_shx(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            159 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    nes_ahx(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            160 => {
                {
                    let address = nes_imm(&mut cpu.pc);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Y);
                }
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            161 => {
                {
                    let address = nes_izx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            162 => {
                {
                    let address = nes_imm(&mut cpu.pc);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::X);
                }
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            163 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_lax_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            164 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_load_value(cpu, operand, CpuRegister::Y);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            165 => {
                let address = nes_zp(cpu, bus) as u8;
                let accumulator = &mut cpu.a;
                let status = &mut cpu.status;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                let operand = ram_bus.read(u16::from(address));
                nes_load_value_parts(accumulator, status, operand);
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            166 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_load_value(cpu, operand, CpuRegister::X);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            167 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_lax_cpu(cpu, operand)
                };
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            168 => {
                nes_transfer_register(&mut cpu.y, &mut cpu.status, cpu.a, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            169 => {
                {
                    let address = nes_imm(&mut cpu.pc);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            170 => {
                nes_transfer_register(&mut cpu.x, &mut cpu.status, cpu.a, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            171 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_lax_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            172 => {
                {
                    let address = nes_abs(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Y);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            173 => {
                {
                    let address = nes_abs(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            174 => {
                {
                    let address = nes_abs(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::X);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            175 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_lax_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            176 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = cpu.status.contains(CpuStatus::CARRY);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            177 => {
                {
                    let address = nes_izy(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            179 => {
                {
                    let arg0 = nes_izy(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_lax_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            180 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_load_value(cpu, operand, CpuRegister::Y);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            181 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            182 => {
                {
                    let address = nes_zpy(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_load_value(cpu, operand, CpuRegister::X);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            183 => {
                {
                    let address = nes_zpy(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_lax_cpu(cpu, operand)
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            184 => {
                nes_set_flag(&mut cpu.status, CpuStatus::OVERFLOW, false);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            185 => {
                {
                    let address = nes_aby(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            186 => {
                nes_transfer_register(&mut cpu.x, &mut cpu.status, cpu.sp, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            187 => {
                {
                    let arg0 = nes_aby(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_las_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            188 => {
                {
                    let address = nes_abx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Y);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            189 => {
                {
                    let address = nes_abx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::Accumulator);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            190 => {
                {
                    let address = nes_aby(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_load_value(cpu, operand, CpuRegister::X);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            191 => {
                {
                    let arg0 = nes_aby(cpu, bus);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_lax_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            192 => {
                {
                    let address = nes_imm(&mut cpu.pc);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Y {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            193 => {
                {
                    let address = nes_izx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            194 => {
                nes_nop(nes_imm(&mut cpu.pc));
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            195 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    nes_rmw_dcp(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            196 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    let value = match CompareRegister::Y {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            197 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            198 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_increment_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        IncrementOperation::Decrement,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            199 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_dcp_zero_page(cpu.a, &mut cpu.status, &mut ram_bus, address)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            200 => {
                nes_increment_register(&mut cpu.y, &mut cpu.status, IncrementOperation::Increment);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            201 => {
                {
                    let address = nes_imm(&mut cpu.pc);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            202 => {
                nes_increment_register(&mut cpu.x, &mut cpu.status, IncrementOperation::Decrement);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            203 => {
                {
                    let arg0 = nes_imm(&mut cpu.pc);
                    {
                        let operand = nes_read_cpu(cpu, bus, arg0);
                        nes_axs_cpu(cpu, operand)
                    }
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            204 => {
                {
                    let address = nes_abs(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Y {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            205 => {
                {
                    let address = nes_abs(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            206 => {
                {
                    let address = nes_abs(cpu, bus);
                    nes_increment_memory(cpu, bus, address, IncrementOperation::Decrement);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            207 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_rmw_dcp(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            208 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = !cpu.status.contains(CpuStatus::ZERO);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            209 => {
                {
                    let address = nes_izy(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            211 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    nes_rmw_dcp(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            212 => {
                nes_nop(nes_zpx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            213 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            214 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_increment_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        IncrementOperation::Decrement,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            215 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_dcp_zero_page(cpu.a, &mut cpu.status, &mut ram_bus, address)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            216 => {
                nes_set_flag(&mut cpu.status, CpuStatus::DECIMAL, false);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            217 => {
                {
                    let address = nes_aby(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            218 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            219 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    nes_rmw_dcp(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            220 => {
                nes_nop(nes_abx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            221 => {
                {
                    let address = nes_abx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::Accumulator {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            222 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    let arg1 = IncrementOperation::Decrement;
                    nes_increment_memory(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            223 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    nes_rmw_dcp(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            224 => {
                {
                    let address = nes_imm(&mut cpu.pc);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::X {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            225 => {
                {
                    let address = nes_izx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            226 => {
                nes_nop(nes_imm(&mut cpu.pc));
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            227 => {
                {
                    let arg0 = nes_izx(cpu, bus);
                    nes_rmw_isc(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            228 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    let value = match CompareRegister::X {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            229 => {
                let address = nes_zp(cpu, bus) as u8;
                let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                nes_arithmetic_zero_page(
                    &mut cpu.a,
                    &mut cpu.status,
                    &mut ram_bus,
                    address,
                    ArithmeticOperation::Sbc,
                );
                cpu.cycles = cpu.cycles.wrapping_add(3);
            }
            230 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_increment_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        IncrementOperation::Increment,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            231 => {
                {
                    let address = nes_zp(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_isc_zero_page(&mut cpu.a, &mut cpu.status, &mut ram_bus, address)
                };
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            232 => {
                nes_increment_register(&mut cpu.x, &mut cpu.status, IncrementOperation::Increment);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            233 => {
                let address = nes_imm(&mut cpu.pc);
                let value = nes_read_cpu(cpu, bus, address);
                nes_arithmetic_value(&mut cpu.a, &mut cpu.status, value, ArithmeticOperation::Sbc);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            234 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            235 => {
                let address = nes_imm(&mut cpu.pc);
                let value = nes_read_cpu(cpu, bus, address);
                nes_arithmetic_value(&mut cpu.a, &mut cpu.status, value, ArithmeticOperation::Sbc);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            236 => {
                {
                    let address = nes_abs(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    let value = match CompareRegister::X {
                        CompareRegister::Accumulator => cpu.a,
                        CompareRegister::X => cpu.x,
                        CompareRegister::Y => cpu.y,
                    };
                    nes_compare_value(value, &mut cpu.status, operand);
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            237 => {
                let address = nes_abs(cpu, bus);
                let value = nes_read_cpu(cpu, bus, address);
                nes_arithmetic_value(&mut cpu.a, &mut cpu.status, value, ArithmeticOperation::Sbc);
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            238 => {
                {
                    let address = nes_abs(cpu, bus);
                    nes_increment_memory(cpu, bus, address, IncrementOperation::Increment);
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            239 => {
                {
                    let arg0 = nes_abs(cpu, bus);
                    nes_rmw_isc(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            240 => {
                {
                    let arg0 = nes_rel(cpu, bus);
                    let arg1 = cpu.status.contains(CpuStatus::ZERO);
                    nes_branch_if(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            241 => {
                {
                    let address = nes_izy(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(5);
            }
            243 => {
                {
                    let arg0 = nes_izy2(cpu, bus);
                    nes_rmw_isc(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(8);
            }
            244 => {
                nes_nop(nes_zpx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            245 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    let operand = ram_bus.read(u16::from(address));
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            246 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_increment_zero_page(
                        &mut cpu.status,
                        &mut ram_bus,
                        address,
                        IncrementOperation::Increment,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            247 => {
                {
                    let address = nes_zpx(cpu, bus) as u8;
                    let mut ram_bus = CpuRamBus { ram: &mut *bus.ram };
                    nes_rmw_isc_zero_page(&mut cpu.a, &mut cpu.status, &mut ram_bus, address)
                };
                cpu.cycles = cpu.cycles.wrapping_add(6);
            }
            248 => {
                nes_set_flag(&mut cpu.status, CpuStatus::DECIMAL, true);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            249 => {
                {
                    let address = nes_aby(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            250 => {
                nes_nop(0_u16);
                cpu.cycles = cpu.cycles.wrapping_add(2);
            }
            251 => {
                {
                    let arg0 = nes_aby2(cpu, bus);
                    nes_rmw_isc(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            252 => {
                nes_nop(nes_abx(cpu, bus));
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            253 => {
                {
                    let address = nes_abx(cpu, bus);
                    let operand = nes_read_cpu(cpu, bus, address);
                    nes_arithmetic_value(
                        &mut cpu.a,
                        &mut cpu.status,
                        operand,
                        ArithmeticOperation::Sbc,
                    );
                }
                cpu.cycles = cpu.cycles.wrapping_add(4);
            }
            254 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    let arg1 = IncrementOperation::Increment;
                    nes_increment_memory(cpu, bus, arg0, arg1)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            255 => {
                {
                    let arg0 = nes_abx2(cpu, bus);
                    nes_rmw_isc(cpu, bus, arg0)
                };
                cpu.cycles = cpu.cycles.wrapping_add(7);
            }
            2 | 18 | 34 | 50 | 66 | 82 | 98 | 114 | 146 | 178 | 210 | 242 => {}
        }
        if cpu.opcode == 0x40 {
            prev_i = cpu.status.contains(CpuStatus::INTERRUPT_DISABLE);
        }
        {
            let arg0 = cpu.cycles.wrapping_sub(cpu_cycles_before);
            nes_mapper_cpu_tick(bus, arg0)
        };
        if bus.irq.nmi != 0 {
            nes_nmi(cpu, bus);
            bus.irq.nmi = 0_u8;
        }
        if bus.irq.nmi_delay != 0 && {
            bus.irq.nmi_delay = bus.irq.nmi_delay.wrapping_sub(1);
            bus.irq.nmi_delay == 0
        } {
            bus.irq.nmi = 1_u8;
        }
        if !prev_i && (bus.irq.pending != 0 || nes_apu_irq_pending(&*bus.apu) as i32 != 0) {
            nes_push_irq_state(cpu, &mut *bus.ram);
            cpu.pc = nes_readw_cpu(cpu, bus, NES_VERCTOR_IRQBRK as u16);
            cpu.cycles = cpu.cycles.wrapping_add(7);
            nes_mapper_cpu_tick(bus, 7_u16);
        }
    }
    cpu.cycles = cpu.cycles.wrapping_sub(ticks);
}
