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
use crate::ui::font::{Font, TextLayout};
use crate::ui::menu::MenuState;

use task_runtime::cpu_monitor::TaskCpuStats;

pub const DISPLAY_WIDTH: i32 = 128;
pub const DISPLAY_HEIGHT: i32 = 160;

macro_rules! format_array {
    ($($arg:tt)*) => {{
        let mut s: String<64> = String::new();
        let _ = write!(&mut s, $($arg)*);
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
pub struct DisplayData {
    pub counter: u32,
    pub target_fps: u16,
    pub target_frame_us: u64,
    pub io_state: RadioIOState,
}

/// Renders the current menu state to the display
pub fn render_display<D, const N: usize>(
    display: &mut D,
    menu_state: &MenuState,
    data: &DisplayData,
    cpu_stats: &[TaskCpuStats; N],
    current_instant_us: u64,
    startup_instant_us: u64,
    settings: &GlobalSettings,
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
            render_calibration(display);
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

fn render_main_menu<D, const N: usize>(
    display: &mut D,
    data: &DisplayData,
    cpu_stats: &[TaskCpuStats; N],
) where
    D: DrawTarget<Color = BinaryColor>,
{
    use crate::io::ButtonAction;

    let mut layout = TextLayout::new(
        display,
        Font::LargeBold,
        Alignment::Left,
        Baseline::Top,
        0,
        0,
    );

    layout.set_font(Font::ExtraSmall);
    for stat in cpu_stats.iter() {
        if stat.run_count == 0 {
            continue;
        }

        layout.text(&format_array!("{} [{}]:", stat.name, stat.core,));
        layout.text(&format_array!(
            "{:>4.1}% max {} min {}",
            stat.cpu_percent,
            stat.max_runtime_ticks,
            stat.min_runtime_ticks,
        ));
    }

    layout.set_font(Font::LargeBold);

    layout.text(&format_array!("Count: {}", data.counter));
    layout.text(&format_array!("Target: {} FPS", data.target_fps));

    match data.io_state.ui.left {
        ButtonAction::None => layout.text("left none"),
        ButtonAction::Pressed => layout.text("left pressed"),
        ButtonAction::Released => layout.text("left released"),
        ButtonAction::Tapped => layout.text("left tapped"),
        ButtonAction::DoubleTapped => layout.text("left double tapped"),
        ButtonAction::Held => layout.text("left held"),
        ButtonAction::HeldRepeating => layout.text("left held repeating"),
    }
}

fn render_calibration<D>(display: &mut D)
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

    layout.text("Calibration");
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

    layout.text("Settings");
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

    layout.text("About");
}
