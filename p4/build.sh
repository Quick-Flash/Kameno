#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Build (and optionally flash) the ESP32-P4 firmware.
#   p4/build.sh <rev1|rev3|auto> [board] [flash] [port]
#   p4/build.sh rev1                       # CrowPanel 7", chip v1.x
#   p4/build.sh rev1 crowpanel7 flash      # build + flash on the default UART
#   p4/build.sh auto crowpanel7 flash      # read the chip revision, then build + flash
#   p4/build.sh auto                       # build both revisions
# Each build also builds the rescue app (p4/rescue) for the same revision;
# flashing writes the partition table, rescue app and Supren together.
# rev1 = ESP32-P4 chip revision v1.x, rev3 = v3.x. An image for one does not
# boot on the other. `auto` asks the connected chip (`espflash board-info`).
# Each rev/board pair has its own build directory.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
rev="${1:?usage: build.sh <rev1|rev3> [board] [flash] [port]}"
board="${2:-crowpanel7}"
action="${3:-build}"
default_port=/dev/ttyUSB0
if [ -e /dev/supren-uart0 ]; then
    default_port=/dev/supren-uart0
fi
port="${4:-$default_port}"
case "$rev" in rev1|rev3|auto) ;; *) echo "rev must be rev1, rev3 or auto" >&2; exit 2 ;; esac

if [ "$rev" = auto ]; then
    if [ "$action" != flash ]; then
        "$0" rev1 "$board" build
        exec "$0" rev3 "$board" build
    fi
    info="$(espflash board-info --port "$port" --non-interactive 2>&1)" || {
        echo "$info" >&2
        echo "could not read the chip revision on $port" >&2
        exit 1
    }
    case "$(printf '%s\n' "$info" | sed -n 's/.*esp32p4 (revision v\([0-9]*\)\..*/\1/p')" in
        0|1) rev=rev1 ;;
        3) rev=rev3 ;;
        *) printf '%s\n' "$info" >&2; echo "unknown ESP32-P4 revision on $port" >&2; exit 1 ;;
    esac
    echo "chip on $port: $(printf '%s\n' "$info" | grep -m1 'Chip type') -> $rev"
fi

. "$here/env.sh"
cd "$here/firmware"
build="build-$board-$rev"
defaults="sdkconfig.defaults;sdkconfig.defaults.$rev;sdkconfig.defaults.$board"
args=(-B "$build" -D "SDKCONFIG=$build/sdkconfig" -D "SDKCONFIG_DEFAULTS=$defaults"
      -D "SUPREN_P4_PANEL_70HZ=${SUPREN_P4_PANEL_70HZ:-OFF}"
      -D "SUPREN_P4_FEATURES=${SUPREN_P4_FEATURES:-}")
idf.py "${args[@]}" build

# Update file for the upload page: the image plus an Ed25519 signature
# (p4/rust/update-sign; key in ~/.config/supren, made once with
# `cargo run -p update-sign --target <host> -- keygen` in p4/rust).
host="$(rustc -vV | sed -n 's/^host: //p')"
if (cd "$here/rust" && cargo run -q -p update-sign --target "$host" -- \
        sign "$here/firmware/$build/supren_p4.bin" "$here/firmware/$build/supren_p4.signed.bin"); then :; else
    echo "warning: no signed update file; the frame refuses unsigned uploads" >&2
fi

# The rescue app (factory slot) is built for the same chip revision; its
# build also produces the partition table the device gets (partitions.csv).
rescue="$here/rescue/build-$rev"
(cd "$here/rescue" && idf.py -B "build-$rev" -D "SDKCONFIG=build-$rev/sdkconfig" \
    -D "SDKCONFIG_DEFAULTS=sdkconfig.defaults;../firmware/sdkconfig.defaults.$rev" build)

if [ "$action" = flash ]; then
    # Bootloader and Supren (ota_0) from this build; the partition table and
    # rescue app from the rescue build. otadata is left alone, so a board
    # that already runs Supren keeps booting it; on a blank otadata the
    # rescue app boots first and selects ota_0.
    mapfile -t lines < "$build/flash_args"
    files=()
    for line in "${lines[@]:1}"; do
        case "$line" in
            *partition-table.bin|*ota_data_initial.bin) ;;
            *) read -r offset file <<< "$line"; files+=("$offset" "$build/$file") ;;
        esac
    done
    # shellcheck disable=SC2206  # the first line is esptool options
    options=(${lines[0]})
    python -m esptool --chip esp32p4 -p "$port" -b 460800 --before default-reset --after hard-reset \
        write-flash "${options[@]}" \
        0x8000 "$rescue/partition_table/partition-table.bin" \
        0x10000 "$rescue/supren_rescue.bin" \
        "${files[@]}"
fi
