/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::{Machine, PpuNameBank, PpuPatternBank, PrgBank};

#[test]
fn context_starts_with_explicit_empty_hooks_and_bank_maps() {
    let core = Machine::boxed();
    assert_eq!(core.cart.bus.host.prg_read(0), 0xff);
    assert_eq!(core.cart.bus.prg_base, 0);
    assert_eq!(core.cart.bus.chr_base, 0);
    assert!(!core.cart.mapper.cpu_clock_armed);
    assert!(matches!(
        core.cart.mapper.state,
        crate::mapper_state::MapperState::None
    ));
    assert!(
        core.cart
            .prg_banks
            .iter()
            .all(|bank| matches!(bank, PrgBank::Unmapped))
    );
    assert!(
        core.ppu
            .banks
            .pattern
            .iter()
            .all(|bank| matches!(bank, PpuPatternBank::Delegated))
    );
    assert!(
        core.ppu
            .banks
            .nametable
            .iter()
            .all(|bank| matches!(bank, PpuNameBank::Vram(0)))
    );
    assert_eq!(core.timing.frame_rate, 60);
}
