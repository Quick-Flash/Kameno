/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Line icons, 24 × 24, stroked in the element's text colour.

macro_rules! icon {
    ($name:ident, $body:literal) => {
        pub const $name: &str = concat!(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' ",
            "stroke='currentColor' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'>",
            $body,
            "</svg>"
        );
    };
}

icon!(
    RADIO,
    "<path d='M5 12a7 7 0 0 1 14 0'/><path d='M8.5 12a3.5 3.5 0 0 1 7 0'/>\
     <circle cx='12' cy='12' r='1'/><path d='M12 13v8'/>"
);
icon!(
    DASHBOARD,
    "<rect x='3' y='3' width='7' height='9' rx='1.5'/><rect x='14' y='3' width='7' height='5' rx='1.5'/>\
     <rect x='14' y='12' width='7' height='9' rx='1.5'/><rect x='3' y='16' width='7' height='5' rx='1.5'/>"
);
icon!(
    SLIDERS,
    "<path d='M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12'/><circle cx='16' cy='6' r='2'/>\
     <circle cx='10' cy='12' r='2'/><circle cx='18' cy='18' r='2'/>"
);
icon!(
    FOLDER,
    "<path d='M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2 2h8.5A1.5 1.5 0 0 1 21 8.5v9a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z'/>"
);
icon!(
    TERMINAL,
    "<rect x='3' y='4' width='18' height='16' rx='2'/><path d='M7 9l3 3-3 3M13 15h4'/>"
);
icon!(HAMMER, "<path d='M14 4l6 6-3 3-6-6zM11 7l-8 8 3 3 8-8'/>");
icon!(
    SEARCH,
    "<circle cx='11' cy='11' r='7'/><path d='M20 20l-4-4'/>"
);
icon!(UPLOAD, "<path d='M12 16V4M7 9l5-5 5 5M5 20h14'/>");
icon!(PENCIL, "<path d='M4 20h4L19 9l-4-4L4 16z'/>");
icon!(TRASH, "<path d='M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13'/>");
icon!(
    AUDIO,
    "<path d='M9 18V6l10-2v12'/><circle cx='6' cy='18' r='3'/><circle cx='16' cy='16' r='3'/>"
);
icon!(FILE, "<path d='M6 3h8l4 4v14H6z'/><path d='M14 3v4h4'/>");

use crate::state::Page;

/// The sidebar icon for a page.
pub fn page(page: Page) -> &'static str {
    match page {
        Page::Dashboard => DASHBOARD,
        Page::Settings => SLIDERS,
        Page::Files => FOLDER,
        Page::Logs => TERMINAL,
        Page::Build => HAMMER,
    }
}
