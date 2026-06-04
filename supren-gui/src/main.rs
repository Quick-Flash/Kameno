/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

mod build_panel;
mod scrollbar;

use build_panel::BuildPanel;
use gpui::*;
use ui::{Root, Theme, ThemeMode};

struct SuprenGui {
    build_panel: Entity<BuildPanel>,
}

impl Render for SuprenGui {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(0x0d1117))
            .child(
                div()
                    .flex()
                    .items_center()
                    .px_4()
                    .h(px(44.0))
                    .bg(rgb(0x161b22))
                    .text_size(px(15.0))
                    .text_color(rgb(0xf0f6fc))
                    .child("Supren Radio Controller"),
            )
            .child(self.build_panel.clone())
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        ui::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        let bounds = Bounds::centered(None, size(px(1200.0), px(800.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Supren GUI".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                let build_panel = cx.new(|cx| {
                    let mut p = BuildPanel::new();
                    p.init(cx);
                    p
                });
                let gui = cx.new(|_| SuprenGui { build_panel });
                cx.new(|cx| Root::new(gui.into(), window, cx))
            },
        )
        .expect("Failed to open window");
    });
}
