/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! RP2350 CRSF backend. Boards choose UART, DMA, alarm and IRQ core.
//! One live link owns RX_RING and IO_LOCK. These are deliberately not a
//! per-instantiation allocation; constructing another link is unsupported.

use core::marker::PhantomData;
use core::sync::atomic::{AtomicBool, Ordering};
use embassy_rp::interrupt::{InterruptExt, Priority};
use embassy_rp::uart::{self, Blocking, Uart};
use embassy_rp::{Peri, dma, interrupt, pac, peripherals};
use supren_core::crsf_link::Transport;

const RX_BYTES: usize = 2048;
const FIFO_BYTES: usize = 32;
#[repr(C, align(2048))]
struct RxRing([u8; RX_BYTES]);
static mut RX_RING: RxRing = RxRing([0; RX_BYTES]);
static CLAIMED: AtomicBool = AtomicBool::new(false);
static IO_LOCK: AtomicBool = AtomicBool::new(false);

pub trait Port: uart::Instance + Send + 'static {
    const REGS: pac::uart::Uart;
    const RX_DREQ: pac::dma::vals::TreqSel;
}
impl Port for peripherals::UART0 {
    const REGS: pac::uart::Uart = pac::UART0;
    const RX_DREQ: pac::dma::vals::TreqSel = pac::dma::vals::TreqSel::UART0_RX;
}
impl Port for peripherals::UART1 {
    const REGS: pac::uart::Uart = pac::UART1;
    const RX_DREQ: pac::dma::vals::TreqSel = pac::dma::vals::TreqSel::UART1_RX;
}

/// Alarm ownership is selected by the board, alongside its vector binding.
pub trait Alarm: Send + 'static {
    const TIMER: pac::timer::Timer;
    const NUMBER: usize;
    const IRQ: interrupt::Interrupt;
}

pub struct RpCrsf<P: Port, A: Alarm> {
    uart: Uart<'static, Blocking>,
    dma: dma::Channel<'static>,
    consumed: usize,
    last_poll: u64,
    baud: u32,
    _config: PhantomData<(P, A)>,
}

impl<P: Port, A: Alarm> RpCrsf<P, A> {
    /// Called once on the boot core. Pins and DMA ownership are checked by
    /// Embassy; the chosen port also determines TX registers and RX DREQ.
    pub fn new<D: dma::ChannelInstance>(
        port: Peri<'static, P>,
        tx: Peri<'static, impl uart::TxPin<P>>,
        rx: Peri<'static, impl uart::RxPin<P>>,
        channel: Peri<'static, D>,
        irq: impl interrupt::typelevel::Binding<D::Interrupt, dma::InterruptHandler<D>> + 'static,
        baud: u32,
    ) -> Option<Self> {
        if CLAIMED
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
            .is_err()
        {
            return None;
        }
        let mut config = uart::Config::default();
        config.baudrate = baud;
        let uart = Uart::new_blocking(port, tx, rx, config);
        let dma = dma::Channel::new(channel, irq);
        let base = core::ptr::addr_of_mut!(RX_RING) as u32;
        P::REGS.uartdmacr().modify(|w| w.set_rxdmae(true));
        let regs = dma.regs();
        regs.read_addr()
            .write_value(P::REGS.uartdr().as_ptr() as u32);
        regs.write_addr().write_value(base);
        regs.trans_count().write(|w| {
            w.set_mode(pac::dma::vals::TransCountMode::ENDLESS);
            w.set_count(RX_BYTES as u32);
        });
        regs.ctrl_trig().write(|w| {
            w.set_treq_sel(P::RX_DREQ);
            w.set_data_size(pac::dma::vals::DataSize::SIZE_BYTE);
            w.set_incr_write(true);
            w.set_chain_to(D::number());
            w.set_ring_size(RX_BYTES.trailing_zeros() as u8);
            w.set_ring_sel(true);
            w.set_en(true);
        });
        Some(Self {
            uart,
            dma,
            consumed: 0,
            last_poll: embassy_time::Instant::now().as_micros(),
            baud,
            _config: PhantomData,
        })
    }

    /// The runtime calls this on the board-selected IRQ core, after UART init.
    pub fn start_deadlines(first: u32) {
        A::TIMER.intr().write(|w| w.set_alarm(A::NUMBER, true));
        // Other alarms may be enabled concurrently by Embassy on another core.
        // SAFETY: RP2350 peripheral registers have an atomic SET alias at
        // +0x2000 (the same operation as Embassy's private RegExt::write_set).
        unsafe {
            A::TIMER
                .inte()
                .as_ptr()
                .cast::<u8>()
                .add(0x2000)
                .cast::<u32>()
                .write_volatile(1 << A::NUMBER);
        }
        A::TIMER.alarm(A::NUMBER).write_value(first);
        A::IRQ.set_priority(Priority::P0);
        // SAFETY: board binds this alarm's vector exclusively to on_interrupt.
        unsafe { A::IRQ.enable() };
        if Self::now_us().wrapping_sub(first) as i32 >= 0 {
            A::IRQ.pend();
        }
    }

