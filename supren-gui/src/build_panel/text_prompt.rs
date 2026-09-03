/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A reusable "type a name, confirm or cancel" modal, and the isolated
//! single-line text editor it (and the settings panel) builds on.

use gpui::*;
use ui::{
    Sizable as _, Size,
    input::{InputState, SelectAll, TextInput},
};

/// Isolated GPUI view wrapping a `TextInput`.
///
/// Putting `TextInput` in its own view means `InputState` cursor-blink
/// notifications only re-render this small widget, not whatever much larger
/// view it's embedded in (the settings list, a modal overlay, etc.).
pub struct InlineEditor {
    pub state: gpui::Entity<InputState>,
    /// Use compact (Small) sizing — for narrow contexts like the profile number selector.
    pub small: bool,
}

impl gpui::Render for InlineEditor {
    fn render(&mut self, window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        // `capture_key_down` fires before TextInput's `on_key_down` (capture phase = outermost
        // first). TextInput's on_key_down inserts at cursor position, ignoring any active
        // selection. `window.listener_for` gives us (&mut InputState, &mut Window, &mut
        // Context<InputState>) directly, so we can call EntityInputHandler::replace_text_in_range
        // with range=None which correctly replaces selected text.
        // Non-printable / control keys pass through so the library handles Enter, Delete, etc.
        div()
            .px_1()
            .rounded_sm()
            .bg(rgb(0x0d1117))
            .border_1()
            .border_color(rgb(0x30363d))
            .capture_key_down(window.listener_for(
                &self.state,
                |state, event: &KeyDownEvent, window, cx| {
                    let Some(text) = event.keystroke.key_char.clone() else {
                        return;
                    };
                    if text.is_empty() || text.chars().any(|c| c.is_control()) {
                        return;
                    }
                    EntityInputHandler::replace_text_in_range(state, None, &text, window, cx);
                    cx.stop_propagation();
                },
            ))
            .child(if self.small {
                TextInput::new(&self.state)
                    .with_size(Size::Small)
                    .appearance(false)
            } else {
                TextInput::new(&self.state).appearance(false)
            })
    }
}

/// A "type a name" modal's state — title plus the isolated editor entity.
/// Confirm/cancel behavior is the caller's own responsibility (via
/// `cx.subscribe`'s `InputEvent::PressEnter` and whatever button `render`
/// wires up), the same way the settings panel's inline editor works: this
/// struct only owns the widget, not what happens when it's confirmed.
pub struct TextPromptState {
    pub title: SharedString,
    pub editor: gpui::Entity<InlineEditor>,
}

impl TextPromptState {
    /// Creates the input, focuses it, and selects all of `initial_value` so
    /// typing immediately replaces it — matches the settings panel's inline
    /// editor's own open behavior.
    pub fn open(
        window: &mut Window,
        cx: &mut App,
        title: impl Into<SharedString>,
        initial_value: &str,
    ) -> (Self, gpui::Entity<InputState>) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(initial_value));
        let fh = input.read(cx).focus_handle(cx);
        window.focus(&fh, cx);
        window.dispatch_action(Box::new(SelectAll), cx);
        let editor = cx.new(|_| InlineEditor {
            state: input.clone(),
            small: false,
        });
        (
            Self {
                title: title.into(),
                editor,
            },
            input,
        )
    }

    pub fn current_value(&self, cx: &App) -> String {
        self.editor.read(cx).state.read(cx).value().to_string()
    }
}

/// Renders `prompt` as a centered overlay dialog on top of `content` — a
/// dimmed backdrop (click to cancel) plus a small panel with the title, the
/// text field, and Confirm/Cancel buttons. Styling matches the settings
/// panel's inline editor (`InlineEditor`) and its Save/Cancel row.
pub fn render_with_prompt<T: 'static>(
    content: AnyElement,
    prompt: Option<&TextPromptState>,
    cx: &mut Context<T>,
    confirm_label: &'static str,
    on_confirm: impl Fn(&mut T, &mut Context<T>) + 'static,
    on_cancel: impl Fn(&mut T, &mut Context<T>) + 'static + Clone,
) -> AnyElement {
    let Some(prompt) = prompt else {
        return content;
    };
    let on_cancel_backdrop = on_cancel.clone();
    let on_cancel_btn = on_cancel;

    div()
        .relative()
        .size_full()
        .child(content)
        .child(
            div()
                .id("text-prompt-backdrop")
                .absolute()
                .inset_0()
                .bg(rgba(0x000000aa))
                .flex()
                .items_center()
                .justify_center()
                .on_click(cx.listener(move |this, _, _, cx| {
                    on_cancel_backdrop(this, cx);
                    cx.notify();
                }))
                .child(
                    div()
                        .id("text-prompt-dialog")
                        .w(px(320.))
                        .p_3()
                        .gap_2()
                        .flex()
                        .flex_col()
                        .rounded_md()
                        .bg(rgb(0x161b22))
                        .border_1()
                        .border_color(rgb(0x30363d))
                        // Swallow clicks so they don't bubble to the backdrop's cancel handler.
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(0xc9d1d9))
                                .child(prompt.title.clone()),
                        )
                        .child(prompt.editor.clone())
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    div()
                                        .id("text-prompt-cancel")
                                        .px_2()
                                        .py_px()
                                        .rounded_sm()
                                        .text_xs()
                                        .bg(rgb(0x21262d))
                                        .text_color(rgb(0x8b949e))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(0x30363d)).text_color(rgb(0xc9d1d9)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            on_cancel_btn(this, cx);
                                            cx.notify();
                                        }))
                                        .child("Cancel"),
                                )
                                .child(
                                    div()
                                        .id("text-prompt-confirm")
                                        .px_2()
                                        .py_px()
                                        .rounded_sm()
                                        .text_xs()
                                        .bg(rgb(0x238636))
                                        .text_color(rgb(0xffffff))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgb(0x2ea043)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            on_confirm(this, cx);
                                            cx.notify();
                                        }))
                                        .child(confirm_label),
                                ),
                        ),
                ),
        )
        .into_any_element()
}
