/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Foundation for the cached-strip rendering pipeline described in
//! `supren/docs/rendering_overhaul_design.md`. Now used by both
//! `supren-core` (UI, Phases 1-3) and `supren-games` (the six
//! `DrawTarget` games, Phase 4).
//!
//! Deliberately a standalone crate rather than living inside
//! `supren-games` or `supren-core`: `supren-core` already depends on
//! `supren-games`, so a shared rendering foundation both need to depend
//! on has to sit below both, not inside either, or it creates a cycle.
//! `render_via_commands`/`RawPixelBytes` (in [`pipeline`]/[`raw_pixels`])
//! started out living in `supren-core` (Phases 1-3, UI-only) and moved
//! here in Phase 4 specifically so `supren-games` could reach them too
//! without depending on `supren-core`.
//!
//! `#![no_std]` throughout — this needs to compile for the embedded
//! target.

#![no_std]

pub mod cache;
pub mod color;
pub use color::{Palette16, Rgb444};
pub mod command;
pub mod draw_target;
pub mod fonts;
pub mod frame_buffer;
pub use frame_buffer::PackedFrameBuf;
pub mod glyph_cache;
pub mod pipeline;
pub mod raw_pixels;
pub mod slot;
pub use slot::InPlaceSlot;
pub mod strip;
pub mod strip_buffer;
pub mod text;
pub mod windowed_target;

pub use command::{DrawCommand, Rect};
pub use draw_target::CommandSink;
pub use glyph_cache::{GlyphCache, draw_str_cached_direct};
pub use pipeline::{command_count_for, render_via_commands, render_via_commands_windowed};
pub use raw_pixels::{PixelRow, RawPixelBytes, STRIP_HEIGHT, STRIP_WIDTH, fill_rect_rows};
pub use strip::render_strip;
pub use strip_buffer::StripBuffer;
pub use windowed_target::WindowedTarget;
