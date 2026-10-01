/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[cfg(feature = "defmt-rtt-transport")]
use core::sync::atomic::{AtomicBool, Ordering};

// Re-entrancy guard: prevents a nested panic inside the handler itself.
#[cfg(feature = "defmt-rtt-transport")]
static PANICKING: AtomicBool = AtomicBool::new(false);

#[cfg(feature = "defmt-rtt-transport")]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // If we're already in a panic (e.g. defmt triggered one), just spin.
    if PANICKING.swap(true, Ordering::Relaxed) {
        loop {
            core::hint::spin_loop();
        }
    }

    // Disable all maskable interrupts to prevent ISR re-entry.
    unsafe {
        core::arch::asm!("cpsid i", options(nomem, nostack));
    }

    if let Some(loc) = info.location() {
        defmt::error!("PANIC at {}:{}", loc.file(), loc.line());
    } else {
        defmt::error!("PANIC (no location)");
    }

    loop {
        unsafe {
            core::arch::asm!("bkpt #0", options(nomem, nostack));
        }
    }
}

#[cfg(not(feature = "defmt-rtt-transport"))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}

/// A RAM-persisted crash record surviving across a reset was tried here and
/// removed: on this hardware a reset button press (the only recovery this
/// board has, with no debug probe) clears SRAM before this code runs, so the
/// record never actually carried anything from the previous run — every
/// reading was just whatever pattern SRAM happens to power up with. Don't
/// re-add that pattern without first confirming SRAM genuinely survives
/// this board's reset path.
#[cfg(feature = "defmt-rtt-transport")]
#[cortex_m_rt::exception]
unsafe fn HardFault(frame: &cortex_m_rt::ExceptionFrame) -> ! {
    unsafe {
        core::arch::asm!("cpsid i", options(nomem, nostack));
    }
    defmt::error!("HARDFAULT pc=0x{:08x} lr=0x{:08x}", frame.pc(), frame.lr());
    defmt::error!(
        "FRAME addr=0x{:08x} r0=0x{:08x} r1=0x{:08x} r2=0x{:08x} r3=0x{:08x} r12=0x{:08x} xpsr=0x{:08x}",
        frame as *const cortex_m_rt::ExceptionFrame as usize,
        frame.r0(),
        frame.r1(),
        frame.r2(),
        frame.r3(),
        frame.r12(),
        frame.xpsr(),
    );
    let cfsr = unsafe { core::ptr::read_volatile(0xe000_ed28 as *const u32) };
    let hfsr = unsafe { core::ptr::read_volatile(0xe000_ed2c as *const u32) };
    let mmfar = unsafe { core::ptr::read_volatile(0xe000_ed34 as *const u32) };
    let bfar = unsafe { core::ptr::read_volatile(0xe000_ed38 as *const u32) };
    defmt::error!(
        "FAULT cfsr=0x{:08x} hfsr=0x{:08x} mmfar=0x{:08x} bfar=0x{:08x}",
        cfsr,
        hfsr,
        mmfar,
        bfar,
    );
    loop {
        core::hint::spin_loop();
    }
}
