/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::fmt::Write;
use embedded_graphics::image::GetPixel;
use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
use embedded_graphics::{
    image::{Image, ImageRaw},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Alignment, Baseline},
};
use heapless::String;

use crate::io::RadioIOState;
use crate::settings::GlobalSettings;
use crate::ui::calibration::{CalibrationStep, CalibrationWizard};
use crate::ui::font::{Font, TextLayout};
use crate::ui::menu::MenuState;

use task_runtime::cpu_monitor::CpuStats;

pub const DISPLAY_WIDTH: i32 = 128;
pub const DISPLAY_HEIGHT: i32 = 160;

// Specialized fast formatter for decimal percentages (e.g., "45.6%")
macro_rules! format_percent {
    ($value:expr) => {{
        let tenths = ($value * 10.0) as i32;
        let whole = tenths / 10;
        let frac = tenths % 10;
        let mut s: String<4> = String::new();
        // Manual formatting to avoid write! overhead
        if whole >= 100 {
            let _ = s.push((b'0' + (whole / 100) as u8) as char);
            let _ = s.push((b'0' + ((whole / 10) % 10) as u8) as char);
            let _ = s.push((b'0' + (whole % 10) as u8) as char);
        } else if whole >= 10 {
            let _ = s.push((b'0' + (whole / 10) as u8) as char);
            let _ = s.push((b'0' + (whole % 10) as u8) as char);
        } else {
            let _ = s.push((b'0' + whole as u8) as char);
        }
        let _ = s.push('.');
        let _ = s.push((b'0' + frac as u8) as char);
        let _ = s.push('%');
        s
    }};
}

// Formatter for ticks + percentage
macro_rules! format_ticks_percent {
    ($ticks:expr, $percent:expr) => {{
        let percent_str = format_percent!($percent);
        let mut s: String<16> = String::new();
        // Manual integer formatting for ticks
        let mut ticks = $ticks;
        let mut buf = [0u8; 10];
        let mut len = 0;
        if ticks == 0 {
            buf[len] = b'0';
            len += 1;
        } else {
            while ticks > 0 {
                buf[len] = b'0' + (ticks % 10) as u8;
                len += 1;
                ticks /= 10;
            }
            // Reverse the buffer
            for i in 0..len / 2 {
                buf.swap(i, len - 1 - i);
            }
        }
        for i in 0..len {
            let _ = s.push(buf[i] as char);
        }
        let _ = s.push(' ');
        for c in percent_str.chars() {
            let _ = s.push(c);
        }
        s
    }};
}

// Specialized fast formatter for simple integers
macro_rules! format_int {
    ($($arg:tt)*) => {{
        let mut s: String<12> = String::new();
        let _ = write!(s, $($arg)*);
        s
    }};
}

/// A custom drawable that only draws `BinaryColor::On` pixels
/// from a `ImageRaw<BinaryColor>`, skipping `Off` pixels.
pub struct TransparentImage<'a> {
    raw: &'a ImageRaw<'a, BinaryColor>,
    pos: Point,
}

impl<'a> TransparentImage<'a> {
    pub fn new(raw: &'a ImageRaw<BinaryColor>, pos: Point) -> Self {
        Self { raw, pos }
    }
}

impl<'a> Drawable for TransparentImage<'a> {
    type Color = BinaryColor;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        let size = self.raw.size();

        for y in 0..size.height as i32 {
            for x in 0..size.width as i32 {
                let p = Point::new(x, y);

                if self.raw.pixel(p) == Some(BinaryColor::On) {
                    Pixel(p + self.pos, BinaryColor::On).draw(target)?;
                }
            }
        }

        Ok(())
    }
}

/// Display update message
#[derive(Clone, Copy)]
pub struct DisplayData<const N2: usize, const N3: usize> {
    pub counter: u32,
    pub target_fps: u16,
    pub target_frame_us: u64,
    pub io_state: RadioIOState<N2, N3>,
}

/// Renders the current menu state to the display
#[inline(never)]
#[unsafe(link_section = ".data.ramfunc")]
#[allow(clippy::too_many_arguments)]
pub fn render_display<D, const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>(
    display: &mut D,
    menu_state: &MenuState,
    data: &DisplayData<N2, N3>,
    cpu_stats: &CpuStats<TASKS, CORES>,
    current_instant_us: u64,
    startup_instant_us: u64,
    settings: &GlobalSettings,
    calibration: Option<&CalibrationWizard>,
) where
    D: DrawTarget<Color = BinaryColor>,
{
    match menu_state {
        MenuState::Startup { .. } => {
            render_startup(
                display,
                current_instant_us,
                startup_instant_us,
                settings.animation_time_ms,
            );
        }
        MenuState::MainMenu => {
            render_main_menu(display, data, cpu_stats);
        }
        MenuState::Calibration => {
            render_calibration(display, calibration);
        }
        MenuState::Settings => {
            render_settings(display);
        }
        MenuState::About => {
            render_about(display);
        }
    }
}

