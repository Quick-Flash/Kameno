/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use supren_gba::arm7tdmi::{
    Arm7tdmiCore, CpuState,
    memory::{MemoryAccess, MemoryInterface},
};

#[derive(Default)]
struct TestBus {
    memory: [u8; 32],
    trace: Vec<(u32, usize, MemoryAccess)>,
}

impl MemoryInterface for TestBus {
    fn load_8(&mut self, addr: u32, access: MemoryAccess) -> u8 {
        self.trace.push((addr, 1, access));
        self.memory[addr as usize]
    }

    fn load_16(&mut self, addr: u32, access: MemoryAccess) -> u16 {
        self.trace.push((addr, 2, access));
        u16::from_le_bytes(self.memory[addr as usize..][..2].try_into().unwrap())
    }

    fn load_32(&mut self, addr: u32, access: MemoryAccess) -> u32 {
        self.trace.push((addr, 4, access));
        u32::from_le_bytes(self.memory[addr as usize..][..4].try_into().unwrap())
    }

    fn store_8(&mut self, addr: u32, value: u8, _: MemoryAccess) {
        self.memory[addr as usize] = value;
    }

    fn store_16(&mut self, addr: u32, value: u16, _: MemoryAccess) {
        self.memory[addr as usize..][..2].copy_from_slice(&value.to_le_bytes());
    }

    fn store_32(&mut self, addr: u32, value: u32, _: MemoryAccess) {
        self.memory[addr as usize..][..4].copy_from_slice(&value.to_le_bytes());
    }

    fn idle_cycle(&mut self) {}
}

#[test]
fn arm_to_thumb_pipeline_and_store() {
    let mut bus = TestBus::default();
    for (offset, opcode) in [
        (0, 0xe3a0_0011u32), // mov r0, #0x11
        (4, 0xe12f_ff10),    // bx r0
    ] {
        bus.memory[offset..][..4].copy_from_slice(&opcode.to_le_bytes());
    }
    for (offset, opcode) in [
        (16, 0x215au16), // movs r1, #0x5a
        (18, 0x8011),    // strh r1, [r2]
        (20, 0xe7fe),    // b .
    ] {
        bus.memory[offset..][..2].copy_from_slice(&opcode.to_le_bytes());
    }

    let mut cpu = Arm7tdmiCore::new(bus);
    cpu.set_reg(2, 28);
    cpu.reload_pipeline32();
    for _ in 0..4 {
        cpu.step();
    }

    assert_eq!(cpu.get_cpu_state(), CpuState::THUMB);
    assert_eq!(cpu.get_next_pc(), 20);
    assert_eq!(&cpu.bus.memory[28..30], &[0x5a, 0x00]);
    use MemoryAccess::{NonSeq, Seq};
    assert!(matches!(
        cpu.bus.trace.as_slice(),
        [
            (0, 4, NonSeq),
            (4, 4, Seq),
            (8, 4, Seq),
            (12, 4, Seq),
            (16, 2, NonSeq),
            (18, 2, Seq),
            (20, 2, Seq),
            (22, 2, Seq),
        ]
    ));
}
