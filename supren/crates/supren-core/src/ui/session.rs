/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::ink::Ink;
use supren_games::{GameDataStore, GameId, GamesHost};
use supren_no_panic::no_panic;
use supren_render::InPlaceSlot;

/// Only mutually exclusive live screen state occupies this storage.
/// Persistent game data and navigation state live outside this enum.
///
/// A `Game` or `Ink` variant only exists fully initialized: `enter_game` and
/// `enter_ink` install the empty slot and initialize it before returning, so
/// the accessors skip the slot's initialized check.
#[allow(clippy::large_enum_variant)]
pub(crate) enum ScreenSession {
    Empty,
    Game(InPlaceSlot<GamesHost>),
    Ink(InPlaceSlot<Ink>),
}

impl ScreenSession {
    #[no_panic]
    pub(crate) fn game(&self) -> Option<&GamesHost> {
        match self {
            // SAFETY: Game slots are initialized by `enter_game` before use.
            Self::Game(slot) => Some(unsafe { slot.assume_init_ref() }),
            _ => None,
        }
    }

    #[no_panic]
    pub(crate) fn game_mut(&mut self) -> Option<&mut GamesHost> {
        match self {
            // SAFETY: Game slots are initialized by `enter_game` before use.
            Self::Game(slot) => Some(unsafe { slot.assume_init_mut() }),
            _ => None,
        }
    }

    #[no_panic]
    pub(crate) fn active_game_id(&self) -> Option<GameId> {
        self.game().and_then(GamesHost::active_game_id)
    }

    #[inline(never)]
    #[no_panic]
    pub(crate) fn enter_game(&mut self, id: GameId, now_ms: u64, data: &GameDataStore) {
        if !matches!(self, Self::Game(_)) {
            *self = Self::Empty;
            // SAFETY: old variant dropped; install empty slot before initializing
            // host at final address. No whole-game enum temporary is created.
            unsafe {
                core::ptr::addr_of_mut!(*self).write(Self::Game(InPlaceSlot::empty()));
                if let Self::Game(slot) = self {
                    slot.initialize(|destination| GamesHost::init_in_place(destination));
                }
            }
        }
        if let Some(game) = self.game_mut() {
            game.enter_game(id, now_ms, data);
        }
    }

    #[no_panic]
    pub(crate) fn leave_game(&mut self) {
        if matches!(self, Self::Game(_)) {
            *self = Self::Empty;
        }
    }

    #[inline(never)]
    #[no_panic]
    pub(crate) fn enter_ink(&mut self) {
        if matches!(self, Self::Ink(_)) {
            return;
        }
        *self = Self::Empty;
        // SAFETY: old variant dropped; initializer writes complete Ink before
        // slot permits borrowing or dropping it.
        unsafe {
            core::ptr::addr_of_mut!(*self).write(Self::Ink(InPlaceSlot::empty()));
            if let Self::Ink(slot) = self {
                slot.initialize(|destination| Ink::init_in_place(destination));
            }
        }
    }

    #[no_panic]
    pub(crate) fn ink(&self) -> Option<&Ink> {
        match self {
            // SAFETY: Ink slots are initialized by `enter_ink` before use.
            Self::Ink(slot) => Some(unsafe { slot.assume_init_ref() }),
            _ => None,
        }
    }

    #[no_panic]
    pub(crate) fn ink_mut(&mut self) -> Option<&mut Ink> {
        match self {
            // SAFETY: Ink slots are initialized by `enter_ink` before use.
            Self::Ink(slot) => Some(unsafe { slot.assume_init_mut() }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_game_renders_after_reusing_ink_storage() {
        let mut session = ScreenSession::Empty;
        let data = GameDataStore::new();
        for id in GameId::ALL {
            session.enter_ink();
            session.ink_mut().unwrap().reset();
            session
                .ink_mut()
                .unwrap()
                .step(0.016, [(40.0, 80.0), (200.0, 240.0)]);
            session.enter_game(id, 0, &data);
            assert!(session.ink().is_none());
            assert_eq!(session.active_game_id(), Some(id));
            let game = session.game_mut().unwrap();
            game.prepare_draw();
            let mut painted = false;
            for y in (0..320).step_by(32) {
                let mut pixels = [[[0xa5; 3]; (240) / 2]; 32];
                assert!(
                    game.draw_strip(
                        pixels.as_flattened_mut().as_flattened_mut(),
                        240,
                        32,
                        y,
                        240,
                        320,
                        0,
                        &data
                    ) || game.draw_raw_strip(&mut pixels, y, 240, 320, 0, &data)
                );
                painted |= pixels.as_flattened().iter().any(|&px| px != [0xa5; 3]);
            }
            assert!(painted, "{id:?} failed after Ink reuse");
            session.enter_ink();
            assert_eq!(session.active_game_id(), None);
            assert!(session.game().is_none());
            session.ink_mut().unwrap().reset();
        }
    }
}
