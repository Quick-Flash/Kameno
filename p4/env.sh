# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Source this to get cargo + ESP-IDF in the current shell:
#   . p4/env.sh
# Override IDF_PATH beforehand to use another ESP-IDF checkout.
: "${IDF_PATH:=$HOME/esp/esp-idf-v6.1.1}"
export IDF_PATH
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
# openocd-esp32 needs libusb; a user-local copy avoids a system install.
if [ -d "$HOME/.local/opt/libusb/usr/lib/x86_64-linux-gnu" ]; then
    export LD_LIBRARY_PATH="$HOME/.local/opt/libusb/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi
. "$IDF_PATH/export.sh" >/dev/null
