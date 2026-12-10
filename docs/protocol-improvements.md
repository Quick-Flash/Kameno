# Protocol: current design and completed improvements

Crate: `supren/crates/supren-protocol`. Host: `supren-gui`. Firmware dispatch:
`supren/src/tasks/usb_serial.rs` and `supren/src/protocol_handler.rs`.

Status: response-body migration and host transport fixes complete. Protocol version
remains **1**, as requested. Structured payloads use shared postcard bodies; firmware encodes without allocation and GUI uses the same definitions.
The wire format may break freely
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
`LogMessage` is the exception: its payload is raw defmt bytes, forwarded unchanged.

| Message | Body |
| --- | --- |
| `HelloReq`, `GetSchemaReq`, `SchemaDone`, `ListSubsReq`, `GetAll*Req`, `ResetAllReq`, `SyncReq`, `GetTaskStatsReq`, `Enter/ExitMassStorageReq` | empty |
| `LogMessage` | raw defmt bytes (no postcard body) |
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
| `FileUploadReq` (P4) | `FileUploadBody { name, total, offset, data }`; acknowledged by `FileUploadResp` (`StatusBody`) |
| `StartCalibrationReq` | `CalibrationBody { target }` |
| `GroupInfo` | `GroupInfoBody { entity_group, name }` |
| `EntityInfo`, `DescribeResp` | `EntityInfoBody { id, flags, entity_group, field_offset, constraints, name, variants }` |
| enum choice in `EntityInfo` | `EnumVariantBody { value, name }` |
| `FileEntry` | `FileEntryBody { index, is_dir, size, name }` |
| `FileListDone` | `FileListDoneBody { total_returned, has_more, next_start_index }` |
| `TaskStatFrame` | `TaskStatBody { index, core, cpu_x10, run_count, missed_deadlines, max_lateness_ticks, max_poll_ticks, name }` |

`FileUploadReq` sends a file in order: the chunk at offset 0 creates (or replaces) it, and
the chunk that reaches `total` stores it. The P4 frame accepts photos, ROMs and firmware
updates this way over USB (`p4/tools/protocol_ping.py … upload FILE`), at about 300 KiB/s
with six chunks in flight. The RP2350 answers it with `Error(UnknownMessage)`; it moves
bulk files through mass-storage mode instead. On the P4, `StartGameReq` with a `/ROMS`
file name as its argument starts that game.

List messages carry no count: each item is a whole body, one after another. Write them with
`body::push_item` and read them with `body::Items` (check `is_malformed()` after the loop).
`decode_body` rejects trailing bytes. Values and paths are length-prefixed byte slices,
copied into fixed arrays on the firmware (over-long ones are rejected) and into `Vec`s on
the host.

### Schema metadata and allocation

`EntityInfoBody<'a, V>` uses a generic variant collection. Firmware serializes its
existing `&[EnumVariant]` table directly; each variant uses `EnumVariantBody` with a
borrowed byte name. GUI deserializes `Vec<EnumVariantBody<'a>>`, then converts the
borrowed names into UI strings. The protocol crate's `alloc` feature enables serde's
host collection support; firmware leaves it disabled.

Display limits remain 63 bytes for group/entity names, 32 variants, 31 bytes per
variant name, 64 bytes per task name, and `FILE_NAME_MAX_LEN` per file name. Schema
and Describe scratch buffers are capped at `MAX_PAYLOAD_SIZE`. A descriptor that
does not fit returns `Error { code: BufferOverflow, id }`; it is never sent as an
empty or partial body. The maximum theoretical descriptor encoding is larger than
one frame, so adding enum variants requires checking that the actual descriptor fits.

### Version

`HelloResp` carries `PROTOCOL_VERSION` (`messages.rs`), which remains **1** by
project decision. Settings, files, and telemetry check Hello before using responses
and reject a different version. Firmware and GUI must be updated together: the
version remains unchanged across this body migration, so it does not distinguish
old and new version-1 layouts.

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
5. Keep `PROTOCOL_VERSION` at 1; update firmware and GUI together.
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
  against a mock device, including schema/Describe shared bodies, oversized-schema
  errors, and writes across sequence wrap, with frames decoded the way GUI decodes them.
- `supren-core/tests/settings_tests.rs`: every core setting descriptor fits one schema frame.
- `supren-core/tests/protocol_io.rs`: exercises the actual GUI transport source without
  linking the GUI. Covers multiple frames in one read, byte-by-byte reads, serial
  timeouts, wrong-sequence replies, logs, corrupt/overlong frames, cancellation,
  queued-command preservation, failed partial writes, sequence wrap, and torn/oversized chunks.
- `cargo xtask no-panic` proves the encoders and decoders, including postcard's serializer
  and deserializer as instantiated in the firmware.

## Host transport and full values

`supren-gui/src/build_panel/protocol_io.rs` shares one reader/writer implementation
between settings, files, and telemetry. The reader retains unconsumed bytes when a
serial read contains multiple frames, preserves partial frames across read timeouts,
and only returns frames matching the outstanding request's sequence. Log frames
are skipped. Telemetry increments its request sequence instead of repeatedly using
0/1, and uses the same buffered reader for successive polls.

