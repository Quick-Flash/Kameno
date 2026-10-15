/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[cfg(feature = "board-feather-rp2350")]
pub mod feather_rp2350;

#[cfg(feature = "board-feather-rp2350")]
pub use feather_rp2350::{
    CrsfTransport, init_and_spawn, init_and_spawn_mass_storage, start_crsf_deadlines_on_core,
};

#[cfg(not(feature = "board-feather-rp2350"))]
compile_error!("No board feature selected. Enable board-feather-rp2350");
