<!-- This Source Code Form is subject to the terms of the Mozilla Public
   - License, v. 2.0. If a copy of the MPL was not distributed with this
   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Using Kameno

## Wi-Fi

The frame's Wi-Fi screen (tap the line under "Kameno" on Home) shows whether
it is connected, or why not. A frame without a network it knows in reach makes
its own, `Kameno` with password `kameno-photos`: scan the code on that screen
with a phone's camera. The phone then opens the setup page by itself
(otherwise `http://192.168.4.1/`); choose a network there and it says at once
whether the password was right. The Kameno app does the same with "Set up a
new frame". If your phone asks about a network without internet, stay on it.
The frame remembers the last five networks. It changes between them and its
own without a restart, and while nobody has used it for 5 minutes tries the
known ones every minute. `http://192.168.4.1/files` sends files without any
other network.

A development build can carry a default network instead, read at build
time: `KAMENO_WIFI_SSID=... KAMENO_WIFI_PASSWORD=... cargo kameno`. Never
publish such a build.

## Clock

Settings, "Clock on photos" shows the time and date over the slideshow and
its videos, in the time zone chosen there (US zones and UTC). The frame asks
`pool.ntp.org` over the home Wi-Fi at start and every 12 hours; on its own
network it has no time and shows no clock.

## Weather

Settings, "Weather on photos": Off or On, and Place to type a town or ZIP
code (or set
`weather_place` with `protocol_ping.py TARGET settings weather_place=...`).
A picture of the sky, the temperature (Fahrenheit) and today's high and low
then show in the lower right corner, on videos too. When rain, snow or a storm is due in the
next 12 hours, its picture and the hour it starts show too. All is
renewed every 15 minutes from [Open-Meteo](https://open-meteo.com), over plain
HTTP: the place goes to them unencrypted, and nothing is sent while no place is
set.

## Game controllers

Plug one into the USB-A port, or two through a USB hub (not a hub behind
another), on their cables. The first one found is player 1, the next player 2,
in NES and PICO-8 games for two; Game Boy and GBA games have one player, as
link cables are not emulated. Known are the Switch Pro
Controller, Xbox, or a USB gamepad that describes itself (HID: most others,
such as PowerA's wired Switch pads and PlayStation 4/5). Settings,
Controller shows each control of the one used last lit while held, and changes which button it is
on; the frame remembers this per controller model (the last six). The D-pad
and left stick always steer.

Sticks, on the same screen and in the menu of a PS1 game, shows where the sticks are (ring) and what games
get (dot). "Ignore the middle" is the dead zone. "Start at" skips the one games
have themselves: raise it until a light push does something. Both count in PS1
games, the only ones with sticks. Some of those, such as Driver, stop listening
to the D-pad once the pad has sticks; turn "Sticks in PS1 games" off for them.

In a game, Home on the pad, or Select and Start together, opens the game's
menu, and the game waits: brightness, volume, the colors of black and white
Game Boy games, the size of a GBA picture, and the ways to Games and Home.
Home again returns to the game, from any screen; without a game it goes to
the Home screen.

Everywhere else the D-pad or stick moves a ring from control to control, A
presses the one in it, and B goes back. On a slider, the directions along it
change it. Over a photo, left and right turn to the next one, A shows the
controls, and B leaves. The first press after a touch only shows the ring.
In Settings, Controller, the buttons only light up: hold B for a second to
go back, and touch the screen to change them.

Pressing anything on the controller clears the screen down to the game. Tap
the screen for the menu buttons (Home, Games, and Controls for touch
controls); they go away again after four seconds.

## SD card

Without a card at start, the frame looks for one every 2 s. Changing cards
while it runs needs a restart.


The app and the upload page put files here; copying them by hand works too.

- `/PHOTOS`: JPEGs, and videos: `.avi` files as the Kameno app makes them
  from any video (`companion`; `frame-video` describes the format).
  Others don't play: the chip decodes JPEG, not H.264. A folder in it is an
  album. An `.album` file is an album too: a text file naming files in
  `/PHOTOS`, one path a line (`beach.jpg`, `Trip/day1.jpg`), so one photo
  can be in many albums. The frame makes and changes `.album` files
  (tap a photo, then Album); it leaves folders as they are.
- `/MUSIC`: MP3s. A folder in it is a playlist, and so is an `.m3u` file
  naming songs in `/MUSIC`, one path a line (`#` lines are skipped). The
  frame's Playlists screen makes and changes these files.
- `/RECIPES`: `.txt` recipes (format: `ui/src/screens/recipes.rs`).
  A note `Tags: dinner, quick` under the title puts it under those tags
  in the list; the frame can make tags and tick recipes for them. A dish made
  of parts names each on its own line, ending in a colon and without a list
  mark, above its ingredients and above its steps (`Dough:`, `Frosting:`):
  while cooking, the frame has a tab for each.
  Pictures of a recipe sit next to it, named after its file:
  `Lasagna.jpg`, `Lasagna_2.jpg` for `Lasagna.txt` (the app makes them
  1024x600). The first is the recipe's tile in the list; tap the picture
  in the quick look, or Photos while cooking, to see them all.
- `/ROMS`: games. A `.group` file here is a group of them for the Games screen:
  a text file naming files in `/ROMS`, one a line. "+ New group" and "Change"
  on that screen write these files. GBA uploads accept
  up to 32 MiB. Above 16 MiB, or without one free piece of memory for the
  whole game, Kameno keeps the first MiB directly readable and compresses the
  rest in 32 KiB pages at launch. A 32 MiB game takes 25 s to start. Games that compress
  poorly can still exceed available PSRAM. PICO-8 carts that a game loads go in a folder named like
  the game: `/ROMS/snekburd/snekburd_2.p8.png` for `/ROMS/snekburd.p8.png`.
