#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

set -euo pipefail
if [[ ${EUID} != 0 || ! ${SUDO_USER:-} =~ ^[a-z_][a-z0-9_-]*$ ]]; then
    echo "Run with sudo from your WSL user account." >&2
    exit 1
fi

cat > /etc/udev/rules.d/70-supren-crowpanel.rules <<RULES
SUBSYSTEM=="tty", KERNEL=="ttyUSB*", ATTRS{idVendor}=="1a86", ATTRS{idProduct}=="7522", OWNER="${SUDO_USER}", MODE="0660", SYMLINK+="supren-uart0"
SUBSYSTEM=="tty", KERNEL=="ttyACM*", ATTRS{idVendor}=="303a", ATTRS{idProduct}=="4001", ATTRS{serial}=="123456", OWNER="${SUDO_USER}", MODE="0660", SYMLINK+="supren-usb"
RULES
udevadm control --reload-rules
udevadm trigger --action=add --subsystem-match=tty --sysname-match='ttyUSB*' --sysname-match='ttyACM*'
udevadm settle
