<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# PICO-8 compatibility (2026-12-22)

Games drew or did the wrong thing without an error, so comparing with our own
earlier pictures never showed it. Now done as PICO-8's manual says:

- Memory: addresses from 0x8000 up (negative numbers), sheet, screen and map
  elsewhere (0x5f54-57), bit planes (0x5f5e), screen modes (0x5f2c), values
  from outside (0x5f36, 0x5f59-5b), `btnp` delays (0x5f5c-5d).
- Drawing: `cls` ends the clip, `line(x, y)` goes on from the last line, fill
  patterns on sprites, in colors and with the second palette, inverted
  shapes, `pal(p)`.
- Language: `#` of lists with gaps as in Lua, removing items while visiting
  them, `split` and `ord` of numbers, `stat(100)` and `stat(101)` are nil.
- `load`, breadcrumbs and `stat(6)`: memory stays, the drawing state and the
  cartridge's data do not. The other carts of a game are in
  `/ROMS/<game's file name without .p8.png>/`; a missing one is named on the
  screen.

Translated code counts on the default addresses: `Machine::plain` says whether
they are in force, and `poke` to those registers goes through the native.
Birds With Guns still fails when a direction and O are pressed in the same
frame on the last bird: its own bug.

Saves: a game gets its 64 numbers before its code starts, and whatever it
changes in that memory is stored, also with `poke` (Snekburd, Bloodmoon).

Celeste 2 was slow in Glacial Caves (37 ms a frame of 33): its objects find
fields through a function (`return self.base[i]`) and compare tables that
have a metatable, and translated code left for the interpreter each time.
It now does both itself (`Function::delegate`, `Keys::eq_at`): 13 ms. The
other seven levels take 4-9 ms; a level's start takes 35-90 ms once.
