# Kameno protocol

Firmware and companion share this `no_std` crate. See [wire format](../../docs/protocol.md) for packet layout.

## Where to make changes

- [Frame encoding](src/frame.rs) and [codec](src/codec.rs) handle bytes on wire.
- [Messages](src/messages.rs) define requests and responses. [Session](src/session.rs) handles exchanges.
- [Entities](src/entity.rs) describe settings. [Settings macros](../../firmware/support/settings-macros) generate schema and dispatch code. See [board settings](../../firmware/runtime/src/board_settings.rs) for working definitions.
- [File operations](src/file_ops.rs) and [storage](src/storage) cover file transfers.

Check both endpoints when changing wire behavior. Start with [firmware handler](../../firmware/runtime/src/network/protocol.rs) and [companion link](../../companion/src/core/link.rs).

## Host tests

From repository root, run

```sh
cd firmware
cargo test --locked --target host-tuple -p kameno-protocol
```
