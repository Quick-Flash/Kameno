#!/bin/sh
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Build and sign the Wi-Fi radio's firmware (see docs/updates.md):
#     tools/radio/build.sh [work directory] [output file]
set -eu
repo=$(cd "$(dirname "$0")/../.." && pwd)
work=${1:-$HOME/dev/c6-hosted}
out=$(realpath -m "${2:-kameno-radio.bin}")
mkdir -p "$work"
[ -d "$work/idf" ] || git clone --depth 1 --branch v5.5.1 --recursive --shallow-submodules https://github.com/espressif/esp-idf.git "$work/idf"
[ -d "$work/hosted" ] || git clone --depth 1 --branch v2.13.1 https://github.com/espressif/esp-hosted-mcu.git "$work/hosted"
git -C "$work/hosted" apply --reverse --check "$repo/tools/radio/one-start.patch" 2>/dev/null ||
    git -C "$work/hosted" apply "$repo/tools/radio/one-start.patch"
"$work/idf/install.sh" esp32c6
(
    . "$work/idf/export.sh"
    cd "$work/hosted/slave"
    [ -f sdkconfig ] || idf.py set-target esp32c6
    idf.py build
)
cd "$repo/firmware"
cargo run -p update-sign --target "$(rustc -vV | sed -n 's/^host: //p')" -- sign "$work/hosted/slave/build/network_adapter.bin" "$out"
