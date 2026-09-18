/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;
use crate::driver::sd_init::CardState;
use embassy_usb::driver::*;
use std::{
    cell::{Cell, RefCell},
    pin::{Pin, pin},
    rc::Rc,
    task::{Context, Poll, Waker},
};

fn poll<F: Future>(future: Pin<&mut F>) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}

#[derive(Default)]
struct EndpointState {
    fail: Cell<bool>,
    pending: Cell<bool>,
    packets: Cell<usize>,
    cbw: RefCell<Option<[u8; CBW_LEN]>>,
}
struct Ep(Rc<EndpointState>);
impl Endpoint for Ep {
    fn info(&self) -> &EndpointInfo {
        unreachable!()
    }
    async fn wait_enabled(&mut self) {}
}
impl EndpointOut for Ep {
    async fn read(&mut self, buf: &mut [u8]) -> Result<usize, EndpointError> {
        if self.0.fail.get() {
            return Err(EndpointError::Disabled);
        }
        if self.0.pending.get() {
            core::future::pending::<()>().await;
        }
        self.0.packets.set(self.0.packets.get() + 1);
        if let Some(cbw) = self.0.cbw.borrow_mut().take() {
            buf[..CBW_LEN].copy_from_slice(&cbw);
            return Ok(CBW_LEN);
        }
        let n = buf.len().min(64);
        buf[..n].fill(0);
        Ok(n)
    }
}
impl EndpointIn for Ep {
    async fn write(&mut self, _: &[u8]) -> Result<(), EndpointError> {
        if self.0.fail.get() {
            return Err(EndpointError::Disabled);
        }
        if self.0.pending.get() {
            core::future::pending::<()>().await;
        }
        self.0.packets.set(self.0.packets.get() + 1);
        Ok(())
    }
}
struct Usb;
impl<'d> Driver<'d> for Usb {
    type EndpointOut = Ep;
    type EndpointIn = Ep;
    type ControlPipe = Self;
    type Bus = Self;
    fn alloc_endpoint_out(
        &mut self,
        _: EndpointType,
        _: Option<EndpointAddress>,
        _: u16,
        _: u8,
    ) -> Result<Ep, EndpointAllocError> {
        unreachable!()
    }
    fn alloc_endpoint_in(
        &mut self,
        _: EndpointType,
        _: Option<EndpointAddress>,
        _: u16,
        _: u8,
    ) -> Result<Ep, EndpointAllocError> {
        unreachable!()
    }
    fn start(self, _: u16) -> (Self, Self) {
        unreachable!()
    }
}
impl Bus for Usb {
    async fn enable(&mut self) {
        unreachable!()
    }
    async fn disable(&mut self) {
        unreachable!()
    }
    async fn poll(&mut self) -> Event {
        unreachable!()
    }
    fn endpoint_set_enabled(&mut self, _: EndpointAddress, _: bool) {
        unreachable!()
    }
    fn endpoint_set_stalled(&mut self, _: EndpointAddress, _: bool) {
        unreachable!()
    }
    fn endpoint_is_stalled(&mut self, _: EndpointAddress) -> bool {
        unreachable!()
    }
    async fn remote_wakeup(&mut self) -> Result<(), Unsupported> {
        unreachable!()
    }
}
impl ControlPipe for Usb {
    fn max_packet_size(&self) -> usize {
        64
    }
    async fn setup(&mut self) -> [u8; 8] {
        unreachable!()
    }
    async fn data_out(&mut self, _: &mut [u8], _: bool, _: bool) -> Result<usize, EndpointError> {
        unreachable!()
    }
    async fn data_in(&mut self, _: &[u8], _: bool, _: bool) -> Result<(), EndpointError> {
        unreachable!()
    }
    async fn accept(&mut self) {
        unreachable!()
    }
    async fn reject(&mut self) {
        unreachable!()
    }
    async fn accept_set_address(&mut self, _: u8) {
        unreachable!()
    }
}
fn class<'d>(reset: &'d TransportReset, state: &Rc<EndpointState>) -> MscClass<'d, Usb> {
    MscClass {
        read_ep: Ep(state.clone()),
        write_ep: Ep(state.clone()),
        max_packet_size: 64,
        reset,
        generation: reset.current(),
    }
}

#[test]
fn reset_during_read_or_write_finishes_sd_before_abandoning_command() {
    for opcode in [SCSI_READ_10, SCSI_WRITE_10] {
        let reset = TransportReset::new();
        let endpoints = Rc::new(EndpointState::default());
        let mut class = class(&reset, &endpoints);
        let state = Rc::new(CardState::default());
        let mut card = SdCard(state.clone());
        let mut sense = Sense::NONE;
        let mut cb = [0; 16];
        cb[0] = opcode;
        cb[8] = 16; // two SD batches; reset must prevent the second.
        {
            let mut command = pin!(handle_command(
                &mut class,
                &cb,
                16 * BLOCK_SIZE,
                opcode == SCSI_READ_10,
                &mut card,
                1024,
                &mut sense
            ));
            assert!(poll(command.as_mut()).is_pending());
            assert_eq!(state.started.get(), 1);
            reset.notify();
            assert!(poll(command.as_mut()).is_pending());
            assert_eq!(state.finished.get(), 0);
            state.ready.set(true);
            assert!(matches!(poll(command.as_mut()), Poll::Ready(Err(()))));
        }
        assert_eq!(state.finished.get(), 1);
        assert_eq!(state.started.get(), 1);
        assert!(poll(pin!(class.recover())).is_ready());
        if opcode == SCSI_READ_10 {
            assert_eq!(endpoints.packets.get(), 0);
        }
    }
}

