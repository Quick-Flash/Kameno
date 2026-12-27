<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Kameno on ESP32-P4

Pure Rust on esp-hal and Embassy (no ESP-IDF), for the Waveshare
ESP32-P4-WIFI6-Touch-LCD-7B (chip v3). Plan: `PLAN.md`. The earlier ESP-IDF
build for the Elecrow CrowPanel 7" (chip v1.3) is frozen on the
`crowpanel-idf` branch. See the [emulator expansion plan](../docs/p4-emulator-expansion.md)
for GBA, PICO-8 and additional systems.

```
p4/
  rust/                    Rust workspace (riscv32imafc, nightly + build-std)
    kameno-p4/             the firmware binary; partitions.csv, linker hooks
    kameno-rescue/         the rescue app (factory slot): installs a staged
                           update from SD, then boots Kameno
    platform-p4/           board drivers: panel, touch, SD, audio, Wi-Fi (C6
                           over SDIO), DMA2D/PPA/JPEG, battery, OTA
    kameno-app/             the application: screens, photos, music, games,
                           upload page, protocol
    frame-ui/              the touch UI's drawing and screens (host-tested)
    scaled-jpeg/           baseline JPEG at 1/2, 1/4, 1/8 size (host-tested)
    app-image/ update-sign/  update image checks and signing (host-tested)
    hid-gamepad/ frame-beacon/ frame-settings/ frame-video/ image-meta/  (host-tested)
    kameno-gba/ kameno-pico8/  emulators
    kameno-pie/            pixel loops on the P4's vector instructions
  companion/               the Android app (zgui): see its README
  updater/                 web page that sends the newest build to a frame;
                           app/: the app's downloads (Settings > App)
  tools/                   protocol_ping.py, prof_symbolize.py, WSL USB
```

## Setup (once)

1. Rust: `rustup` (the pinned nightly in `rust/rust-toolchain.toml` installs
   itself on first build) and `espflash`.
2. Serial access on Linux uses the `dialout` group. Under WSL, share both
   USB ports once with `usbipd bind --busid <id>` from an administrator
   PowerShell. Plug in both ports, then run these commands from the
   repository in WSL.

   ```sh
   powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(wslpath -w "$(realpath p4/tools/wsl-usb.ps1)")" -Install
   sudo bash p4/tools/install-wsl-serial-rules.sh
   ```

## Build and flash

```sh
cd p4/rust
cargo kameno            # the firmware
cargo rescue            # the rescue app
espflash flash --chip esp32p4 --flash-mode qio --flash-freq 80mhz \
  --partition-table kameno-p4/partitions.csv --target-app-partition ota_0 \
  target/riscv32imafc-unknown-none-elf/release/kameno-p4
```

Flash over the UART port (CH343); its log shows boot messages and panics.
`KAMENO_BUILD=<n>` sets the build number the frame and the app show.

Host tests of the hardware-free crates: the list CI runs, in
`.github/workflows/ci.yml` ("Host tests").

Cargo features for `kameno-app`: `sched-probe` runs the scheduler
measurement probe instead of the app; `update-selftest` uploads the running
(unsigned) image once and checks that it is refused; `gba-jit` runs GBA
games through the ARM/Thumb-to-RISC-V block translator (see
`docs/p4-emulator-expansion.md`).

## Firmware updates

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
into `app-image/src/update_key.rs`, which the firmware and rescue app
compile in. Keep the private key out of the repository; a frame only
accepts files signed with the key it was built with. This is an app-level
signature, not Secure Boot (which would burn eFuses).

## Wi-Fi

The frame's Wi-Fi screen (tap the line under "Kameno" on Home) shows whether
it is connected, or why not. A frame without a network it knows in reach makes
its own, `Kameno` with password `kameno-photos`: scan the code on that screen
with a phone's camera. The phone then opens the setup page by itself
(otherwise `http://192.168.4.1/`); choose a network there and it says at once
whether the password was right. The Kameno app does the same with "Set up a
new frame". If your phone asks about a network without internet, stay on it.
The frame remembers the last five networks. It changes between them and its
own without a restart, and while nobody has used it for 5 minutes tries the
known ones every minute. `http://192.168.4.1/files` sends files without any
other network.

A development build can carry a default network instead, read at build
time: `KAMENO_WIFI_SSID=... KAMENO_WIFI_PASSWORD=... cargo kameno`. Never
publish such a build.

## Clock

Settings, "Clock on photos" shows the time and date over the slideshow and
its videos, in the time zone chosen there (US zones and UTC). The frame asks
`pool.ntp.org` over the home Wi-Fi at start and every 12 hours; on its own
network it has no time and shows no clock.

## Weather

