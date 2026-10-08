# Protocol: current design and remaining work

Crate: `supren/crates/supren-protocol`. Host: `supren-gui`. Firmware dispatch:
`supren/src/tasks/usb_serial.rs` and `supren/src/protocol_handler.rs`.

Status: mostly migrated to shared postcard message bodies. The wire format may break freely
(firmware and `supren-gui` ship together and there are no other consumers), so changes land
directly with no compatibility layer.

## Wire format

Transport: USB CDC serial, one frame per COBS block, zero delimiter.

```
unencoded frame = [msg_type:u8][seq:u8][payload_len:u16 LE][payload...][crc:u16 LE]
on the wire     = COBS(unencoded frame) 0x00
```

- `crc` is CRC-16/CCITT-FALSE (poly 0x1021, init 0xFFFF) over everything before it
  (`frame::crc16`). `decode_frame` returns `FrameError::BadChecksum` on a mismatch and
  `InvalidFrame` unless header, payload and checksum account for exactly the decoded bytes.
- `MAX_FRAME_SIZE` is 256, so `MAX_PAYLOAD_SIZE` is 248 (4 header + payload + 2 CRC, plus
  COBS overhead, plus the delimiter).
- `seq` is chosen by the host and echoed in the response frames.
- `CobsDecoder` accumulates bytes from the wire in a plain array and discards an overlong
  frame instead of failing.

### Message bodies

A payload is the postcard encoding of one struct from `supren-protocol/src/body.rs`; the
frame's `msg_type` says which. Firmware and host use the same types.

| Message | Body |
| --- | --- |
| `HelloReq`, `GetSchemaReq`, `ListSubsReq`, `GetAll*Req`, `ResetAllReq`, `SyncReq`, `GetTaskStatsReq`, `Enter/ExitMassStorageReq` | empty |
| `HelloResp` | `HelloInfo { protocol_version, device_id, fw_version, schema_hash }` |
| `DescribeReq`, `GetReq`, `ReadReq`, `UnsubReq`, `ResetReq`, `SetResp`, `ResetResp` | `IdBody { id }` |
| `SetReq`, `GetResp`, `ReadResp`, `Event` | `ValueBody { id, value: &[u8] }` |
| `SetInstanceReq` | `SetInstanceBody { instance_idx, id, value }` |
| `SubReq` | `SubscribeBody { id, rate_hz }` |
| `SetMultipleReq` | `ValueBody` items back to back (1 to 16, values up to 8 bytes) |
| `ValueChunk` | `ValueBody` items back to back (up to 16, values cut to 8 bytes) |
| `ListSubsResp` | `SubscribeBody` items back to back (up to 16) |
| `SetMultipleResp` | `SetMultipleRespBody { success_count, failed_count, failed_mask }` |
| `GetAllDone` | `DoneBody { total_count }` |
| `SubResp` | `SubRespBody { id, status }` |
| `SyncResp` | `SyncBody { queue_len }` |
| `InstanceContext` | `InstanceContextBody { entity_group, instance_idx }` |
| `Error` | `ErrorBody { code, id: Option<u16> }` |
| `ResetAllResp`, `Enter/ExitMassStorageResp`, `StartCalibrationResp`, file status replies | `StatusBody { status }` (0 is success) |
| `FileListReq` | `FileListBody { path, start_index }` |
| `FileDeleteReq`, `FileMkdirReq` | `PathBody { path }` |
| `FileRenameReq` | `RenameBody { old_path, new_path }` |
| `StartCalibrationReq` | `CalibrationBody { target }` |

List messages carry no count: each item is a whole body, one after another. Write them with
`body::push_item` and read them with `body::Items` (check `is_malformed()` after the loop).
`decode_body` rejects trailing bytes. Values and paths are length-prefixed byte slices,
copied into fixed arrays on the firmware (over-long ones are rejected) and into `Vec`s on
the host.

### Still hand-encoded

These responses still use the old fixed layouts in `codec.rs`, and `supren-gui` decodes them
by hand (`decode_entity_info`, the group-name parsing in `settings/protocol.rs`,
`decode_file_entry` and the file-list-done parsing in `files_panel/protocol.rs`,
`parse_task_stat_frame` in `telemetry.rs`):

- `GroupInfo`: `[entity_group][name_len][name]`
- `EntityInfo`: `[id:2][flags][entity_group][field_offset:2][constraints:16][name_len][name]`
  then `[variant_count]([value][name_len][name])...`