#[test]
fn endpoint_failure_stops_sd_work_and_waits_for_reset() {
    for opcode in [SCSI_READ_10, SCSI_WRITE_10] {
        let reset = TransportReset::new();
        let endpoints = Rc::new(EndpointState::default());
        endpoints.fail.set(true);
        let mut class = class(&reset, &endpoints);
        let state = Rc::new(CardState::default());
        state.ready.set(true);
        let mut card = SdCard(state.clone());
        let mut sense = Sense::NONE;
        let mut cb = [0; 16];
        cb[0] = opcode;
        cb[8] = 16;
        assert!(matches!(
            poll(pin!(handle_command(
                &mut class,
                &cb,
                16 * BLOCK_SIZE,
                opcode == SCSI_READ_10,
                &mut card,
                1024,
                &mut sense
            ))),
            Poll::Ready(Err(()))
        ));
        assert_eq!(state.started.get(), usize::from(opcode == SCSI_READ_10));
        let mut recovery = pin!(class.recover());
        assert!(poll(recovery.as_mut()).is_pending());
        reset.notify();
        assert!(poll(recovery.as_mut()).is_ready());
    }
}

#[test]
fn reset_interrupts_packet_wait_and_stale_notification_cannot_reset_next_command() {
    let reset = TransportReset::new();
    let endpoints = Rc::new(EndpointState::default());
    endpoints.pending.set(true);
    let mut class = class(&reset, &endpoints);
    {
        let mut packet = pin!(class.write_packet(&[0; 64]));
        assert!(poll(packet.as_mut()).is_pending());
        reset.notify();
        assert!(matches!(poll(packet.as_mut()), Poll::Ready(Err(()))));
    }
    class.generation = reset.current();
    let mut packet = pin!(class.write_packet(&[0; 64]));
    assert!(poll(packet.as_mut()).is_pending());
}

#[test]
fn inactivity_deadline_times_out_usb_but_does_not_cancel_sd() {
    let reset = TransportReset::new();
    let stalled = Rc::new(EndpointState::default());
    stalled.pending.set(true);
    let mut stalled_class = class(&reset, &stalled);
    let mut packet = pin!(stalled_class.write_packet(&[0; 64]));
    assert!(poll(packet.as_mut()).is_pending());

    let sd_reset = TransportReset::new();
    let endpoints = Rc::new(EndpointState::default());
    let mut sd_class = class(&sd_reset, &endpoints);
    let state = Rc::new(CardState::default());
    let mut card = SdCard(state.clone());
    let mut cbw = [0; CBW_LEN];
    cbw[..4].copy_from_slice(&CBW_SIGNATURE.to_le_bytes());
    cbw[8..12].copy_from_slice(&(8u32 * BLOCK_SIZE as u32).to_le_bytes());
    cbw[12] = 0x80;
    cbw[14] = 10;
    cbw[15] = SCSI_READ_10;
    cbw[23] = 8;
    *endpoints.cbw.borrow_mut() = Some(cbw);
    let mut transport = pin!(run(&mut sd_class, &mut card, 1024));
    assert!(poll(transport.as_mut()).is_pending());
    assert_eq!(state.started.get(), 1);
    // After SD completion, leave USB pending so the infinite loop yields.
    endpoints.pending.set(true);

    std::thread::sleep(std::time::Duration::from_millis(5100));
    assert!(matches!(poll(packet.as_mut()), Poll::Ready(Err(()))));
    assert!(poll(transport.as_mut()).is_pending());
    assert_eq!(state.finished.get(), 0);
    state.ready.set(true);
    assert!(poll(transport.as_mut()).is_pending());
    assert_eq!(state.finished.get(), 1);
}

#[test]
fn control_reset_and_bus_events_notify_transport() {
    let reset = TransportReset::new();
    let mut control = Control {
        iface: InterfaceNumber(2),
        reset: &reset,
    };
    let request = Request {
        direction: Direction::Out,
        request_type: RequestType::Class,
        recipient: Recipient::Interface,
        request: REQ_BOT_RESET,
        value: 0,
        index: 2,
        length: 0,
    };
    assert!(matches!(
        control.control_out(
            Request {
                value: 1,
                ..request
            },
            &[]
        ),
        Some(OutResponse::Rejected)
    ));
    assert_eq!(reset.current(), 0);
    assert!(matches!(
        control.control_out(request, &[]),
        Some(OutResponse::Accepted)
    ));
    assert_eq!(reset.current(), 1);
    control.reset();
    control.configured(false);
    control.enabled(false);
    assert_eq!(reset.current(), 4);
    control.configured(true);
    control.enabled(true);
    assert_eq!(reset.current(), 4);
}
