#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# One-time move of a board from the first P4 layout (Supren in `factory`,
# settings at 0x710000) to the update layout in firmware/partitions.csv
# (rescue app in `factory`, Supren in `ota_0`, settings at 0xff0000), over
# UART. Settings are copied across; otadata is reset, so the first boot runs
# the rescue app, which selects Supren.
#   p4/tools/migrate-ota-layout.sh <rev1|rev3> [board] [port]
# Build first (p4/build.sh <rev> <board>).
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
rev="${1:?usage: migrate-ota-layout.sh <rev1|rev3> [board] [port]}"
board="${2:-crowpanel7}"
port="${3:-/dev/supren-uart0}"
[ -e "$port" ] || port=/dev/ttyUSB0
. "$here/env.sh"
build="$here/firmware/build-$board-$rev"
rescue="$here/rescue/build-$rev"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
esptool=(python -m esptool --chip esp32p4 -p "$port" -b 460800)

# The board's current table decides where its settings are.
"${esptool[@]}" --after no-reset read-flash 0x8000 0xc00 "$work/table.bin" >/dev/null
python "$IDF_PATH/components/partition_table/gen_esp32part.py" "$work/table.bin" > "$work/table.csv" 2>/dev/null
cat "$work/table.csv"
old="$(awk -F, '$1 ~ /^storage/ {gsub(/ /, "", $4); print $4}' "$work/table.csv")"
case "$old" in
    0xff0000|16711680|0xFF0000) echo "already on the update layout; use p4/build.sh $rev $board flash"; exit 0 ;;
    "") echo "no storage partition found; settings start from defaults" ;;
    *) "${esptool[@]}" --after no-reset read-flash "$old" 0x10000 "$work/settings.bin" >/dev/null
       echo "saved settings from $old" ;;
esac

mapfile -t lines < "$build/flash_args"
# shellcheck disable=SC2206  # the first line is esptool options
options=(${lines[0]})
files=()
for line in "${lines[@]:1}"; do
    case "$line" in
        *partition-table.bin) ;;
        *) read -r offset file <<< "$line"; files+=("$offset" "$build/$file") ;;
    esac
done
if [ -f "$work/settings.bin" ]; then
    files+=(0xff0000 "$work/settings.bin")
fi
"${esptool[@]}" --before default-reset --after hard-reset write-flash "${options[@]}" \
    0x8000 "$rescue/partition_table/partition-table.bin" \
    0x10000 "$rescue/supren_rescue.bin" \
    "${files[@]}"
echo "migrated: first boot runs the rescue app, which then boots Supren"
