<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Game link

Links the Game Boy (Color) or GBA games of two frames, as a link cable would:
over a USB cable between them, or over Wi-Fi.

## Use

1. Connect the frames, either way. With both, the cable is used, and Wi-Fi
   takes over if it is pulled.
   - A USB-A to USB-A cable between the USB-A ports. Best is one without the
     5 V wire: both ports supply 5 V, and it is not verified that the ports'
     switches keep one frame from feeding the other.
   - The same Wi-Fi network. Not a frame's own "Kameno" network, nor one
     whose router keeps devices apart (guest networks often do).
2. Start the game on both frames: two Game Boy games or two GBA games.
3. In the game's menu, set Link cable to On, on both. It says "Linked to the
   other frame" once they found each other.

The setting holds until the frame restarts. Over the cable, a partner not
heard for 2 s is gone; the game goes on as with the cable pulled, and links
again by itself. On Wi-Fi both games stand still for up to 45 s, as a frame's
Wi-Fi may need a restart (see Limits), and then go on where they were.
Two frames link; a third one stays out. Which GBA is player 1 is chance.

While the link is on, a controller on the USB-A port may take a few seconds
to be found.

## How it works

- `kameno_link` finds the partner by broadcast and delivers messages in
  order, once each, over a network that loses some. Its datagrams go over
  the USB cable, or to UDP port 5156. `runtime/src/games/link.rs` joins it to
  the running game.
- `hardware/esp32p4/src/cable.rs`: one end of a USB cable has to be the
  device. With the link on and nothing plugged in, a frame takes turns
  between host and device for random times, until one finds the other. They
  exchange packets through two interrupt endpoints at 480 Mbit/s.
- Game Boy (`kameno_gb::link`): a master's transfer stays open until the
  partner's byte arrives. Both games run at most 2 frames apart, and one that
  sent a byte waits for the answer: Pokémon gives each step a number of
  frames, and hangs or trades rubbish if the two drift apart. Each byte also
  tells how long its machine ran since the last one, so that two bytes do not
  reach the other game closer together than they were sent: Crystal lost the
  second, and one player stayed at the counter. While
  linked, a frame of emulation runs in slices of 9 lines spread over its
  16.7 ms: in one burst, each byte would wait for the next frame.
- GBA (`emulators/gba/src/serial.rs`): games count transfers against frames,
  so both machines keep one clock. The child runs only as far as the parent
  has been, and the parent stops at the end of a transfer until the child's
  half is there. A delay slows both games.
- Asked at each transfer, the units would emulate in turns. Games write their
  half soon after the transfer before, so after 64 transfers in which that
  held, the child sends it ahead and both emulate at the same time. If a game
  then changes it late, both units see the older value for that transfer, and
  the child waits to be asked again.
- The child may also run on a little past the transfer it was last told of, so
  its next half can arrive before the parent has ended the current one. The
  parent keeps two.
- The built-in BIOS does a long call in pieces while linked, and interrupts
  run in between, as on a GBA. Pokémon Emerald lost transfers without this and
  reported a communication error.

## Limits

Measured on two frames (2026-12-28):

| | USB cable | Wi-Fi |
| --- | --- | --- |
| Round trip, idle | 0.55 ms | about 9 ms |
| Round trip, in a GBA game | under 1 ms (Emerald) | 16-22 ms (Mario Kart) |
| Tetris, two players | 60 fps | 60 fps |
| Pokémon Red/Blue, trade | works | works, also with one side's Wi-Fi cut in the middle |
| Pokémon Crystal/Gold, trade | works | works, also with one side's Wi-Fi cut in the middle |
| Pokémon Yellow/Red, Gold/Silver, Crystal/Crystal, trade | not tried | works |
| Mario Kart Super Circuit, two-player race | about 58 fps | 12-22 fps |
| Pokémon Emerald, link room | 60 fps | 8-10 fps |
| Pokémon Emerald, trade with evolution and save | works, 60 fps | works, 10 fps: about 15 min |
| Pokémon Ruby/Sapphire, FireRed/LeafGreen, trade | not tried | works, 9-11 fps |

- GBA: only multi-player mode, which most games with a cartridge in each GBA
  use. No single-pak play, no wireless adapter.
- If one frame opens its menu, a linked game waits on the other, too.
- About twice an hour, a frame's Wi-Fi chip stopped sending while it still
  received. The cause is not known. A linked frame notices within 3 s and
  resets the chip; the games stand still for about 20 s.
- Pokémon trades between Red/Blue/Yellow and Gold/Silver/Crystal (the Time
  Capsule), and between FireRed/LeafGreen and Ruby/Sapphire/Emerald, were not
  tried.
- Not tried: Pokémon battles, and a controller on the
  USB-A port since it shares a task with the link.

## Longer delays, as over the internet

There is no way yet to link two frames that are not on one network. On the PC,
trades between Game Boy games also complete at 33-65 ms each way, but the game
waits for the partner at every byte: a trade of about 2.5 minutes, from the
title screen on, takes about 10. GBA games run at a speed set by the round
trip, and were not tried at such delays.

## Test on the PC

`link_pair` (Game Boy) and `gba_link_pair` run two machines with scripted
buttons and write screenshots. See the heads of
`firmware/emulators/gb/examples/link_pair.rs` and
`firmware/emulators/gba/examples/gba_link_pair.rs`.
