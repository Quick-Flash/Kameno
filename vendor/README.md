<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Patched firmware dependencies

[Cargo overrides](../firmware/Cargo.toml) select these local forks.

- [embassy-executor](embassy-executor/PATCHES.md) supports dual-core task scheduling.
- [embassy-sync](embassy-sync/PATCHES.md) provides RAM-resident synchronization.
- [esp-hal](esp-hal) includes instruction cache synchronization for translated code and DSI display recovery.

Host-only [emulator references](../tools/emulators/reference) are pinned by
[checksums](../tools/emulators/sources.sha256.json).
