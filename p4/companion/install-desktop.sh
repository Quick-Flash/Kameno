#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Build the companion for this Linux computer and put it in the app menu.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
cargo build --release --locked
install -Dm755 "${CARGO_TARGET_DIR:-target}/release/kameno-companion" "$HOME/.local/bin/kameno-companion"
# Named as the window's application id, so the desktop matches the two.
share="${XDG_DATA_HOME:-$HOME/.local/share}"
entry="$share/applications/dev.kameno.companion.desktop"
install -Dm644 ../updater/app/icon.svg "$share/icons/hicolor/scalable/apps/dev.kameno.companion.svg"
install -Dm644 /dev/stdin "$entry" <<END
[Desktop Entry]
Type=Application
Name=Kameno
Comment=Photos, games, music and settings for the Kameno frame
Exec="$HOME/.local/bin/kameno-companion"
Icon=dev.kameno.companion
Categories=Utility;
END
echo "Installed: $entry"