fn render_startup<D>(
    display: &mut D,
    current_instant_us: u64,
    startup_instant_us: u64,
    animation_time_ms: u16,
) where
    D: DrawTarget<Color = BinaryColor>,
{
    const SUPREN_WIDTH: u32 = 94;
    const SUPREN_HEIGHT: u32 = 86;
    const START_Y: i32 = 164;
    const END_Y: i32 = -98;
    const SUPREN_Y: i32 = (DISPLAY_HEIGHT - SUPREN_HEIGHT as i32) / 2;

    let animation_us = animation_time_ms as u32 * 1000;
    let elapsed_us = current_instant_us.saturating_sub(startup_instant_us) as u32;
    let animation_time_us = elapsed_us.min(animation_us);

    let total_movement = START_Y - END_Y;
    let movement = (total_movement * animation_time_us as i32) / animation_us as i32;
    let current_y = START_Y - movement;

    if current_y <= SUPREN_Y - 10 {
        let raw_supren: ImageRaw<BinaryColor> = ImageRaw::new(
            include_bytes!("../../../../../assets/Supren-v2.raw"),
            SUPREN_WIDTH,
        );

        let supren = Image::new(
            &raw_supren,
            Point::new((DISPLAY_WIDTH - SUPREN_WIDTH as i32) / 2, SUPREN_Y),
        );
        supren.draw(display).ok();
    }

    const QUETZAL_WIDTH: u32 = 124;
    const QUETZAL_HEIGHT: u32 = 98;

    Rectangle::new(
        Point::new(0, current_y),
        Size::new(DISPLAY_WIDTH as u32, QUETZAL_HEIGHT - 33),
    )
    .into_styled(PrimitiveStyle::with_fill(BinaryColor::Off))
    .draw(display)
    .ok();

    let raw_quetzal: ImageRaw<BinaryColor> = ImageRaw::new(
        include_bytes!("../../../../../assets/quetzalcoatlus-v2.raw"),
        QUETZAL_WIDTH,
    );

    let quetzal = TransparentImage::new(
        &raw_quetzal,
        Point::new((DISPLAY_WIDTH - QUETZAL_WIDTH as i32) / 2, current_y),
    );
    quetzal.draw(display).ok();
}

#[inline]
fn render_main_menu<D, const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>(
    display: &mut D,
    data: &DisplayData<N2, N3>,
    cpu_stats: &CpuStats<TASKS, CORES>,
) where
    D: DrawTarget<Color = BinaryColor>,
{
    use crate::io::ButtonAction;

    let mut layout = TextLayout::new(
        display,
        Font::Header,
        Alignment::Center,
        Baseline::Top,
        0,
        0,
    );

    layout.text_newline("CPU USAGE");

    layout.set_font(Font::Medium);
    layout.set_alignment(Alignment::Left);

    layout.text_no_newline("TASK");
    layout.set_alignment(Alignment::Right);
    layout.text_newline("AVG TICKS    % ");
    layout.set_alignment(Alignment::Left);

    for executor_stat in cpu_stats.executor_stats.iter() {
        layout.set_font(Font::MediumSmall);
        layout.text_no_newline(&format_int!("CORE {}: ", executor_stat.core));

        layout.set_alignment(Alignment::Right);
        layout.text_newline(&format_ticks_percent!(
            executor_stat.task_ticks,
            executor_stat.total_cpu_percent
        ));

        layout.set_alignment(Alignment::Left);

        for task_stat in cpu_stats.task_stats.iter() {
            if task_stat.core != executor_stat.core {
                continue;
            }

            layout.text_no_newline(task_stat.name);
            layout.text_no_newline(":");

            layout.set_alignment(Alignment::Right);
            layout.text_newline(&format_ticks_percent!(
                task_stat.avg_runtime_ticks,
                task_stat.cpu_percent
            ));
            layout.set_alignment(Alignment::Left);
        }
        layout.text_newline(&format_int!("Idle: {}", executor_stat.non_task_ticks));
        layout.add_space();
    }

    layout.text_newline(&format_int!("Count: {}", data.counter));
    layout.text_newline(&format_int!("Target: {} FPS", data.target_fps));

    match data.io_state.ui.left {
        ButtonAction::None => layout.text_newline("left none"),
        ButtonAction::Pressed => layout.text_newline("left pressed"),
        ButtonAction::Released => layout.text_newline("left released"),
        ButtonAction::Tapped => layout.text_newline("left tapped"),
        ButtonAction::DoubleTapped => layout.text_newline("left double tapped"),
        ButtonAction::Held => layout.text_newline("left held"),
        ButtonAction::HeldRepeating => layout.text_newline("left held repeating"),
    }
}

fn render_calibration<D>(display: &mut D, wizard: Option<&CalibrationWizard>)
where
    D: DrawTarget<Color = BinaryColor>,
{
    let mut layout = TextLayout::new(
        display,
        Font::Header,
        Alignment::Center,
        Baseline::Top,
        2,
        5,
    );
    layout.text_newline("CALIBRATE");

    let Some(w) = wizard else {
        return;
    };

    if w.settling {
        layout.set_font(Font::Medium);
        layout.add_space();
        layout.text_newline("DON'T PRESS");
        layout.text_newline("ANYTHING");
        layout.add_space();
        layout.text_newline("Learning");
        layout.text_newline("resting state");
        return;
    }

    layout.set_font(Font::Medium);
    layout.text_newline(&format_int!(
        "Step {} / {}",
        w.step.index() + 1,
        CalibrationStep::TOTAL
    ));

    layout.add_space();

    let (action, name) = w.step.prompt();
    layout.set_font(Font::LargeBold);
    layout.text_newline(action);
    layout.set_font(Font::Header);
    layout.text_newline(name);
}

fn render_settings<D>(display: &mut D)
where
    D: DrawTarget<Color = BinaryColor>,
{
    let mut layout = TextLayout::new(
        display,
        Font::LargeBold,
        Alignment::Center,
        Baseline::Middle,
        0,
        50,
    );

    layout.text_newline("Settings");
}

fn render_about<D>(display: &mut D)
where
    D: DrawTarget<Color = BinaryColor>,
{
    let mut layout = TextLayout::new(
        display,
        Font::LargeBold,
        Alignment::Center,
        Baseline::Middle,
        0,
        50,
    );

    layout.text_newline("About");
}
