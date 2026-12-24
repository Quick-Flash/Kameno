<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Kameno companion (Android and desktop)

A Rust app on [zgui](https://github.com/Quick-Flash/zgui) for the ESP32-P4
frame:

- **Frame:** connects to the frame used last by itself, or to the only one
  on the phone's Wi-Fi (it asks every address of the /24), and keeps trying
  while there is none. To set up a new frame it joins the frame's own
  hotspot (Android asks once; the app's sockets are bound to that network)
  and shows the networks the frame sees, to pick one.
- **Send:** photos, each placed for the frame's 1024x600 screen in an
  editor (turned upright from EXIF, drag and pinch to choose the crop,
  turn, or show the whole photo over a blurred copy; "Send all" uses the
  automatic placement) and sent as a baseline JPEG,
  into an album if you choose one; pictures shared from the phone's gallery
  arrive here too,
  Game Boy/NES ROMs, and signed firmware (`kameno-update.bin`, checked
  with the frame's own `app-image` code before sending; the frame installs
  it and restarts).
- **Videos:** any video, converted here for the frame and then sent: 1024x600
  Motion JPEG with plain sound, at most 30 pictures a second (`core/video`).
  A phone uses its own decoders; a computer needs `ffmpeg` and `ffprobe` on
  the `PATH`. They are in the Photos tab, among the photos, as on the frame.
- **Recipes:** from a link, pasted text, or photos of a card or a book page
  (handwritten too), sorted into ingredients and steps to check before saving.
  Photos are read on the device; the reader (86 MB) is downloaded the first
  time. On a phone, share a page from the browser to the app.
- **Settings:** the frame's settings over the Supren protocol (TCP 5155),
  using the same schema model as `supren-gui` (`kameno-settings-model`).

No Java of its own: zgui's prebuilt `ZguiActivity` loads the Rust library.

On a computer it is the same app, with these differences: files come from the
system's file dialog, the mouse wheel zooms a photo, and to set up a new frame
you join its hotspot yourself in the network settings.

## Build for a Linux computer

Needs the zgui checkout next to this repository (see below) and a GPU driver
with Vulkan. This builds it and adds "Kameno" to the app menu:

```sh
p4/companion/install-desktop.sh
```

## Build for Android

Needs Android SDK Platform 35, Build-Tools 35.0.0, NDK 28.2 (in
`~/Android/Sdk` or `ANDROID_HOME`), a JDK 17 and the zgui checkout next to
this repository (`../zgui`: Quick-Flash/zgui, branch
`supren/android-wifi-ble`).

```sh
p4/companion/package.sh release
adb install -r p4/companion/target/release/apk/kameno-companion.apk
```

Host tests and a command-line client of the same code, for a frame on the
network:

```sh
cd p4/companion
cargo test --no-default-features
cargo run --no-default-features --example frame-cli -- 192.168.1.20 settings
# Photos for copying to the card by hand, placed as the app does:
cargo run --no-default-features --example frame-cli -- prepare ~/Pictures/trip out/
```

Firmware updates only install when signed with the key the app and the
frame were built with (`app-image/src/update_key.rs`).
