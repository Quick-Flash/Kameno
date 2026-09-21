/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Bounded game-audio event bridge from UI simulation to PCM production.

use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use supren_games::GameAudioEvent;

pub static GAME_AUDIO_EVENTS: Channel<CriticalSectionRawMutex, GameAudioEvent, 8> = Channel::new();
