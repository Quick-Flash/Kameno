/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! ELRS channel map of the active profile: CH1-CH16 and what drives each.
//! Center on a channel learns it from the next stick or switch moved;
//! left/right picks a source by hand. CH5 is always arm: its source is the
//! arm switch, so it learns and picks switches only.

use supren_no_panic::no_panic;

use super::elrs::Line;
use super::widgets::{self, Font, Window};
use crate::crsf::{CHANNEL_MAX, CHANNEL_MIN, SWITCH_ABSENT, SWITCH_SLOTS, switch_code};
use crate::settings::{ARM_CHANNEL, ChannelSource, MAPPED_CHANNELS};
use crate::ui::display::RawPixelBytes;
use crate::ui::pages::common;
use crate::ui::theme::theme;

/// Items: the 16 channels, then the header's Back.
pub const ITEM_COUNT: usize = MAPPED_CHANNELS + 1;
pub const BACK_INDEX: usize = MAPPED_CHANNELS;

/// A stick has moved once its channel is this far from where it started:
/// 35 % of full travel.
const STICK_MOVED: u16 = (CHANNEL_MAX - CHANNEL_MIN) * 35 / 100;

/// Learning one channel: the controls as they were when it started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Learn {
    pub channel: usize,
    sticks: [u16; 4],
    switches: u32,
}

impl Learn {
    #[no_panic]
    pub fn new(channel: usize, sticks: [u16; 4], switches: u32) -> Self {
        Self {
            channel,
            sticks,
            switches,
        }
    }

    /// The control the player moved since the start, once one clearly
    /// moved: a switch changing position, else the stick axis furthest from
    /// its start. CH5 takes switches only.
    #[no_panic]
    pub fn detect(&self, sticks: [u16; 4], switches: u32) -> Option<ChannelSource> {
        for slot in 0..SWITCH_SLOTS {
            let (was, now) = (
                switch_code(self.switches, slot),
                switch_code(switches, slot),
            );
            if was != now && was != SWITCH_ABSENT && now != SWITCH_ABSENT {
                return Some(ChannelSource::from_switch_slot(slot));
            }
        }
        if self.channel == ARM_CHANNEL {
            return None;
        }
        let (axis, moved) = sticks
            .iter()
            .zip(self.sticks)
            .map(|(&now, was)| now.abs_diff(was))
            .enumerate()
            .max_by_key(|&(_, moved)| moved)?;
        (moved >= STICK_MOVED).then(|| ChannelSource::from_axis(axis))
    }
}

/// The source after `source` (or before, `forward` false) that channel
/// `channel` can take, wrapping: CH5 cycles switches and none only.
#[no_panic]
pub fn step_source(channel: usize, source: ChannelSource, forward: bool) -> ChannelSource {
    let count = ChannelSource::ALL.len() as u8;
    let mut value = source as u8;
    for _ in 0..count {
        value = if forward {
            if value + 1 >= count { 0 } else { value + 1 }
        } else if value == 0 {
            count - 1
        } else {
            value - 1
        };
        let next = ChannelSource::from_u8(value);
        if channel != ARM_CHANNEL || next.axis().is_none() {
            return next;
        }
    }
    source
}

/// What the page shows besides the map.
#[derive(Clone, Copy)]
pub struct View {
    pub selected: usize,
    /// Channel being learned.
    pub learning: Option<usize>,
    /// Channel picked by hand and not saved yet, with its source.
    pub editing: Option<(usize, ChannelSource)>,
    /// Armed: the map cannot change.
    pub locked: bool,
}