Settings, "Weather on photos": Off or On, and Place to type a town or ZIP
code (or set
`weather_place` with `protocol_ping.py TARGET settings weather_place=...`).
A picture of the sky, the temperature (Fahrenheit) and today's high and low
then show in the lower right corner, on videos too. When rain, snow or a storm is due in the
next 12 hours, its picture and the hour it starts show too. All is
renewed every 15 minutes from [Open-Meteo](https://open-meteo.com), over plain
HTTP: the place goes to them unencrypted, and nothing is sent while no place is
set.

## Game controllers

Plug one into the USB-A port, or two through a USB hub (not a hub behind
another), on their cables. The first one found is player 1, the next player 2,
in NES and PICO-8 games for two; Game Boy and GBA games have one player, as
link cables are not emulated. Known are the Switch Pro
Controller, Xbox, or a USB gamepad that describes itself (HID: most others,
such as PowerA's wired Switch pads and PlayStation 4/5). Settings,
Controller shows each control of the one used last lit while held, and changes which button it is
on; the frame remembers this per controller model (the last six). The D-pad
and left stick always steer.

In a game, Home on the pad, or Select and Start together, opens the game's
menu, and the game waits: brightness, volume, the colors of black and white
Game Boy games, the size of a GBA picture, and the ways to Games and Home.
Home again returns to the game, from any screen; without a game it goes to
the Home screen.

Everywhere else the D-pad or stick moves a ring from control to control, A
presses the one in it, and B goes back. On a slider, the directions along it
change it. Over a photo, left and right turn to the next one, A shows the
controls, and B leaves. The first press after a touch only shows the ring.
In Settings, Controller, the buttons only light up: hold B for a second to
go back, and touch the screen to change them.

Pressing anything on the controller clears the screen down to the game. Tap
the screen for the menu buttons (Home, Games, and Controls for touch
controls); they go away again after four seconds.

## SD card

Without a card at start, the frame looks for one every 2 s. Changing cards
while it runs needs a restart.


The app and the upload page put files here; copying them by hand works too.

- `/PHOTOS`: JPEGs, and videos: `.avi` files as the Kameno app makes them
  from any video (`p4/companion`; `frame-video` describes the format).
  Others don't play: the chip decodes JPEG, not H.264. A folder in it is an
  album. An `.album` file is an album too: a text file naming files in
  `/PHOTOS`, one path a line (`beach.jpg`, `Trip/day1.jpg`), so one photo
  can be in many albums. The frame makes and changes `.album` files
  (tap a photo, then Album); it leaves folders as they are.
- `/MUSIC`: MP3s. A folder in it is a playlist, and so is an `.m3u` file
  naming songs in `/MUSIC`, one path a line (`#` lines are skipped). The
  frame's Playlists screen makes and changes these files.
- `/RECIPES`: `.txt` recipes (format: `frame-ui/src/screens/recipes.rs`).
  A note `Tags: dinner, quick` under the title puts it under those tags
  in the list; the frame can make tags and tick recipes for them. A dish made
  of parts names each on its own line, ending in a colon and without a list
  mark, above its ingredients and above its steps (`Dough:`, `Frosting:`):
  while cooking, the frame has a tab for each.
  Pictures of a recipe sit next to it, named after its file:
  `Lasagna.jpg`, `Lasagna_2.jpg` for `Lasagna.txt` (the app makes them
  1024x600). The first is the recipe's tile in the list; tap the picture
  in the quick look, or Photos while cooking, to see them all.
- `/ROMS`: games. A `.group` file here is a group of them for the Games screen:
  a text file naming files in `/ROMS`, one a line. "+ New group" and "Change"
  on that screen write these files. GBA uploads accept
  up to 32 MiB. Above 16 MiB, Kameno keeps the first MiB directly readable
  and compresses the rest in 32 KiB pages at launch. Games that compress
  poorly can still exceed available PSRAM. PICO-8 carts that a game loads go in a folder named like
  the game: `/ROMS/snekburd/snekburd_2.p8.png` for `/ROMS/snekburd.p8.png`.

## Protocol link

The device serves the Supren protocol (`kameno-protocol`)
on two links:

- **USB:** the OTG USB-C port enumerates as a CDC-ACM serial device when
  plugged into a PC or phone.
- **TCP port 5155** once Wi-Fi is up; the upload page is on port 80.

`tools/protocol_ping.py` checks either link: `p4/tools/protocol_ping.py /dev/ttyACM0`
or `p4/tools/protocol_ping.py tcp:<device-ip>`; add `ls /PHOTOS` to list a
directory, `settings` to run the settings load (schema, values, profiles),
or `settings slide_seconds=12` to also set, sync and read back. The frame
serves Hello, telemetry, settings (schema, get/set, instances, defaults,
sync, reset), subscriptions, and SD file list, create-directory, rename and
delete requests.
