/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The app's icons: 24 px strokes in the colour of the text around them.

/// An icon's SVG document around `$body`.
macro_rules! icon {
    ($body:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        )
    };
}

pub const HOME: &str = icon!(r#"<path d="M4 11 12 4l8 7v8a1 1 0 0 1-1 1h-4v-6H9v6H5a1 1 0 0 1-1-1z"/>"#);
pub const PHOTO: &str = icon!(r#"<rect x="3" y="5" width="18" height="14" rx="2.5"/><circle cx="8.5" cy="10" r="1.6"/><path d="m4 17 5-4 3 2.5 4-4.5 4.5 5"/>"#);
pub const MUSIC: &str = icon!(r#"<path d="M9 18V6l10-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/>"#);
pub const GAME: &str = icon!(r#"<rect x="2.5" y="7" width="19" height="11" rx="5.5"/><path d="M8 10.5v4M6 12.5h4"/><circle cx="15" cy="13.8" r=".8"/><circle cx="17.6" cy="11.4" r=".8"/>"#);
pub const RECIPE: &str = icon!(r#"<path d="M5 10h14v6a3 3 0 0 1-3 3H8a3 3 0 0 1-3-3zM3 12h2M19 12h2M5 10c0-1 1-1.5 7-1.5s7 .5 7 1.5M12 6v2.5"/>"#);
pub const GEAR: &str = icon!(r#"<path d="M4 7h10M18 7h2M4 12h2M10 12h10M4 17h8M16 17h4"/><circle cx="16" cy="7" r="2"/><circle cx="8" cy="12" r="2"/><circle cx="14" cy="17" r="2"/>"#);
pub const PLUS: &str = icon!(r#"<path d="M12 5v14M5 12h14"/>"#);
pub const BACK: &str = icon!(r#"<path d="m14.5 5-7 7 7 7"/>"#);
pub const NEXT: &str = icon!(r#"<path d="m9.5 5 7 7-7 7"/>"#);
pub const X: &str = icon!(r#"<path d="m6 6 12 12M18 6 6 18"/>"#);
pub const CHECK: &str = icon!(r#"<path d="m5 12.5 4.5 4.5L19 7.5"/>"#);
pub const MOON: &str = icon!(r#"<path d="M19 14.5A8 8 0 0 1 9.5 5a7.5 7.5 0 1 0 9.5 9.5z"/>"#);
pub const SUN: &str = icon!(r#"<circle cx="12" cy="12" r="3.6"/><path d="M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M5.6 18.4l1.8-1.8M16.6 7.4l1.8-1.8"/>"#);
pub const VOL: &str = icon!(r#"<path d="M4 10v4h3l5 4V6L7 10zM15.5 9a4 4 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11"/>"#);
pub const LINK: &str = icon!(r#"<path d="M10 14a4 4 0 0 0 6 .4l3-3a4 4 0 0 0-5.7-5.7L12 7M14 10a4 4 0 0 0-6-.4l-3 3a4 4 0 0 0 5.7 5.7L12 17"/>"#);
pub const CAM: &str = icon!(r#"<path d="M4 8h3l1.5-2.5h7L17 8h3a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1z"/><circle cx="12" cy="13" r="3.5"/>"#);
pub const PEN: &str = icon!(r#"<path d="m5 19 1-4L16 5l3 3L9 18z"/>"#);
pub const DOTS: &str = icon!(r#"<circle cx="12" cy="5.5" r="1.2"/><circle cx="12" cy="12" r="1.2"/><circle cx="12" cy="18.5" r="1.2"/>"#);
pub const SEARCH: &str = icon!(r#"<circle cx="11" cy="11" r="6"/><path d="m16 16 4 4"/>"#);
pub const WIFI: &str = icon!(r#"<path d="M3 9.5a13 13 0 0 1 18 0M6 13a8.5 8.5 0 0 1 12 0M9 16.3a4.5 4.5 0 0 1 6 0"/><circle cx="12" cy="19" r=".8"/>"#);
pub const ROT: &str = icon!(r#"<path d="M19 12a7 7 0 1 1-2-5l2 2M19 4.5V9h-4.5"/>"#);
pub const UP: &str = icon!(r#"<path d="M12 20V5M6 11l6-6 6 6"/>"#);
pub const TRASH: &str = icon!(r#"<path d="M5 7h14M10 7V5h4v2M7 7l1 12h8l1-12"/>"#);
pub const ALBUM: &str = icon!(r#"<rect x="4" y="8" width="16" height="12" rx="2"/><path d="M6.5 5h11"/>"#);
pub const PLAY: &str = icon!(r#"<path fill="currentColor" stroke="none" d="M8 5.5v13l10.5-6.5z"/>"#);
pub const PAUSE: &str = icon!(r#"<path fill="currentColor" stroke="none" d="M7 5.5h3.5v13H7zM13.5 5.5H17v13h-3.5z"/>"#);
pub const SKIP: &str = icon!(r#"<path fill="currentColor" stroke="none" d="M6 6v12l8.5-6zM16 6h2.5v12H16z"/>"#);
pub const DOWN: &str = icon!(r#"<path d="M12 4v15M6 13l6 6 6-6"/>"#);
pub const TIMER: &str = icon!(r#"<circle cx="12" cy="13.5" r="7"/><path d="M12 9.5v4l2.5 2M9.5 3h5"/>"#);
