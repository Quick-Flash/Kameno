/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;
use ch::driver::{Driver, RxToken, TxToken};
use core::pin::pin;
use core::task::{Context, Poll, Waker};

#[test]
fn single_network_slots_saturate_and_recycle() {
    let mut state = State::new();
    let (mut runner, mut device) = ch::new(
        &mut state.net.ch,
        ch::driver::HardwareAddress::Ethernet([0; 6]),
    );
    let mut cx = Context::from_waker(Waker::noop());
    for value in 0..32 {
        runner.try_rx_buf().unwrap()[0] = value;
        runner.rx_done(1);
        assert!(runner.try_rx_buf().is_none());
        let (rx, _) = device.receive(&mut cx).unwrap();
        rx.consume(|bytes| assert_eq!(bytes, &[value]));

        device
            .transmit(&mut cx)
            .unwrap()
            .consume(1, |bytes| bytes[0] = value);
        assert!(device.transmit(&mut cx).is_none());
        assert_eq!(runner.try_tx_buf().unwrap(), &[value]);
        runner.tx_done();
        assert!(runner.try_tx_buf().is_none());
    }
}

#[test]
fn full_unused_network_queue_does_not_reduce_bluetooth_tx_capacity() {
    use bt_hci::transport::Transport;
    use core::future::Future;

    let mut state = State::new();
    let (mut wifi, _device) = ch::new(
        &mut state.net.ch,
        ch::driver::HardwareAddress::Ethernet([0; 6]),
    );
    wifi.try_rx_buf().unwrap()[0] = 42;
    wifi.rx_done(1);
    assert!(wifi.try_rx_buf().is_none());

    let (mut runner, driver) = bluetooth::new(&mut state.bt);
    let command = bt_hci::cmd::controller_baseband::Reset::new();
    let mut cx = Context::from_waker(Waker::noop());
    for _ in 0..4 {
        assert!(matches!(
            pin!(driver.write(&command)).poll(&mut cx),
            Poll::Ready(Ok(()))
        ));
    }
    let mut fifth = pin!(driver.write(&command));
    assert!(fifth.as_mut().poll(&mut cx).is_pending());
    {
        let packet = runner.tx_chan.try_receive().unwrap();
        assert_eq!(&packet.buf[..packet.len], &[1, 3, 12, 0]); // HCI Reset
    }
    runner.tx_chan.receive_done();
    assert!(matches!(fifth.as_mut().poll(&mut cx), Poll::Ready(Ok(()))));
    for _ in 0..4 {
        let packet = runner.tx_chan.try_receive().unwrap();
        assert_eq!(&packet.buf[..packet.len], &[1, 3, 12, 0]);
        runner.tx_chan.receive_done();
    }
    assert!(runner.tx_chan.try_receive().is_none());
    assert!(wifi.try_rx_buf().is_none());
}
