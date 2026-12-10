<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Factory flash backups

## Waveshare ESP32-P4-WIFI6-Touch-LCD-7B

- File: `waveshare7b-factory.bin` (not in git: keep a copy somewhere safe).
- Chip ESP32-P4 rev v3.2, 32 MB flash, MAC e8:f6:0a:ec:20:6d.
- Read 2026-12-10 with espflash 4.7.0 over USB-Serial-JTAG:
  `espflash read-flash --chip esp32p4 --port <jtag> 0 0x2000000 <file>`
- Read twice; both reads identical.
  SHA-256 `39da675c27cd075756d47558851aae009abde72ddef4a62e7e69ecf3b3cbbcce`.
- Restore: `espflash write-bin --chip esp32p4 --port <jtag> 0 waveshare7b-factory.bin`