Cancellation checks retain one pending command instead of discarding commands from
`try_recv`. Write failures are reported and never trigger a mutation retry.
Settings acknowledgements validate their entity id; malformed schemas, chunks,
instance contexts, file entries, status replies, and completion bodies are rejected.
File listings and telemetry check returned counts before accepting completion.

Both active-settings and instance streams send full `Bytes` values as individual
`GetResp` bodies under the request sequence; scalar values remain batched into
`ValueChunk`. GUI consumes both kinds directly, so profile names are no longer cut
to eight bytes and initial settings load no longer re-fetches byte fields.

## Write semantics and sequence numbers

GUI retries only opening the connection and the Hello handshake. Settings, file,
calibration, and boot-mode mutations are each transmitted once; a timeout reports
failure instead of automatically resending. Settings writes and resets can queue
flash writes or select profiles; file operations, calibration and reboot commands
also have side effects. After a lost response, inspect device state before issuing
another mutation.

`seq` remains an eight-bit response correlation value, not an idempotency key. It may
wrap or be reused. Removed `last_write_seq`: comparing one sequence value could
reject a legitimate write after intervening reads and wrap-around, and did not
provide at-most-once execution or replay the original response. Each received frame
now dispatches once. No retry ring, widened sequence, or session nonce is needed by
the current host. Automatic mutation retries would require a separate design with
request identity, a bounded replay window, and cached responses.

## Limits and proof boundary

- Scalar values in `SetMultiple`, `ValueChunk` and `Event` remain capped at 8 bytes;
  wider `Bytes` settings (up to 64) are sent individually. Frame size stays 256 bytes.
- Postcard varints require up to 3 bytes per `u16` and 5 per `u32`; file/task response
  buffer constants include those maxima. Tests cover maximum integers, display
  limits, short output buffers, every truncated prefix, and trailing input bytes.
- Schema streaming and Describe use 248-byte buffers rather than the old 1,143-byte
  descriptor scratch buffer. Instance streaming needs only `VALUE_RESP_MAX_SIZE`.
- Seven `async fn`s in `session.rs` remain `panic_unproven` until the coroutine
  resume-trap question in `panic-free-progress.md` is settled. Synchronous encoders
  and decoders remain `#[no_panic]`; async proof debt is explicit.

## Decisions and open questions

- postcard bodies over a hand-written layout: chosen because the prover accepts
  postcard's serializer and deserializer, one definition serves both ends, and a new message
  is a struct plus one match arm. A routing layer such as ergot or postcard-rpc was not
  needed for a single PC link; revisit if device-to-device or multi-hop messaging is wanted.
- No capabilities bitmask in `Hello`: with no compatibility to negotiate, the version number
  is enough.
- Is Bluetooth or UART a real near-term transport? If not, the CRC is insurance rather than
  need.

## Completion audit

| Original improvement | Result |
| --- | --- |
| Five remaining manual response bodies | Shared postcard bodies in firmware and GUI; no allocation in firmware |
| Write sequence de-duplication | Removed invalid filter; current host never retries mutations |
| Frame/value limits and stack use | Existing limits preserved; byte values streamed in full; schema scratch reduced |
| Host response handling | Buffered reads, sequence matching, command preservation, and strict body validation |
| Independent value lengths | Inlined synchronous validation replaces panic-producing slices; invalid request/application lengths return protocol errors |
| Synchronous panic proof | Shipping and diagnostics ELF checks pass with zero failing proofs |
| Async panic proof | Seven documented session functions remain deferred to coroutine-aware prover work |

Known implementation gaps above are addressed. Async proof remains explicit debt,
not a claim that every protocol future is proven. The seven session functions are
`send_frame`, `Subs::send_events`, `stream_schema`, `stream_all_settings`,
`flush_value_chunk`, `AppDispatch::set_instance`, and `handle_single_request`.
They cannot be upgraded merely by changing annotations: compiler-generated
resume-after-completion traps and panic-capable external futures remain in scope.

`value_bytes` is an inlined `#[no_panic]` helper for lengths returned separately
from fixed buffers. It replaces existing slicing bounds checks rather than adding
a second validation pass. Oversized Get/Read/default-value callback lengths report
`BufferOverflow`; oversized manually constructed Set/SetInstance lengths report
`OutOfRange`. Invalid streaming lengths send one error and terminate the stream
without sending a malformed value or success completion. Firmware allocation and
protocol version are unchanged.

Validation: `cargo xtask pre-commit` passes, including 67 protocol tests, eight GUI
transport regression tests, full host tests, clean firmware build, both panic-proof
profiles, GUI compilation, lint, unused-dependency, and license checks.

Validation of length-error handling: `cargo xtask pre-commit` passes, including
67 protocol tests and both firmware proof profiles. Release build reports
2.01 MB flash and 260.93 KB RAM versus 2.02 MB / 260.80 KB before this change.
Static RAM grows by approximately 0.13 KB; added async error paths can change
future layout. No firmware allocation or second validation scan is added, but
binary-wide zero-cost or unchanged RP2350 CPU cycles are not claimed.
