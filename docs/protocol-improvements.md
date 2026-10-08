# Protocol improvements

Status: proposal. The wire format may break freely at this stage (firmware and host
`supren-gui` ship together), so this is one planned "v2" rather than a compatibility
exercise.

## Where we are

`supren/crates/supren-protocol` is a COBS-framed request/response protocol over USB CDC:

- Frame: `[msg_type, seq, len_lo, len_hi, payload...]`, COBS encoded, zero delimiter.
  `MAX_FRAME_SIZE` is 256, so payloads are at most 250 bytes.
- Typed `Request` and `Response` enums in `messages.rs`, translated to and from bytes by
  about 700 lines of hand-written `encode_*` / `decode_request` in `codec.rs`.
- Self-describing settings: the device streams a schema (`GroupInfo`, `EntityInfo`
  descriptors with type, limits, enum names, group), and `Hello` carries a schema hash.
  The host builds its UI from that. This is the most valuable part and stays.
- Streaming responses (`GetSchema`, `GetAllSettings`), subscriptions, mass-storage and file
  operations.
- The crate is under the no-panic policy (`panic-policy.toml`), with seven `async fn`s in
  `session.rs` marked `panic_unproven`.

## Problems

1. **Hand-written codec.** Every message needs an encoder, a decoder and a test, and the
   host must mirror each by hand. Six functions needed fixes just to become panic-free.
2. **No integrity check.** Fine over USB CDC, not over Bluetooth or UART.
3. **Fixed limits.** 250-byte payloads; scalar values travel as 8 bytes (`[u8; 8]` in
   `SetMultiple` and `ValueChunk`); bytes-typed settings go up to 64.
4. **Weak write de-duplication.** `last_write_seq` is one `Option<u8>`: it only catches an
   immediate resend of the same sequence number, and we have not written down which writes
   need it.
5. **No protocol version.** Only the schema hash, which says the settings changed but not
   that the framing or message set did.

## Proposed changes

### 1. Version and capabilities in `Hello`

Add `protocol_version: u16` and a `capabilities: u16` bitmask to the `Hello` response. The
host refuses an unknown major version and enables optional features (CRC, larger frames)
from the bitmask. Cheap, and every later change can hang off it.

### 2. Frame checksum

Append a CRC-16 (CCITT-FALSE) over `msg_type, seq, len, payload` before COBS encoding;
`decode_frame` drops frames that fail it. A 256-entry `u16` table indexed by `u8` needs no
bounds check. The 2 bytes come out of the payload budget, so `MAX_PAYLOAD_SIZE` goes
250 -> 248 unless buffers grow. Make it unconditional in v2; no negotiation needed while we
can break the format.

### 3. Derive the message bodies with postcard

Replace the hand-written `codec.rs` with `serde` + `postcard` on the existing `Request` and
`Response` enums. `postcard::to_slice` and `from_bytes` return `Result`, which suits the
prover. Changes this needs:

- Replace fixed arrays over 32 elements (`[u8; 64]`, `[(u16, u8, [u8; 8]); 16]`) with
  `heapless::Vec` or length-prefixed slices; serde does not derive for large arrays.
- Keep the frame header, COBS and `seq` as they are; only the payload encoding changes.
- Move the host (`supren-gui`) onto the shared types in the same change, deleting its
  hand-written response decoding.
- Keep the schema descriptors (`SettingDescriptor`) as a separate, deliberately stable
  layout, since they carry UI metadata and are the contract the host builds from.
- The host links the same message types, so there is one definition of the protocol.

**Spike first (about half a day):** convert one request and one response, run
`cargo xtask no-panic`, and check that postcard's deserializer adds no panic sites to the
checked path. If it does, fall back to a thin hand-written cursor reader/writer over the
same enums, which still removes the per-message boilerplate.

### 4. Write de-duplication

Decide what it protects against, then fix that:

- If the host retries a write after a timeout and the write already applied, an idempotent
  write (`Set` to a value) is harmless to repeat; drop the check for those.
- For writes that are not idempotent (`Reset`, anything that toggles or increments), keep a
  small ring of recent `(seq, response)` pairs so a retry gets the same answer without
  re-applying, and widen `seq` to `u16` (or add a session nonce in `Hello`) so wrap-around
  cannot collide.

Needs one decision from us: which requests count as non-idempotent. List them in
`messages.rs` next to the enum.

### 5. Limits

Leave the 8-byte scalar value alone: wider values are already `Bytes` settings up to 64.
Raise `MAX_FRAME_SIZE` only when a feature needs it, and measure first: `dispatch_request`
already has a 13-16 KB frame (`docs/stack-budget.md`) and the frame buffers live on it.

## Order of work

1. Postcard spike (decides how step 3 is done).
2. `Hello` version and capabilities, CRC-16, `seq` change: one wire break, one commit.
3. Convert messages to postcard in groups (settings, schema, files, subscriptions), each
   with a round-trip test shared by firmware and host.
4. Write de-duplication once the idempotent list exists.
5. Delete `codec.rs` when nothing uses it.

## Panic-policy notes

- New code stays `#[no_panic]` in `supren-protocol/src`; the prover is the test.
- The `async fn`s in `session.rs` stay `panic_unproven` until the coroutine resume-trap
  question in `panic-free-progress.md` is settled; keep their bodies to awaiting and
  forwarding, with parsing and validation in synchronous `#[no_panic]` helpers.
- Any frame or message decoder must return an error on malformed input, never index.
  Add a differential or fuzz-style test for each new decoder, as `frame.rs` does for
  `cobs_decode_in_place`.

## Open questions

- `supren-gui` already speaks the protocol, but shares only `frame` and `MessageType` and
  `CalibrationTarget` with the firmware: `files_panel/protocol.rs` (539 lines),
  `settings/protocol.rs`, `telemetry.rs` and `spawn_task.rs` decode responses by hand. Step 3
  would replace those with the shared `Response` type. How much of that decoding can be
  deleted is worth measuring before committing to the postcard route.
- Is Bluetooth or UART a real near-term transport? If not, the CRC is insurance rather than
  need.
- Do we want device-to-device or multi-hop messaging later? If so, revisit ergot or
  postcard-rpc then; nothing above blocks adopting them.