- `FileEntry`, `FileListDone`
- `TaskStatFrame`

### Version

`HelloResp` carries `PROTOCOL_VERSION` (`messages.rs`). Bump it whenever framing or any
body changes. Both GUI connect paths call `settings::protocol::check_hello` and refuse a device
that reports a different version ("Firmware speaks protocol N, this app speaks M").

## Adding or changing a message

1. Add or edit the body struct in `body.rs` (derive `Serialize`/`Deserialize`; use
   `&'a [u8]` with `#[serde(borrow)]` for variable-length bytes, not `str`, so invalid UTF-8
   is not an error on the firmware).
2. Firmware side: add the `MessageType`, decode it in `decode_request` (requests) or add an
   `encode_*` wrapper over `put`/`encode_body` in `codec.rs` (responses). Check the buffer
   sizes at the call sites against the postcard maximum (ids are up to 3 bytes).
3. Host side: build requests with `encode_body_vec!` and parse responses with `decode_body`
   or `Items`.
4. Add a round-trip test in `codec.rs` and, for anything the session engine answers, a
   loopback test.
5. Bump `PROTOCOL_VERSION`.
6. Run `cargo xtask no-panic`: everything in `supren-protocol/src` must stay `#[no_panic]`,
   and every decoder must return `None`/`Err` on malformed input, never index.

## Tests

- `frame.rs`: CRC check value, corrupted byte, maximum payload, decoder overflow recovery,
  and a differential test of `cobs_decode_in_place` against the `cobs` crate on 20,000
  random inputs.
- `codec.rs`: a round trip for every request body and every response encoder, limits
  (oversized values and paths, trailing bytes, 9-byte `SetMultiple` values, 17 items),
  worst-case chunk size, torn chunks, `Hello`.
- `session.rs` `loopback` module: the real `handle_single_request` and `stream_all_settings`
  against a mock device, with the frames decoded the way the GUI decodes them.
- `cargo xtask no-panic` proves the encoders and decoders, including postcard's serializer
  and deserializer as instantiated in the firmware.

## Remaining work

1. **Convert the hand-encoded responses** (`GroupInfo`, `EntityInfo`, `FileEntry`,
   `FileListDone`, `TaskStatFrame`) to bodies and move the GUI's matching parsers onto them.
   `EntityInfo` needs care: the variants list is a sequence of structs, which serde cannot
   borrow, so give the body a type parameter for it (`&'static [EnumVariant]` to serialize on
   the firmware, a `Vec` of owned variants to deserialize on the host). Keep the names as
   `&[u8]`. After that `codec.rs` holds only thin wrappers and can be reduced further.
2. **Write de-duplication.** `last_write_seq` is a single `Option<u8>`: it only catches an
   immediate resend of the same sequence number. First decide which writes are not
   idempotent (`Reset`, anything that toggles or increments) and list them next to
   `Request` in `messages.rs`. A repeated `Set` to the same value is harmless and needs no
   check. For the rest, keep a small ring of recent `(seq, response)` pairs so a retry gets
   the same answer without re-applying, and widen `seq` to `u16` (or add a session nonce in
   `Hello`) so wrap-around cannot collide. Look at how `supren-gui` retries first.
3. **Limits.** Scalar values in `SetMultiple`, `ValueChunk` and `Event` are capped at 8
   bytes; wider values are `Bytes` settings (up to 64) sent one at a time. Raise
   `MAX_FRAME_SIZE` only when a feature needs it, and measure first: `dispatch_request`
   already has a 13-16 KB frame (`docs/stack-budget.md`) and the frame buffers live on it.
4. **The seven `async fn`s in `session.rs`** stay `panic_unproven` until the coroutine
   resume-trap question in `panic-free-progress.md` is settled. Keep their bodies to awaiting
   and forwarding.

## Decisions and open questions

- postcard bodies over a hand-written layout: chosen because the prover accepts
  postcard's serializer and deserializer, one definition serves both ends, and a new message
  is a struct plus one match arm. A routing layer such as ergot or postcard-rpc was not
  needed for a single PC link; revisit if device-to-device or multi-hop messaging is wanted.
- No capabilities bitmask in `Hello`: with no compatibility to negotiate, the version number
  is enough.
- Is Bluetooth or UART a real near-term transport? If not, the CRC is insurance rather than
  need.
