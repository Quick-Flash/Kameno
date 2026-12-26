/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Small language models on this device, in Rust alone: one reads photos
//! (LightOnOCR-3), one understands text (Qwen3.5). Both are built the same.

mod eyes;
mod gguf;
mod maths;
mod model;
mod words;

pub use eyes::Eyes;
pub use model::{Model, Text};
pub use words::Words;

/// The marks the models know a conversation by.
pub const START: u32 = 248_045;
pub const END: u32 = 248_046;
pub const PICTURE: u32 = 248_053;
pub const PICTURE_END: u32 = 248_054;
pub const THINK: u32 = 248_068;
pub const THINK_END: u32 = 248_069;
