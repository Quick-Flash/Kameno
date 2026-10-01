/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::ink::Ink;
use supren_games::{GameDataStore, GameId, GamesHost};
use supren_render::InPlaceSlot;

/// Only mutually exclusive live screen state occupies this storage.
/// Persistent game data and navigation state live outside this enum.
#[allow(clippy::large_enum_variant)]
pub(crate) enum ScreenSession {
    Empty,
    Game(InPlaceSlot<GamesHost>),
    Ink(InPlaceSlot<Ink>),
}

impl ScreenSession {
    pub(crate) fn game(&self) -> Option<&GamesHost> {
        match self {
            Self::Game(slot) => Some(slot),
            _ => None,
        }
    }

    pub(crate) fn game_mut(&mut self) -> Option<&mut GamesHost> {
        match self {
            Self::Game(slot) => Some(slot),
            _ => None,
        }
    }

    pub(crate) fn active_game_id(&self) -> Option<GameId> {
        self.game().and_then(GamesHost::active_game_id)
    }

    #[inline(never)]
    pub(crate) fn enter_game(&mut self, id: GameId, now_ms: u64, data: &GameDataStore) {
        if !matches!(self, Self::Game(_)) {
            *self = Self::Empty;
            // SAFETY: old variant dropped; install empty slot before initializing
            // host at final address. No whole-game enum temporary is created.
            unsafe {
                core::ptr::addr_of_mut!(*self).write(Self::Game(InPlaceSlot::empty()));
                let Self::Game(slot) = self else {
                    unreachable!()
                };
                slot.initialize(|destination| GamesHost::init_in_place(destination));
            }
        }
        self.game_mut().unwrap().enter_game(id, now_ms, data);
    }

    pub(crate) fn leave_game(&mut self) {
        if matches!(self, Self::Game(_)) {
            *self = Self::Empty;
        }
    }

    #[inline(never)]
    pub(crate) fn enter_ink(&mut self) {
        if matches!(self, Self::Ink(_)) {
            return;
        }
        *self = Self::Empty;
        // SAFETY: old variant dropped; initializer writes complete Ink before
        // slot permits borrowing or dropping it.
        unsafe {
            core::ptr::addr_of_mut!(*self).write(Self::Ink(InPlaceSlot::empty()));
            let Self::Ink(slot) = self else {
                unreachable!()
            };
            slot.initialize(|destination| Ink::init_in_place(destination));
        }
    }

    pub(crate) fn ink(&self) -> Option<&Ink> {
        match self {
            Self::Ink(slot) => Some(slot),
            _ => None,
        }
    }

    pub(crate) fn ink_mut(&mut self) -> Option<&mut Ink> {
        match self {
            Self::Ink(slot) => Some(slot),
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
                let mut pixels = [0xa5; 240 * 32 * 2];
                assert!(
                    game.draw_strip(&mut pixels, 240, 32, y, 240, 320, 0, &data)
                        || game.draw_raw_strip(&mut pixels, 240, 32, y, 240, 320, 0, &data)
                );
                painted |= pixels.iter().any(|&byte| byte != 0xa5);
            }
            assert!(painted, "{id:?} failed after Ink reuse");
            session.enter_ink();
            assert_eq!(session.active_game_id(), None);
            assert!(session.game().is_none());
            session.ink_mut().unwrap().reset();
        }
    }
}
