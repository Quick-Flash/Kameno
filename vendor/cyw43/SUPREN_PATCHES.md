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
