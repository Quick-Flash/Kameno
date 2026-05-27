/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use gpui::*;

struct SuprenGui {
    // TODO: Add state for USB connection, logs, settings, telemetry
}

impl Render for SuprenGui {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(0x1e1e1e))
            .child(
                // Header
                div().flex().p_4().gap_2().bg(rgb(0x2d2d2d)).child(
                    div()
                        .text_size(px(24.0))
                        .text_color(rgb(0xffffff))
                        .child("Supren Radio Controller"),
                ),
            )
            .child(
                // Main content area
                div()
                    .flex()
                    .flex_1()
                    .p_4()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_size(px(18.0))
                            .text_color(rgb(0xcccccc))
                            .child("GUI Development in Progress..."),
                    ),
            )
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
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
            |_, cx| cx.new(|_| SuprenGui {}),
        )
        .expect("Failed to open window");
    });
}
