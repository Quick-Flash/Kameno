/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub(crate) mod calibration;
pub mod display;
pub mod ink;
pub(crate) mod menu;
pub(crate) mod pages;
pub mod renderer;

pub(crate) mod raster;
pub mod session;
pub(crate) mod text;
pub(crate) mod theme;

/// An SD card folder the UI lists: music tracks or a console's ROMs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ListFolder {
    Music,
    GameBoy,
    Nes,
}

impl ListFolder {
    /// The folder's path from the card root.
    #[supren_no_panic::no_panic]
    pub fn path(self) -> &'static [u8] {
        match self {
            ListFolder::Music => b"MUSIC",
            ListFolder::GameBoy => b"GB",
            ListFolder::Nes => b"NES",
        }
    }

    /// Whether file `name` belongs in the list.
    #[supren_no_panic::no_panic]
    pub fn accepts(self, name: &[u8]) -> bool {
        let ends = |ext: &[u8]| {
            name.len() > ext.len()
                && name
                    .get(name.len() - ext.len()..)
                    .is_some_and(|tail| tail.eq_ignore_ascii_case(ext))
        };
        match self {
            ListFolder::Music => ends(b".wav"),
            ListFolder::GameBoy => ends(b".gb") || ends(b".gbc"),
            ListFolder::Nes => ends(b".nes"),
        }
    }
}
