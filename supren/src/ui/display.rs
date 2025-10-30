use embassy_rp::gpio::Output;
use embassy_rp::peripherals::{DMA_CH0, PIN_22, PIN_23, SPI0};
use embassy_rp::{Peri, spi};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::{Channel, Receiver};

use display_interface_spi::SPIInterface;
use embedded_graphics::{
    image::{Image, ImageRaw},
    mono_font::{MonoFont, MonoTextStyleBuilder, ascii::*},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Alignment, Baseline, LineHeight, Text, TextStyleBuilder},
};
use oled_async::{Builder, prelude::*};

use crate::io::{ButtonAction, RadioIOState};
use crate::storage::get_cached_global_settings;
use core::fmt::Write;
use embassy_rp::spi::Spi;
use embassy_time::{Duration, Instant, Timer};
use embedded_graphics::image::GetPixel;
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
use embedded_graphics::text::TextStyle;
use embedded_hal_bus::spi::ExclusiveDevice;
use heapless::String;

const DISPLAY_WIDTH: i32 = 128;
const DISPLAY_HEIGHT: i32 = 160;

#[derive(Clone, Copy)]
pub enum Font {
    ExtraExtraSmall,
    ExtraSmall,
    Small,
    MediumSmall,
    Medium,
    MediumLarge,
    Large,
    LargeBold,
    Header,
}

impl Font {
    pub fn get_font(&self) -> &'static MonoFont<'static> {
        match self {
            Font::ExtraExtraSmall => &FONT_4X6,
            Font::ExtraSmall => &FONT_5X7,
            Font::Small => &FONT_5X8,
            Font::MediumSmall => &FONT_6X9,
            Font::Medium => &FONT_6X10,
            Font::MediumLarge => &FONT_6X12,
            Font::Large => &FONT_6X13,
            Font::LargeBold => &FONT_6X13_BOLD,
            Font::Header => &FONT_10X20,
        }
    }

    pub fn line_height(&self, spacing: i32) -> i32 {
        self.get_font().character_size.height as i32 + spacing
    }
}

pub struct TextLayout<'a, D> {
    disp: &'a mut D,
    font: Font,
    alignment: Alignment,
    baseline: Baseline,
    spacing: i32,
    y: i32,
    text_color: BinaryColor,
    // Cached styles
    char_style: MonoTextStyle<'static, BinaryColor>,
    text_style: TextStyle,
}

impl<'a, D> TextLayout<'a, D>
where
    D: DrawTarget<Color = BinaryColor>,
{
    pub fn new(
        disp: &'a mut D,
        font: Font,
        alignment: Alignment,
        baseline: Baseline,
        spacing: i32,
        start_y: i32,
    ) -> Self {
        let text_color = BinaryColor::On;
        let char_style = MonoTextStyleBuilder::new()
            .font(font.get_font())
            .text_color(text_color)
            .build();

        let text_style = TextStyleBuilder::new()
            .alignment(alignment)
            .baseline(baseline)
            .line_height(LineHeight::Pixels(spacing as u32)) // This only affects multi-line text
            .build();

        Self {
            disp,
            font,
            alignment,
            baseline,
            spacing,
            y: start_y, // Use start_y directly for predictability
            text_color,
            char_style,
            text_style,
        }
    }

    pub fn text(&mut self, text: &str) {
        // Use cached styles
        let anchor = match self.alignment {
            Alignment::Left => Point::new(0, self.y),
            Alignment::Center => Point::new(DISPLAY_WIDTH / 2, self.y),
            Alignment::Right => Point::new(DISPLAY_WIDTH, self.y),
        };

        Text::with_text_style(text, anchor, self.char_style, self.text_style)
            .draw(self.disp)
            .ok();

        // Increment y by font height + spacing
        self.y += self.font.line_height(self.spacing);
    }

    pub fn set_spacing(&mut self, spacing: i32) {
        self.spacing = spacing;
    }

    pub fn set_font(&mut self, font_size: Font) {
        self.font = font_size;

        self.char_style = MonoTextStyleBuilder::new()
            .font(self.font.get_font())
            .text_color(self.text_color)
            .build();
    }

    pub fn set_alignment(&mut self, alignment: Alignment) {
        self.alignment = alignment;

        self.text_style = TextStyleBuilder::new()
            .alignment(self.alignment)
            .baseline(self.baseline)
            .line_height(LineHeight::Pixels(self.spacing as u32))
            .build();
    }
}

macro_rules! format_array {
    ($($arg:tt)*) => {{
        let mut s: String<64> = String::new();
        let _ = write!(&mut s, $($arg)*);
        s
    }};
}

