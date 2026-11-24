#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Build (and optionally flash) the ESP32-P4 firmware.
#   p4/build.sh <rev1|rev3> [board] [flash] [port]
#   p4/build.sh rev1                       # CrowPanel 7", chip v1.x
#   p4/build.sh rev1 crowpanel7 flash      # build + flash /dev/ttyUSB0
# rev1 = ESP32-P4 chip revision v1.x, rev3 = v3.x (check with
# `espflash board-info`). Each rev/board pair has its own build directory.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
rev="${1:?usage: build.sh <rev1|rev3> [board] [flash] [port]}"
board="${2:-crowpanel7}"
action="${3:-build}"
port="${4:-/dev/ttyUSB0}"
case "$rev" in rev1|rev3) ;; *) echo "rev must be rev1 or rev3" >&2; exit 2 ;; esac

. "$here/env.sh"
cd "$here/firmware"
build="build-$board-$rev"
defaults="sdkconfig.defaults;sdkconfig.defaults.$rev;sdkconfig.defaults.$board"
args=(-B "$build" -D "SDKCONFIG=$build/sdkconfig" -D "SDKCONFIG_DEFAULTS=$defaults")
if [ "$action" = flash ]; then
    idf.py "${args[@]}" -p "$port" build flash
else
    idf.py "${args[@]}" build
fi