    #[inline(always)]
    pub fn on_interrupt() {
        A::TIMER.intr().write(|w| w.set_alarm(A::NUMBER, true));
        let next = crate::tasks::crsf::on_tx_deadline();
        A::TIMER.alarm(A::NUMBER).write_value(next);
        if Self::now_us().wrapping_sub(next) as i32 >= 0 {
            A::IRQ.pend();
        }
    }
}

impl<P: Port, A: Alarm> Transport for RpCrsf<P, A> {
    const MAX_FRAME_BYTES: usize = FIFO_BYTES;
    #[inline(always)]
    fn now_us() -> u32 {
        A::TIMER.timerawl().read()
    }

    #[inline(always)]
    fn tx_ready() -> bool {
        !IO_LOCK.load(Ordering::Acquire) && !P::REGS.uartfr().read().busy()
    }

    #[inline(always)]
    fn try_send(bytes: &[u8]) -> bool {
        if bytes.len() > FIFO_BYTES
            || IO_LOCK
                .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
                .is_err()
        {
            return false;
        }
        let ready = !P::REGS.uartfr().read().busy();
        if ready {
            for &byte in bytes {
                P::REGS.uartdr().write(|w| w.set_data(byte));
            }
        }
        IO_LOCK.store(false, Ordering::Release);
        ready
    }

    fn set_baudrate(&mut self, baud: u32) -> bool {
        if IO_LOCK
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            return false;
        }
        let ready = !P::REGS.uartfr().read().busy();
        if ready {
            self.uart.set_baudrate(baud);
            self.baud = baud;
        }
        IO_LOCK.store(false, Ordering::Release);
        ready
    }

    fn receive(&mut self, mut consume: impl FnMut(Result<&[u8], ()>)) {
        let now = embassy_time::Instant::now().as_micros();
        let base = core::ptr::addr_of_mut!(RX_RING) as usize;
        let produced =
            (self.dma.regs().write_addr().read() as usize).wrapping_sub(base) & (RX_BYTES - 1);
        // A modulo pointer cannot distinguish zero bytes from a full lap.
        // Conservatively discard on a service gap that could fill the ring at
        // line rate, including FIFO backlog. Report uncertainty, not a guessed
        // exact byte-loss count. No DMA completion ISR or extra ring RAM needed.
        let safe_us =
            ((RX_BYTES - FIFO_BYTES) as u64 * 10 * 1_000_000) / u64::from(self.baud.max(1));
        let errors = P::REGS.uartrsr().read().0 != 0;
        if errors {
            P::REGS.uartrsr().write_value(pac::uart::regs::Uartrsr(0));
        }
        if now.saturating_sub(self.last_poll) >= safe_us || errors {
            self.consumed = produced;
            consume(Err(()));
        } else {
            let mut bytes = [0u8; 64];
            while self.consumed != produced {
                // Include time spent parsing earlier chunks in the wrap bound.
                if embassy_time::Instant::now()
                    .as_micros()
                    .saturating_sub(self.last_poll)
                    >= safe_us
                {
                    self.consumed = (self.dma.regs().write_addr().read() as usize)
                        .wrapping_sub(base)
                        & (RX_BYTES - 1);
                    consume(Err(()));
                    break;
                }
                let mut len = 0;
                for dst in &mut bytes {
                    if self.consumed == produced {
                        break;
                    }
                    // SAFETY: aligned static ring belongs exclusively to DMA;
                    // volatile byte reads, bounded by the conservative lap time.
                    *dst = unsafe {
                        core::ptr::read_volatile(
                            core::ptr::addr_of!(RX_RING.0)
                                .cast::<u8>()
                                .add(self.consumed),
                        )
                    };
                    self.consumed = (self.consumed + 1) & (RX_BYTES - 1);
                    len += 1;
                }
                // A long interrupt may have preempted the byte copy itself.
                // Never publish that potentially overwritten chunk.
                if embassy_time::Instant::now()
                    .as_micros()
                    .saturating_sub(self.last_poll)
                    >= safe_us
                {
                    self.consumed = (self.dma.regs().write_addr().read() as usize)
                        .wrapping_sub(base)
                        & (RX_BYTES - 1);
                    consume(Err(()));
                    break;
                }
                consume(Ok(&bytes[..len]));
            }
        }
        self.last_poll = now;
    }
}
