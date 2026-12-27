/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A video of the album, in the photos' place while it plays: their
//! controls, their swipes, and their clock and weather.

use core::sync::atomic::Ordering::Relaxed;

use embassy_time::Timer;
use frame_ui::clock::{Face, STEPS};
use frame_ui::screens::overlay::{self, Action};
use frame_ui::touch::Event;
use log::warn;
use platform::board::Display;

use super::{BRIGHTNESS, Input, Mode, photos};
use crate::media::video::{Player, Poll};

/// How long the controls stay up after a touch.
const CONTROLS_MS: u32 = 8_000;
/// A finger that moves this far takes the video along.
const DRAG: i32 = 16;

/// More than a part of the clock takes to prepare.
const SPARE_US: u64 = 5_000;

/// Why the photos come back.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Leave {
    /// It has played, or cannot: on to the next photo.
    Ended,
    /// A finger moves it away, or something else came to the front.
    Moved,
    /// Its controls, which stay up, chose another album or order.
    Changed,
}

pub struct Screen {
    player: Option<Player>,
    controls_until: Option<u32>,
    /// The control under the finger.
    press: Option<overlay::Target>,
    /// The volume slider under the finger, saved when it lifts.
    volume: Option<u8>,
    pub leave: Leave,
}

impl Screen {
    pub fn new() -> Self {
        let player = Player::new();
        if player.is_none() {
            warn!("ui: no memory for videos");
        }
        Self { player, controls_until: None, press: None, volume: None, leave: Leave::Moved }
    }

    /// The screen comes to the front, or leaves it.
    pub fn show(&mut self, front: bool) {
        (self.controls_until, self.press, self.volume) = (None, None, None);
        if front {
            self.leave = Leave::Moved;
        }
        if let Some(player) = self.player.as_mut() {
            if front { player.open() } else { player.close() }
        }
    }

    /// The controls are shown.
    pub fn controls_up(&self) -> bool {
        self.controls_until.is_some()
    }

    fn controls<R>(&self, f: impl FnOnce(&overlay::Model<'_>) -> R) -> R {
        let volume = self.volume.unwrap_or_else(|| crate::settings::storage::read_cached(|c| c.global_settings.volume).min(100));
        photos::controls(volume, self.press, false, f)
    }

    pub async fn touch(&mut self, input: &Input) -> Option<Mode> {
        if self.controls_up() && crate::games::controller::held() {
            self.controls_until = Some(input.now_ms.wrapping_add(CONTROLS_MS));
        }
        let (x, y) = input.at();
        let on_controls = self.controls_until.is_some() && overlay::covers(input.start.0, input.start.1);
        if input.held() && !on_controls && input.delta.0.abs() > DRAG {
            return Some(Mode::Photo);
        }
        match input.event {
            Event::Down if on_controls => self.press = self.controls(|model| overlay::target(model, x, y)),
            Event::Tap if !on_controls => {
                self.controls_until = match self.controls_until {
                    Some(_) => None,
                    None => Some(input.now_ms.wrapping_add(CONTROLS_MS)),
                };
            }
            _ => {}
        }
        let press = self.press?;
        self.controls_until = Some(input.now_ms.wrapping_add(CONTROLS_MS));
        // `y` is not known any more once the finger has lifted; the
        // sliders keep the last value.
        let mut action = overlay::action(press, y);
        if input.held() {
            match action {
                Action::Brightness(value) => BRIGHTNESS.store(value, Relaxed),
                Action::Volume(value) => self.volume = Some(value),
                _ => {}
            }
            return None;
        }
        self.press = None;
        if let (Action::Volume(value), Some(last)) = (&mut action, self.volume.take()) {
            *value = last;
        }
        let next = photos::act(action).await;
        if action == Action::Order {
            // The photos show the new order.
            self.leave = Leave::Changed;
            return Some(Mode::Photo);
        }
        next
    }

    /// Show the next picture when it is due, or wait a moment. Returns the
    /// screen to go to, if any.
    /// `face`: the photos' clock and weather, too large to have twice.
    pub async fn frame(&mut self, display: &mut Display, now_ms: u32, face: &mut Face) -> Option<Mode> {
        if self.controls_until.is_some_and(|until| until.wrapping_sub(now_ms) as i32 <= 0) {
            self.controls_until = None;
        }
        let poll = self.player.as_mut().map_or(Poll::Bad("no memory"), Player::poll);
        let player = match (poll, self.player.as_mut()) {
            (Poll::Wait, _) => {
                Timer::after_millis(3).await;
                return None;
            }
            // Not from under the controls: once more, until they go.
            (Poll::Frame, Some(player)) if player.rounds == 0 || self.controls_until.is_some() => player,
            (Poll::Bad(why), _) => {
                warn!("video: not played: {}", why);
                self.leave = Leave::Ended;
                return Some(Mode::Photo);
            }
            (Poll::Frame, _) => {
                self.leave = Leave::Ended;
                return Some(Mode::Photo);
            }
        };
        let due = player.due();
        if player.too_late(due) {
            return None;
        }
        player.draw(display.back_buffer_in_blocks());
        let mut fb = display.back_buffer();
        let canvas = &mut super::canvas(&mut fb);
        if self.controls_until.is_some() {
            self.controls(|model| overlay::draw(canvas, model));
        } else {
            for step in 0..STEPS {
                face.draw(canvas, step);
                embassy_futures::yield_now().await;
            }
            // The next minute's clock, in the time left until the picture
            // is due: all at once, it would hold up a few pictures.
            let (corner, weather) = (crate::clock::on_photos(), crate::network::weather::on_photos());
            while face.advance(corner, weather) && platform::now_us() + SPARE_US < due {
                embassy_futures::yield_now().await;
            }
        }
        Timer::at(embassy_time::Instant::from_micros(due)).await;
        super::present(display).await;
        None
    }
}
