<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Firmware updates

Kameno runs from `ota_0`; the rescue app in the `factory` slot installs
updates. Send a signed build (`kameno-update.bin` from a release) with the
app, the upload page, or `curl --data-binary @kameno-update.bin
'http://<frame>/upload?name=kameno-update.bin'`. Kameno checks it while it is
written to `/UPDATE/KAMENO.BIN` (ESP32-P4 image, chip revision range,
appended SHA-256, Ed25519 signature), marks it `PENDING` and restarts into
the rescue app. The rescue app checks the file again, writes `ota_0`,
verifies the written slot against the file's digest, and boots it; Kameno
then removes the staged image. A rejected or interrupted install leaves the
running Kameno in place, and a power cut while writing resumes on the next
boot (at most 3 attempts).

Signing: CI signs release builds with the `KAMENO_UPDATE_KEY` secret. By
hand: `cargo run -p update-sign --target <host triple> -- sign <in.bin>
<out.bin>` with the key in `~/.config/kameno/p4-update.key` (or
`$KAMENO_UPDATE_KEY`); `-- keygen` makes a key and writes its public half
into `../shared/app-image/src/update_key.rs`, which the firmware and rescue app
compile in. Keep the private key out of the repository; a frame only
accepts files signed with the key it was built with. This is an app-level
signature, not Secure Boot (which would burn eFuses).

Run signing commands from `firmware/`. Preserve signature domain
`supren-p4 update v1` for compatibility with installed frames.
See [factory recovery](hardware/recovery.md).

## Wi-Fi radio (ESP32-C6)

The radio has its own firmware. Send a signed `kameno-radio.bin` like any
update: the app's button for installing a file (phone or PC), the upload page,
or `curl --data-binary @kameno-radio.bin
'http://<frame>/upload?name=kameno-radio.bin'`. It is stored as
`/UPDATE/RADIO.BIN` on the SD card, not in the frame's flash, and Kameno writes
it to the radio. Wi-Fi drops for about a minute.

New radio firmware is on trial: Kameno tells it to stay after two minutes on a
network. Switching the frame off before then, or a stalled link, brings the old
firmware back; send the file again. An image that dies before it can fall back
needs the radio flashed by wire (header H4 inside the frame), so sign only
images built with `tools/radio/build.sh` and tried on a frame.

Factory radio firmware (reports 0.0.0) stops transmitting after a few
megabytes of upload. The radio file is about 1.2 MB; send it soon after
switching the frame on.