/// A custom drawable that only draws `BinaryColor::On` pixels
/// from a `ImageRaw<BinaryColor>`, skipping `Off` pixels.
struct TransparentImage<'a> {
    raw: &'a ImageRaw<'a, BinaryColor>,
    pos: Point,
}

impl<'a> TransparentImage<'a> {
    fn new(raw: &'a ImageRaw<BinaryColor>, pos: Point) -> Self {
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
        // Get the image size using the `Image` trait's .size() method
        let size = self.raw.size();

        // Manually iterate over all X and Y coordinates
        for y in 0..size.height as i32 {
            for x in 0..size.width as i32 {
                let p = Point::new(x, y);

                // Get the pixel color at (x, y) using the `Image` trait
                // We only draw it if it's `On`
                if self.raw.pixel(p) == Some(BinaryColor::On) {
                    // Translate the pixel position to the target's coordinate system
                    // and draw it.
                    Pixel(p + self.pos, BinaryColor::On).draw(target)?;
                }
            }
        }

        Ok(())
    }
}

// Display update message
pub struct DisplayData {
    pub counter: u32,
    pub work_time_us: u32,
    pub target_fps: u16,
    pub target_frame_us: u64,
    pub io_state: RadioIOState,
}

// Channel type for sending display updates
pub type DisplayChannel = Channel<CriticalSectionRawMutex, DisplayData, 2>;

// UI state machine for menu switching
#[derive(Clone, Copy)]
pub enum UIState {
    Startup { startup_time: Instant },
    MainMenu,
    Calibration,
    About,
}

struct UIStateMachine {
    state: UIState,
}

impl UIStateMachine {
    fn new() -> Self {
        UIStateMachine {
            state: UIState::Startup {
                startup_time: Instant::now(),
            },
        }
    }

    fn transition(&mut self) {
        match self.state {
            UIState::Startup { startup_time } => {
                if startup_time.elapsed().as_millis()
                    >= get_cached_global_settings().startup_time_ms as u64
                {
                    self.state = UIState::MainMenu;
                }
            }
            UIState::MainMenu => {}
            UIState::Calibration => {}
            UIState::About => {}
        }
    }
}

