<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Kameno companion (Android and desktop)

A Rust app on [zgui](https://github.com/Quick-Flash/zgui) for the ESP32-P4
frame:

- **Home:** what the frame shows now, with its clock, brightness, volume, the
  song and a button for sleep. It connects to the frame used last by itself,
  or to the only one on the phone's Wi-Fi (it asks every address of the /24),
  and keeps trying while there is none.
- **Photos:** those on the frame, and its albums. Select some to delete them or
  put them in an album. New ones are placed for the frame's 1024x600 screen
  (turned upright from EXIF, drag and pinch to choose the crop, turn, or show
  the whole photo over a blurred copy) and sent as a baseline JPEG; pictures
  shared from the phone's gallery arrive here too. Videos are converted here,
  then sent: 1024x600 Motion JPEG with plain sound, at most 30 pictures a
  second (`core/video`). A phone uses its own decoders; a computer needs
  `ffmpeg` and `ffprobe` on the `PATH`.
- **Music** and **Games:** play one on the frame, and sort them into playlists
  and groups; one can be in several. Games accepts Game Boy, NES, GBA,
  SNES (`.sfc`, `.smc`) and PICO-8 files, individually or in ZIPs. The app,
  CLI and frame upload page unpack stored or Deflate ZIPs locally and send
  each game separately. Folder names and unrelated files are skipped.
  Use distinct filenames within each archive.
  For PS1, select a single-track MODE2/2352 CHD without pregap in Games.
  Android and desktop decode it during upload, sending the image as `.img`
  followed by its `.cue` sheet. This needs PS1 firmware and a seekable file.
- **Recipes:** from a link, pasted text, or photos of a card or book pages
  (handwritten too): front, back and every page become one recipe, without
  page numbers, ads and stories. Lines that may be misread are marked in the
  editor, with other readings of the word to tap and the photos to compare. Photos are read on the device; the reader
  (1.9 GB, up to 1.4 GB of memory) is downloaded the first time. Photos of the
  meal go with it. On a phone, share a page from the browser to the app. The parts of
  a dish (dough, filling, frosting) stay apart.
- **Settings:** the frame's settings over the Supren protocol (TCP 5155), using
  the same schema model as `supren-gui` (`kameno-settings-model`), its Wi-Fi,
  its updates (signed firmware is checked with the frame's own `app-image` code
  before sending), the app's own (on a phone it downloads the APK, checks it and
  opens Android's installer), and light or dark for the app. To set up a new frame it
  joins the frame's own hotspot (Android asks once) and shows the networks the
  frame sees, to pick one.

What the frame does now (`GET /now`) and the buttons for it (`POST /do`) need a
frame with firmware that has them (`runtime/src/upload.rs`); with older
firmware the app leaves them out, and groups of games too.

No Java of its own: zgui's prebuilt `ZguiActivity` loads the Rust library.

On a computer it is the same app, with these differences: files come from the
system's file dialog, the mouse wheel zooms a photo, and to set up a new frame
you join its hotspot yourself in the network settings.

## Build for a Linux computer

Needs the zgui checkout next to this repository (see below) and a GPU driver
with Vulkan. This builds it and adds "Kameno" to the app menu:

```sh
companion/install-desktop.sh
```

## Save for later

While disconnected, use **Add** in Photos, fit the picture, then choose
**Save for later**. In Recipes, **Save** keeps the recipe and attached meal
photos on this device. Saved items survive app restarts. Photos are stored
as fitted JPEGs. Keep originals separately for future cropping.

After connecting, open Photos or Recipes and tap **Send to frame** to send
all saved items in that tab. Each local copy is removed after the frame
confirms its files. If sending stops, reconnect and tap again. Saved photos
go into the main collection and can be added to albums afterwards.

## Build for Android

Needs Android SDK Platform 35, Build-Tools 35.0.0, NDK 28.2 (in
`~/Android/Sdk` or `ANDROID_HOME`), a JDK 17 and the zgui checkout next to
this repository (`../zgui`: Quick-Flash/zgui, branch
`supren/android-wifi-ble`).

```sh
companion/package.sh release
adb install -r companion/target/release/apk/kameno-companion.apk
```

Host tests and a command-line client of the same code, for a frame on the
network:

```sh
cd companion
cargo test --no-default-features
cargo run --no-default-features --example frame-cli -- 192.168.1.20 settings
# Photos for copying to the card by hand, placed as the app does:
cargo run --no-default-features --example frame-cli -- prepare ~/Pictures/trip out/
```

Firmware updates only install when signed with the key the app and the
frame were built with (`../shared/app-image/src/update_key.rs`).

## Recipe photo benchmark

From `companion`, run `python3 examples/bench-recipes.py` with ImageMagick
7 and DejaVu fonts installed. Five synthetic photos cover two printed recipes.
Each run checks complete recipe text and reports elapsed time per photo,
including model loading. First run downloads about 1.93 GB to the system
temporary directory before timing starts. Repeat with cached models and
sorter prompt for comparable timings. These cases do not measure handwriting.
