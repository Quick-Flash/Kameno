<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Kameno companion (Android)

A Rust app on [zgui](https://github.com/Quick-Flash/zgui) for the ESP32-P4
frame:

- **Frame:** finds frames by their BLE beacon (`p4/rust/frame-beacon`),
  joins a frame's own hotspot when it has no Wi-Fi details (Android asks
  once; the app's sockets are bound to that network), or takes an address.
- **Send:** photos, each placed for the frame's 1024x600 screen in an
  editor (turned upright from EXIF, drag and pinch to choose the crop,
  turn, or show the whole photo over a blurred copy; "Send all" uses the
  automatic placement) and sent as a baseline JPEG,
  Game Boy/NES ROMs, and signed firmware (`supren_p4.signed.bin`, checked
  with the frame's own `app-image` code before sending; the frame installs
  it and restarts).
- **Settings:** the frame's settings over the Supren protocol (TCP 5155),
  using the same schema model as `supren-gui` (`supren-settings-model`).

No Java of its own: zgui's prebuilt `ZguiActivity` loads the Rust library.

## Build

Needs Android SDK Platform 35, Build-Tools 35.0.0, NDK 28.2 (in
`~/Android/Sdk` or `ANDROID_HOME`), a JDK 17 and the zgui checkout next to
this repository (`../zgui`, branch `supren/android-wifi-ble` until it is
pushed).

```sh
p4/companion/package.sh release
adb install -r p4/companion/target/release/apk/supren-companion.apk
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
