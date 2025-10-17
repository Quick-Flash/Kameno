use embassy_rp::Peri;
use embassy_rp::gpio::Output;
use embassy_rp::peripherals::{DMA_CH0, PIN_22, PIN_23, SPI0};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::{Channel, Receiver};

use display_interface_spi::SPIInterface;
use embedded_graphics::{
    mono_font::{MonoFont, MonoTextStyleBuilder, ascii::*},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Alignment, LineHeight, Text, TextStyleBuilder},
};
use oled_async::{Builder, prelude::*};

use core::fmt::Write;
use embassy_rp::spi::Spi;
use embedded_hal_bus::spi::ExclusiveDevice;
use heapless::String;

const DISPLAY_WIDTH: usize = 128;
const DISPLAY_HEIGHT: usize = 160;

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
    spacing: i32,
    y: i32,
    text_color: BinaryColor,
}

impl<'a, D> TextLayout<'a, D>
where
    D: DrawTarget<Color = BinaryColor>,
{
    pub fn new(
        disp: &'a mut D,
        font: Font,
        alignment: Alignment,
        spacing: i32,
        start_y: i32,
    ) -> Self {
        Self {
            disp,
            font,
            alignment,
            spacing,
            y: start_y + 2 + font.line_height(0) / 2,
            text_color: BinaryColor::On,
        }
    }

    pub fn text_row(&mut self, text: &str) {
        let char_style = MonoTextStyleBuilder::new()
            .font(self.font.get_font())
            .text_color(self.text_color)
            .build();

        let text_style = TextStyleBuilder::new()
            .alignment(self.alignment)
            .line_height(LineHeight::Pixels(self.spacing as u32))
            .build();

        Text::with_text_style(text, Point::new(-1, self.y), char_style, text_style)
            .draw(self.disp)
            .ok();

        self.y += self.font.line_height(self.spacing);
    }

    pub fn set_spacing(&mut self, spacing: i32) {
        self.spacing = spacing;
    }

    pub fn set_font(&mut self, font_size: Font) {
        self.font = font_size;
    }

    pub fn set_alignment(&mut self, alignment: Alignment) {
        self.alignment = alignment;
    }
}

macro_rules! format_array {
    ($($arg:tt)*) => {{
        let mut s: String<64> = String::new();
        let _ = write!(&mut s, $($arg)*);
        s
    }};
}

// Display update message
pub struct DisplayData {
    pub counter: u32,
    pub work_time_us: u32,
    pub target_fps: u32,
    pub target_frame_us: u64,
    pub encoder_state: u8,
}

// Channel type for sending display updates
pub type DisplayChannel = Channel<CriticalSectionRawMutex, DisplayData, 2>;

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
    defmt::info!("Display task starting on core 1!");
    use embassy_rp::spi::Config as SpiConfig;
    use embassy_time::Delay;

    let mut delay = Delay;

    // Configure SPI
    let mut spi_config = SpiConfig::default();
    spi_config.frequency = 50_000_000;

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

    // Main display loop
    loop {
        // Wait for new data
        let data = receiver.receive().await;

        // Calculate instantaneous FPS (with safety check)
        let (fps_whole, fps_decimal) = if data.work_time_us > 0 {
            let fps_x10 = 10_000_000 / data.work_time_us;
            (fps_x10 / 10, fps_x10 % 10)
        } else {
            (0, 0)
        };

        // Decode encoder state - showing which positions are active (LOW = pressed)
        let encoder_binary = format_encoder_binary(data.encoder_state);
        let encoder_pressed = format_encoder_pressed(data.encoder_state);

        // Clear and draw
        disp.clear();

        let mut layout = TextLayout::new(&mut disp, Font::LargeBold, Alignment::Left, 0, 0);

        layout.text_row(&format_array!("Count: {}", data.counter));
        layout.text_row(&format_array!("Target: {} FPS", data.target_fps));
        layout.text_row(&format_array!("Work: {} us", data.work_time_us));
        layout.text_row(&format_array!("FPS: {}.{}", fps_whole, fps_decimal));

        // Display encoder state in binary format
        layout.text_row(&format_array!("Enc: {}", encoder_binary));

        // Display which positions are pressed
        if encoder_pressed.len() > 0 {
            layout.text_row(&format_array!("Pressed: {}", encoder_pressed));
        } else {
            layout.text_row(&format_array!("Pressed: None"));
        }

        // Flush to physical display
        disp.flush().await.unwrap();
    }
}

// Helper function to format encoder state as binary string
fn format_encoder_binary(state: u8) -> heapless::String<8> {
    let mut result = heapless::String::<8>::new();
    for i in (0..7).rev() {
        if (state & (1 << i)) == 0 {
            result.push('0').ok(); // LOW = pressed
        } else {
            result.push('1').ok(); // HIGH = not pressed
        }
    }
    result
}

// Helper function to show which encoder positions are pressed
fn format_encoder_pressed(state: u8) -> heapless::String<16> {
    let mut result = heapless::String::<16>::new();
    let mut first = true;

    for i in 0..7 {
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

// Alternative: If you want to treat it as a 7-bit binary number
fn encoder_as_decimal(state: u8) -> u8 {
    // Invert bits (LOW = 1, HIGH = 0) and mask to 7 bits
    (!state) & 0x7F
}

// Alternative display format showing position indicator
fn format_encoder_visual(state: u8) -> heapless::String<15> {
    let mut result = heapless::String::<15>::new();
    for i in 0..7 {
        if (state & (1 << i)) == 0 {
            result.push('*').ok(); // Pressed
        } else {
            result.push('.').ok(); // Not pressed
        }
        if i < 6 {
            result.push(' ').ok();
        }
    }
    result
}
