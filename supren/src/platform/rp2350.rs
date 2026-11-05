/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! RP2350 platform runtime state shared by every RP2350 board.
//!
//! Board modules own pin wiring and concrete peripheral construction. This
//! module owns interrupt bindings, executor state, and task-accounting globals.

use embassy_rp::executor::{Executor, InterruptExecutor};
use embassy_rp::multicore::Stack;
use embassy_rp::peripherals::{
    DMA_CH0, DMA_CH1, DMA_CH2, DMA_CH3, DMA_CH4, DMA_CH5, DMA_CH6, DMA_CH7, DMA_CH8, FLASH, I2C0,
    I2C1, PIO0, PIO1, PIO2, USB,
};
use embassy_rp::{Peri, bind_interrupts, dma, i2c, interrupt, usb};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use static_cell::StaticCell;
use task_runtime::cpu_monitor::CpuStats;
use task_runtime::define_cpu_monitor_task;

use crate::define_usb_task;

pub const TOTAL_TASKS: usize = crate::task_manifest::tasks::TELEMETRY_COUNT;
pub const TOTAL_CORES: usize = crate::task_manifest::tasks::CORE_COUNT;
pub(crate) const CORE1_STACK_SIZE: usize = 64 * 1024;
const GAME_ENTRY_STACK_RESERVE: usize = 8 * 1024;

// Default constructors can retain two session values. Audited in-place
// constructors override that estimate without charging resident pools to stack.
const _: () = assert!(
    CORE1_STACK_SIZE >= supren_games::host::GAME_ENTRY_STACK_BYTES + GAME_ENTRY_STACK_RESERVE
);

// Trace attribution must use physical core for both workers and IRQ executors.
#[unsafe(no_mangle)]
pub extern "Rust" fn __supren_trace_current_core() -> u8 {
    embassy_rp::multicore::current_core() as u8
}

/// All thread workers use the RP2350's broadcast event register mechanism.
#[cfg(feature = "static-worker-broadcast")]
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
#[unsafe(no_mangle)]
pub extern "Rust" fn __embassy_static_notify_workers() {
    // Keep publication and notification adjacent, without a flash helper call.
    unsafe { core::arch::asm!("dsb sy", "sev", options(nostack, preserves_flags)) };
}

// Stack startup polls from a temporary scope whose wait loop is not proven to
// reclaim thread-mode local wakes; keep the two experiments exclusive.
#[cfg(all(feature = "static-local-wake", feature = "stack-startup"))]
compile_error!("static-local-wake is not validated with stack-startup");

/// Physical core id, with bit 7 set in handler mode (IPSR != 0). Used by the
/// executor's local-wake policy to skip events for thread-mode local wakes.
#[cfg(feature = "static-local-wake")]
#[unsafe(no_mangle)]
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
pub extern "Rust" fn __embassy_static_local_worker() -> u8 {
    let ipsr: u32;
    unsafe {
        core::arch::asm!("mrs {}, ipsr", out(reg) ipsr, options(nomem, nostack, preserves_flags))
    };
    let core = embassy_rp::pac::SIO.cpuid().read() as u8 & 1;
    core | (u8::from(ipsr & 0x1ff != 0) << 7)
}

// Stable symbol for halted-debugger stack dumps. Paint before core 1 starts.
#[unsafe(no_mangle)]
pub(crate) static mut SUPREN_CORE1_STACK: Stack<CORE1_STACK_SIZE> = Stack::new();
pub(crate) static EXECUTOR1: StaticCell<Executor> = StaticCell::new();
pub(crate) static ADC_EXECUTOR: InterruptExecutor = InterruptExecutor::new();

struct AdcExecutorInterrupt;

/// Drone City's second-core raster: the drawing core rings the other core's
/// doorbell for half of each strip (`supren_games::drone_sim`'s parallel).
struct RasterDoorbellInterrupt;

