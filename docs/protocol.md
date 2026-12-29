<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Protocol link

The device serves the Supren protocol (`kameno-protocol`)
on two links:

- **USB:** USB-Serial-JTAG on the board’s USB port.
- **TCP port 5155** once Wi-Fi is up; the upload page is on port 80.

`tools/protocol/protocol_ping.py` checks either link: `tools/protocol/protocol_ping.py /dev/ttyACM0`
or `tools/protocol/protocol_ping.py tcp:<device-ip>`; add `ls /PHOTOS` to list a
directory, `settings` to run the settings load (schema, values, profiles),
or `settings slide_seconds=12` to also set, sync and read back. The frame
serves Hello, telemetry, settings (schema, get/set, instances, defaults,
sync, reset), subscriptions, and SD file list, create-directory, rename and
delete requests.

Over USB, a `FileUploadReq` with offset 0 and no data opens a bare upload:
after the `FileUploadResp`, the host sends the file's `total` bytes as they are,
and a second `FileUploadResp` reports whether it was stored.
`tools/protocol/ps1_upload.py` sends PS1 games this way.

## Wire format

Transport over USB and TCP uses one frame per COBS block, zero delimiter.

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

[Message bodies](../shared/protocol/src/body.rs) use postcard encoding.
[Runtime handlers](../firmware/runtime/src/network/protocol.rs) serve both links.
The [companion client](../companion/src/core/link.rs) sends requests.
