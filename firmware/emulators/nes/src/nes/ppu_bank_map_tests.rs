/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::{Cpu, Interrupts, Machine, Ppu, PpuBankMap};
use core::mem::{align_of, offset_of, size_of};

#[test]
fn named_bank_map_preserves_compact_layout() {
    assert_eq!(size_of::<PpuBankMap>(), 40);
    assert_eq!(align_of::<PpuBankMap>(), 4);
    assert_eq!(offset_of!(PpuBankMap, pattern), 0);
    assert_eq!(offset_of!(PpuBankMap, nametable), 8);
    assert_eq!(size_of::<Ppu>(), 6372);
    assert_eq!(align_of::<Ppu>(), 4);
    assert_eq!(offset_of!(Ppu, banks), 12);
}

#[test]
fn cpu_ram_is_disjoint_and_adjacent_to_cpu_state() {
    assert_eq!(size_of::<Cpu>(), 10);
    assert_eq!(size_of::<Interrupts>(), 4);
    assert!(offset_of!(Machine, cpu) < 32);
    assert_eq!(
        offset_of!(Machine, irq),
        offset_of!(Machine, cpu) + size_of::<Cpu>()
    );
    assert_eq!(
        offset_of!(Machine, cpu_ram),
        offset_of!(Machine, irq) + size_of::<Interrupts>()
    );
    assert_eq!(
        offset_of!(Machine, joypad),
        offset_of!(Machine, cpu_ram) + 2048
    );
}