impl interrupt::typelevel::Handler<interrupt::typelevel::SIO_IRQ_BELL> for RasterDoorbellInterrupt {
    unsafe fn on_interrupt() {
        embassy_rp::pac::SIO
            .doorbell_in_clr()
            .write(|w| w.set_doorbell_in_clr(RASTER_DOORBELL));
        supren_games::drone_sim::help_raster();
    }
}

const RASTER_DOORBELL: u8 = 1;

#[unsafe(no_mangle)]
pub extern "Rust" fn __supren_raster_doorbell() {
    embassy_rp::pac::SIO
        .doorbell_out_set()
        .write(|w| w.set_doorbell_out_set(RASTER_DOORBELL));
}

/// Enables the raster doorbell on the calling core, below the ADC executor
/// so stick sampling still preempts a strip half.
pub(crate) fn enable_raster_doorbell() {
    use interrupt::InterruptExt as _;
    interrupt::SIO_IRQ_BELL.set_priority(interrupt::Priority::P2);
    // SAFETY: its handler is bound below and only touches the doorbell and
    // the raster job slot.
    unsafe { interrupt::SIO_IRQ_BELL.enable() };
}

impl interrupt::typelevel::Handler<interrupt::typelevel::SWI_IRQ_0> for AdcExecutorInterrupt {
    unsafe fn on_interrupt() {
        unsafe { ADC_EXECUTOR.on_interrupt() };
    }
}

// Instance-level bindings are platform facts, not board wiring. A board that
// does not use one of these instances simply leaves its ISR unused.
bind_interrupts!(pub struct Irqs {
    I2C0_IRQ => i2c::InterruptHandler<I2C0>;
    I2C1_IRQ => i2c::InterruptHandler<I2C1>;
    PIO0_IRQ_0 => embassy_rp::pio::InterruptHandler<PIO0>;
    PIO1_IRQ_0 => embassy_rp::pio::InterruptHandler<PIO1>;
    PIO2_IRQ_0 => embassy_rp::pio::InterruptHandler<PIO2>;
    DMA_IRQ_0 => dma::InterruptHandler<DMA_CH0>, dma::InterruptHandler<DMA_CH1>, dma::InterruptHandler<DMA_CH2>, dma::InterruptHandler<DMA_CH3>, dma::InterruptHandler<DMA_CH4>, dma::InterruptHandler<DMA_CH5>, dma::InterruptHandler<DMA_CH6>, dma::InterruptHandler<DMA_CH7>, dma::InterruptHandler<DMA_CH8>;
    ADC_IRQ_FIFO => embassy_rp::adc::InterruptHandler;
    USBCTRL_IRQ => usb::InterruptHandler<USB>;
    SWI_IRQ_0 => AdcExecutorInterrupt;
    SIO_IRQ_BELL => RasterDoorbellInterrupt;
});

define_cpu_monitor_task!(task_count = TOTAL_TASKS, core_count = TOTAL_CORES);
pub static CPU_STATE: Signal<CriticalSectionRawMutex, CpuStats<TOTAL_TASKS, TOTAL_CORES>> =
    Signal::new();

define_usb_task!(usb = USB, irq = Irqs);

/// Initializes persistent storage before board resource construction reads settings.
pub async fn initialize_storage(flash: Peri<'static, FLASH>, dma: Peri<'static, DMA_CH2>) {
    crate::tasks::storage::init_storage(flash, dma, Irqs).await;
}

/// Paints unused core-1 stack space before its executor starts.
///
/// # Safety
///
/// Caller must ensure core 1 has not started and no ISR can access this stack.
pub(crate) unsafe fn paint_core1_stack() {
    unsafe {
        core::ptr::addr_of_mut!(SUPREN_CORE1_STACK)
            .cast::<u8>()
            .write_bytes(cortex_m_rt::STACK_PAINT_VALUE as u8, CORE1_STACK_SIZE);
    }
}
