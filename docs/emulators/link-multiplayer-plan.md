<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Game link multiplayer plan

Goal: link two frames for GB/GBC/GBA multiplayer, starting with USB Game Boy
link support.

## 1. Port Supren’s USB link transport

- Review Supren’s host/device tasks, framing, and Game Boy link timing.
- Port required transport and protocol behavior into Kameno.
- Keep emulator link state independent of USB transport.

## 2. Add USB device role

- Kameno’s USB-A OTG port currently runs as host. Its USB-C “USB” port is
  USB-Serial-JTAG, not the general USB device endpoint needed here.
- Implement device mode on the USB-A OTG controller, plus host/device role
  selection in the game UI.
- One frame runs host role; the other runs device role.

## 3. Connect the frames

- Connect USB-A on frame A to USB-A on frame B with a data cable and a
  host-to-device power arrangement.
- Prevent the cable from tying both frames’ 5 V VBUS outputs together. Host
  supplies VBUS to device; share ground and USB data lines.
- Do not use USB-UART ports: each CH343 bridge presents a USB device, so a
  direct connection joins two USB devices without a host.

## 4. Connect transport to emulator

- Deliver incoming link messages to GB serial emulation at the required
  emulated time.
- Send outgoing serial messages to peer over USB.
- Handle disconnects, timeouts, role changes, and leaving the game.

## 5. Validate in stages

- Verify USB enumeration and bidirectional packet exchange between frames.
- Test GB link exchange in trading and battle games.
- Measure timing and frame pacing; fix synchronization as needed.
- Add GBC and GBA after their serial modes have matching emulator support.
  Supren’s GB link path alone does not provide GBA multiplayer.

## 6. Document frame use

- Document cable requirements, host/device selection, supported systems, and
  timing limits in setup docs.
