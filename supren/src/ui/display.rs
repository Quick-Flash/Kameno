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
#[derive(Clone, Copy)]
pub struct DisplayData {
    pub counter: u32,
    pub work_time_us: u32,
    pub target_fps: u32,
    pub target_frame_us: u64,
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
        .with_rotation(oled_async::prelude::DisplayRotation::Rotate180)
        .connect(di);

    let mut disp: GraphicsMode<_, _> = raw_disp.into();

    disp.reset(&mut reset, &mut delay).unwrap();
    disp.init().await.unwrap();

    // Main display loop
    loop {
        // Wait for new data
        let data = receiver.receive().await;

        // Calculate instantaneous FPS
        let fps_x10 = 10_000_000 / data.work_time_us;
        let fps_whole = fps_x10 / 10;
        let fps_decimal = fps_x10 % 10;

        // Clear and draw
        disp.clear();

        let mut layout = TextLayout::new(&mut disp, Font::Header, Alignment::Left, 0, 0);

        layout.text_row(&format_array!("Count: {}", data.counter));
        layout.text_row(&format_array!("Target: {} us", data.target_frame_us));
        layout.text_row(&format_array!("Target {} FPS", data.target_fps));
        layout.text_row(&format_array!("Work: {} us", data.work_time_us));
        layout.text_row(&format_array!("Inst. FPS: {}.{}", fps_whole, fps_decimal));

        // Flush to physical display
        disp.flush().await.unwrap();
    }
}