#[embassy_executor::task]
pub async fn display_task(
    spi: Peri<'static, SPI0>,
    sck: Peri<'static, PIN_22>,
    mosi: Peri<'static, PIN_23>,
    dma: Peri<'static, DMA_CH0>,
    cs: Output<'static>,
    dc: Output<'static>,
    mut reset: Output<'static>,
    receiver: Receiver<'static, CriticalSectionRawMutex, DisplayData, 2>,
) {
    use embassy_rp::spi::Config as SpiConfig;
    use embassy_time::Delay;
    let mut delay = Delay;

    // Configure SPI
    let mut spi_config = SpiConfig::default();
    spi_config.frequency = 62_500_000;
    spi_config.phase = spi::Phase::CaptureOnFirstTransition;
    spi_config.polarity = spi::Polarity::IdleLow;

    // Initialize the SPI peripheral
    let spi = Spi::new_txonly(spi, sck, mosi, dma, spi_config);

    let spi_dev = ExclusiveDevice::new(spi, cs, delay.clone()).expect("SPI device creation failed");
    let di = SPIInterface::new(spi_dev, dc);

    let raw_disp = Builder::new(oled_async::displays::sh1108::Sh1108_128_160 {})
        .with_rotation(DisplayRotation::Rotate180)
        .connect(di);

    let mut disp: GraphicsMode<_, _> = raw_disp.into();

    disp.reset(&mut reset, &mut delay).unwrap();
    disp.init().await.unwrap();

    // Initialize the UI state machine
    let mut ui_state_machine = UIStateMachine::new();

    let mut data = receiver.receive().await;

    // TODO allow this to be updated if the settings are updated
    let target_fps = get_cached_global_settings().target_fps;
    let target_frame_us: Duration = Duration::from_micros((1_000_000 / target_fps as u32) as u64);
    let mut next_update_instant = Instant::now();

    // Main display loop
    loop {
        if let Ok(new_data) = receiver.try_receive() {
            data = new_data;
        }

        // Clear and draw
        disp.clear();

        // Check for transition conditions
        ui_state_machine.transition();

        // Draw state machine UI
        match ui_state_machine.state {
            UIState::Startup { startup_time } => {
                const SUPREN_WIDTH: u32 = 94;
                const SUPREN_HEIGHT: u32 = 86;

                // Animation Parameters
                const START_Y: i32 = 164; // Y-coord to start (image bottom)
                const END_Y: i32 = -98; // Y-coord to end (image top)
                const SUPREN_Y: i32 = (DISPLAY_HEIGHT - SUPREN_HEIGHT as i32) / 2; // Y-coord for the text

                let animation_us = get_cached_global_settings().animation_time_ms as u32 * 1000;

                let elapsed_duration = next_update_instant
                    .checked_duration_since(startup_time)
                    .unwrap();
                let elapsed_us = elapsed_duration.as_micros() as u32;

                let animation_time_us = elapsed_us.min(animation_us);

                let total_movement = START_Y - END_Y;
                let movement = (total_movement * animation_time_us as i32) / animation_us as i32;

                let current_y = START_Y - movement;

                if current_y <= SUPREN_Y - 10 {
                    // Load the image data
                    let raw_supren: ImageRaw<BinaryColor> = ImageRaw::new(
                        include_bytes!("../../../assets/Supren-v2.raw"),
                        SUPREN_WIDTH,
                    );

                    // draw the image
                    let supren = Image::new(
                        &raw_supren,
                        Point::new((DISPLAY_WIDTH - SUPREN_WIDTH as i32) / 2, SUPREN_Y),
                    );
                    supren.draw(&mut disp).ok();
                }

                const QUETZAL_WIDTH: u32 = 124;
                const QUETZAL_HEIGHT: u32 = 98;
                // Cover up the Supren text so we can do a nice transition with the text appearing under the logo
                Rectangle::new(
                    Point::new(0, current_y),
                    Size::new(DISPLAY_WIDTH as u32, QUETZAL_HEIGHT - 33),
                )
                .into_styled(PrimitiveStyle::with_fill(BinaryColor::Off))
                .draw(&mut disp)
                .ok();

                // Load the image data
                let raw_quetzal: ImageRaw<BinaryColor> = ImageRaw::new(
                    include_bytes!("../../../assets/quetzalcoatlus-v2.raw"),
                    QUETZAL_WIDTH,
                );

                // draw the image
                let quetzal = TransparentImage::new(
                    &raw_quetzal,
                    Point::new((DISPLAY_WIDTH - QUETZAL_WIDTH as i32) / 2, current_y),
                );
                quetzal.draw(&mut disp).ok();
            }
            UIState::MainMenu => {
                // Calculate instantaneous FPS (with safety check)
                let (fps_whole, fps_decimal) = if data.work_time_us > 0 {
                    let fps_x10 = 10_000_000 / data.work_time_us;
                    (fps_x10 / 10, fps_x10 % 10)
                } else {
                    (0, 0)
                };

                let mut layout = TextLayout::new(
                    &mut disp,
                    Font::LargeBold,
                    Alignment::Left,
                    Baseline::Top,
                    0,
                    0,
                );

                layout.text(&format_array!("Count: {}", data.counter));
                layout.text(&format_array!("Target: {} FPS", data.target_fps));
                layout.text(&format_array!("Work: {} us", data.work_time_us));
                layout.text(&format_array!("FPS: {}.{}", fps_whole, fps_decimal));

                match data.io_state.ui.left {
                    ButtonAction::None => {
                        layout.text("left none");
                    }
                    ButtonAction::Pressed => {
                        layout.text("left pressed");
                    }
                    ButtonAction::Released => {
                        layout.text("left released");
                    }
                    ButtonAction::Tapped => {
                        layout.text("left tapped");
                    }
                    ButtonAction::DoubleTapped => {
                        layout.text("left double tapped");
                    }
                    ButtonAction::Held => {
                        layout.text("left held");
                    }
                }
            }
            UIState::Calibration => {}
            UIState::About => {}
        }

        // Flush to physical display
        disp.flush().await.unwrap();

        // update at the configured FPS
        next_update_instant += target_frame_us;
        Timer::at(next_update_instant).await;
    }
}

// Helper function to format encoder state as binary string
fn format_encoder_binary(state: u16) -> String<16> {
    let mut result = String::<16>::new();
    for i in (0..15).rev() {
        if (state & (1 << i)) == 0 {
            result.push('0').ok(); // LOW = pressed
        } else {
            result.push('1').ok(); // HIGH = not pressed
        }
    }
    result
}

// Helper function to show which encoder positions are pressed
fn format_encoder_pressed(state: u16) -> String<16> {
    let mut result = String::<16>::new();
    let mut first = true;

    for i in 0..15 {
        if (state & (1 << i)) == 0 {
            // LOW = pressed
            if !first {
                result.push(',').ok();
            }
            // Convert to char and push
            let digit = b'0' + i;
            result.push(digit as char).ok();
            first = false;
        }
    }
    result
}
