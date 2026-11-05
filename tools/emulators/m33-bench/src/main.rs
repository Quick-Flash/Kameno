/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]
#![no_main]

use core::{
    mem::MaybeUninit,
    ptr,
    sync::atomic::{Ordering, compiler_fence},
};
use supren_nes::{
    bench::{BenchCase, BenchHost, state_digest},
    instance::HostContext,
    Nes,
};

const CONFIG_MAGIC: u32 = 0x4e45_5343;
const RESULT_MAGIC: u32 = 0x4e45_534d;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct BenchConfig {
    pub magic: u32,
    pub case: u32,
    pub frames: u32,
    pub reserved: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct BenchResult {
    pub magic: u32,
    pub case: u32,
    pub frames: u32,
    pub frame_digest: u32,
    pub state_digest: u32,
    pub audio_hash: u32,
    pub audio_samples: u32,
    pub reserved: u32,
}

#[unsafe(link_section = ".nes_bench_config")]
#[unsafe(no_mangle)]
pub static mut BENCH_CONFIG: BenchConfig = BenchConfig {
    magic: 0,
    case: 0,
    frames: 0,
    reserved: 0,
};

#[unsafe(link_section = ".nes_bench_result")]
#[unsafe(no_mangle)]
pub static mut BENCH_RESULT: BenchResult = BenchResult {
    magic: 0,
    case: 0,
    frames: 0,
    frame_digest: 0,
    state_digest: 0,
    audio_hash: 0,
    audio_samples: 0,
    reserved: 0,
};

static mut VM: MaybeUninit<Nes<'static, BenchHost>> = MaybeUninit::uninit();
static mut HOST: MaybeUninit<HostContext<BenchHost>> = MaybeUninit::uninit();

unsafe extern "C" {
    static mut _nes_ramfunc_load: u8;
    static mut _nes_ramfunc_start: u8;
    static mut _nes_ramfunc_end: u8;
    static mut _data_load: u8;
    static mut _data_start: u8;
    static mut _data_end: u8;
    static mut _bss_start: u8;
    static mut _bss_end: u8;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}

unsafe fn copy_region(source: *const u8, destination: *mut u8, end: *mut u8) {
    // SAFETY: caller passes linker-defined source and destination ranges of
    // equal length; ranges do not overlap and remain valid for this copy.
    unsafe {
        let mut src = source;
        let mut dst = destination;
        while dst < end {
            dst.write(src.read());
            src = src.add(1);
            dst = dst.add(1);
        }
    }
}

unsafe fn clear_region(start: *mut u8, end: *mut u8) {
    // SAFETY: caller passes linker-defined writable BSS bounds.
    unsafe {
        let mut dst = start;
        while dst < end {
            dst.write(0);
            dst = dst.add(1);
        }
    }
}

fn case_from_id(id: u32) -> Option<BenchCase> {
    match id {
        0 => Some(BenchCase::BusyBg),
        1 => Some(BenchCase::BusySpr),
        2 => Some(BenchCase::BusyApu),
        3 => Some(BenchCase::BusyMmc1),
        4 => Some(BenchCase::BusyMmc3),
        _ => None,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    // SAFETY: linker script supplies valid load/run ranges; startup owns RAM
    // before Rust statics or the NES instance are used.
    unsafe {
        copy_region(
            ptr::addr_of!(_nes_ramfunc_load),
            ptr::addr_of_mut!(_nes_ramfunc_start),
            ptr::addr_of_mut!(_nes_ramfunc_end),
        );
        copy_region(
            ptr::addr_of!(_data_load),
            ptr::addr_of_mut!(_data_start),
            ptr::addr_of_mut!(_data_end),
        );
        clear_region(ptr::addr_of_mut!(_bss_start), ptr::addr_of_mut!(_bss_end));
    }
    compiler_fence(Ordering::SeqCst);

    // SAFETY: config occupies fixed linker-reserved RAM initialized by driver.
    let config = unsafe { ptr::read_volatile(ptr::addr_of!(BENCH_CONFIG)) };
    if config.magic != CONFIG_MAGIC || config.frames == 0 {
        stop();
    }
    let Some(case) = case_from_id(config.case) else {
        stop();
    };

    // SAFETY: HOST has static storage and startup initializes it exactly once.
    let host = unsafe {
        ptr::addr_of_mut!(HOST).write(MaybeUninit::new(HostContext::new(BenchHost::new(case))));
        &*ptr::addr_of!(HOST).cast::<HostContext<BenchHost>>()
    };
    let vm_slot = unsafe { &mut *ptr::addr_of_mut!(VM) };
    // SAFETY: VM is aligned static MaybeUninit storage and initialize exactly once.
    let vm = match unsafe { Nes::init_in_place(vm_slot, host) } {
        Ok(vm) => vm,
        Err(_) => stop(),
    };
    for _ in 0..config.frames {
        vm.run_frame();
    }
    let result = BenchResult {
        magic: RESULT_MAGIC,
        case: config.case,
        frames: vm.host().frames,
        frame_digest: vm.host().digest(),
        state_digest: state_digest(vm),
        audio_hash: vm.host().audio_hash,
        audio_samples: vm.host().audio_samples,
        reserved: 0,
    };
    // SAFETY: result occupies fixed linker-reserved RAM for host collection.
    unsafe { ptr::write_volatile(ptr::addr_of_mut!(BENCH_RESULT), result) };
    compiler_fence(Ordering::SeqCst);
    stop()
}

#[inline(never)]
fn stop() -> ! {
    unsafe { core::arch::asm!("bkpt #0", options(nomem, nostack)) };
    loop {
        core::hint::spin_loop();
    }
}