#[no_panic]
pub fn render_strip<D>(
    display: &mut D,
    glyph_cache: &mut common::GlyphCache,
    map: &[ChannelSource; MAPPED_CHANNELS],
    view: View,
    window_y0: i32,
    window_height: i32,
) where
    D: RawPixelBytes,
{
    let win = Window {
        y0: window_y0,
        height: window_height,
    };
    let t = theme();
    let selected = view.selected;
    common::blit_background_rows_windowed(display, window_y0, window_height);
    widgets::list_header(
        display,
        glyph_cache,
        win,
        "Channels",
        selected == BACK_INDEX,
    );

    let visible = MAPPED_CHANNELS.min(widgets::LIST_ROWS);
    let first = widgets::list_first(selected, MAPPED_CHANNELS);
    widgets::list_card(display, win, first, visible, selected);
    for (i, &saved) in map.iter().enumerate().skip(first).take(visible) {
        let row_y = widgets::list_row_y(i, first, selected);
        let h = widgets::list_row_h(i, selected);
        if row_y >= window_y0 + window_height || row_y + h <= window_y0 {
            continue;
        }
        let focused = i == selected;
        if focused {
            widgets::list_focus(display, win, row_y, h);
        }
        let (font, ink, dim) = widgets::row_ink(focused);
        let y = widgets::row_text_top(row_y, focused);
        let mut name = Line::new();
        name.put("CH").put_u32(i as u32 + 1);
        widgets::text(display, glyph_cache, win, font, (17, y), &name, ink);
        if i == ARM_CHANNEL {
            widgets::text(
                display,
                glyph_cache,
                win,
                Font::Small,
                (54, y + 2),
                "ARM",
                dim,
            );
        }
        let edited = view.editing.filter(|&(channel, _)| channel == i);
        let mut value = Line::new();
        let color = if view.learning == Some(i) {
            value.put(if i == ARM_CHANNEL {
                "Flip a switch..."
            } else {
                "Move a control..."
            });
            if focused && widgets::pressed() {
                ink
            } else {
                t.accent
            }
        } else if let Some((_, source)) = edited {
            value.put("< ").put(source.label()).put(" >");
            if focused && widgets::pressed() {
                ink
            } else {
                t.accent
            }
        } else {
            value.put(saved.label());
            if saved == ChannelSource::None {
                dim
            } else {
                ink
            }
        };
        widgets::text_right(display, glyph_cache, win, font, (223, y), &value, color);
    }
    let (left, right) = if view.locked {
        ("Locked while armed", "")
    } else if view.learning.is_some() {
        ("Back: cancel", "")
    } else {
        ("Center: learn", "L/R: pick")
    };
    widgets::footer(display, glyph_cache, win, left, right);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crsf::{CHANNEL_MID, SWITCH_HIGH, SWITCH_LOW, SWITCH_MIDDLE};

    const REST: [u16; 4] = [CHANNEL_MID, CHANNEL_MID, CHANNEL_MIN, CHANNEL_MID];

    #[test]
    fn a_flipped_switch_is_learned() {
        let before = SWITCH_LOW as u32 | (SWITCH_MIDDLE as u32) << 10;
        let learn = Learn::new(6, REST, before);
        assert_eq!(learn.detect(REST, before), None);
        let after = SWITCH_LOW as u32 | (SWITCH_HIGH as u32) << 10;
        assert_eq!(learn.detect(REST, after), Some(ChannelSource::ThreePos2));
        // A switch appearing (absent before) is not a move.
        assert_eq!(learn.detect(REST, before | (SWITCH_HIGH as u32) << 2), None);
    }

    #[test]
    fn the_stick_moved_furthest_is_learned_once_past_the_threshold() {
        let learn = Learn::new(0, REST, 0);
        let mut sticks = REST;
        sticks[0] += 100;
        sticks[2] += STICK_MOVED - 1;
        assert_eq!(learn.detect(sticks, 0), None, "small moves are noise");
        sticks[2] = CHANNEL_MAX;
        assert_eq!(learn.detect(sticks, 0), Some(ChannelSource::Throttle));
        let mut sticks = REST;
        sticks[3] = CHANNEL_MIN;
        assert_eq!(learn.detect(sticks, 0), Some(ChannelSource::Yaw));
    }

    #[test]
    fn arm_channel_learns_switches_only() {
        let learn = Learn::new(ARM_CHANNEL, REST, SWITCH_LOW as u32);
        let mut sticks = REST;
        sticks[1] = CHANNEL_MAX;
        assert_eq!(learn.detect(sticks, SWITCH_LOW as u32), None);
        assert_eq!(
            learn.detect(sticks, SWITCH_HIGH as u32),
            Some(ChannelSource::TwoPos1)
        );
    }

    #[test]
    fn picking_by_hand_wraps_and_skips_sticks_on_arm() {
        assert_eq!(
            step_source(0, ChannelSource::ThreePos4, true),
            ChannelSource::None
        );
        assert_eq!(
            step_source(0, ChannelSource::None, false),
            ChannelSource::ThreePos4
        );
        assert_eq!(
            step_source(0, ChannelSource::None, true),
            ChannelSource::Roll
        );
        assert_eq!(
            step_source(ARM_CHANNEL, ChannelSource::None, true),
            ChannelSource::TwoPos1
        );
        assert_eq!(
            step_source(ARM_CHANNEL, ChannelSource::TwoPos1, false),
            ChannelSource::None
        );
    }

    /// `SUPREN_UI_DUMP=/some/dir cargo test -p supren-core dump_channels -- --ignored`
    #[test]
    #[ignore = "writes images; run by hand"]
    fn dump_channels() {
        let mut cache = common::GlyphCache::new();
        common::warm_glyph_cache(&mut cache);
        let map = crate::settings::Profile::const_default().channels.sources();
        widgets::dump_page("channels", |strip, y0| {
            render_strip(
                strip,
                &mut cache,
                &map,
                View {
                    selected: 5,
                    learning: Some(5),
                    editing: Some((6, ChannelSource::Yaw)),
                    locked: false,
                },
                y0,
                32,
            );
        });
    }
}
