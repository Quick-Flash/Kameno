# Supren patches to CYW43

Source: crates.io cyw43 **0.7.0**, Embassy commit
50c6aac5b9b3b0af18f5a7d61725cc8e4d1f7acb, path cyw43.
Upstream source and package license remain MIT OR Apache-2.0.
Registry cache marker and standalone lockfile are omitted.

## Production change

src/lib.rs: NetState.ch uses ch::State<MTU, 1, 1> instead of
ch::State<MTU, 4, 4>. This removes six Ethernet packet buffers.
Supren's RM2 task discards the network device returned by
new_with_bluetooth; it only uses Bluetooth.

One RX and one TX slot are retained because zerocopy_channel::Channel::new
rejects an empty backing buffer. Unexpected Ethernet packets still use the
existing nonblocking try_rx_buf path and are dropped when full. Bluetooth
retains its separate four RX/four TX buffers. No firmware loading, SPI,
runner, event, HCI, or control logic changes.

This is a project-specific capacity change, not a Bluetooth-only fork of the
transport. Reassess queue sizing before enabling Wi-Fi.

## Bluetooth interrupts

src/runner.rs, two changes:

1. `init` (SPI): REG_BUS_INTERRUPT_ENABLE is written as
   IRQ_F2_PACKET_AVAILABLE | IRQ_F1_INTR when Bluetooth firmware is loaded.
   Upstream wrote F2 only, silently dropping the F1 enable SpiBus::init had
   set, so Bluetooth data never raised the host interrupt on DIO (measured:
   chip showed F1_INTR and I_HMB_FC_CHANGE pending, no host wake).
2. `run`: upstream's Bluetooth event branch was `ready(())` plus
   `yield_now()`, a busy-poll that rescheduled the runner ~160k times/s on
   RP2350 (~31% of a core). It now waits for `wait_for_event()` with a 1 s
   timer as a safety net against a missed interrupt.

Measured on hardware: three BLE HCI commands complete in under 5 ms, every
wake from the interrupt; idle runner wakes once per second.

## Tests and upgrade checks

no_main is disabled only for the host unit-test harness. supren_tests.rs
checks network saturation/recycling and verifies that a full network queue
does not affect Bluetooth's four-packet TX capacity or encoded HCI bytes.
cargo xtask test runs these tests with the Bluetooth feature.

When upgrading:
1. Start from the published crate and compare this patch inventory.
2. Check minimum network-channel capacity and nonblocking RX behavior.
3. Keep Bluetooth buffers and transport logic unchanged.
4. Run host tests, embedded builds, and compare CYW43_STATE in linker map.
5. Validate RM2 detection, advertising, and sustained Bluetooth operation
   on hardware, plus startup with no module attached.
