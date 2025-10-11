// #![no_std]
// #![no_main]
//
// use defmt::*;
// use embassy_executor::Executor;
// use embassy_rp::{
//     bind_interrupts,
//     gpio::{Input, Pull},
//     multicore::{spawn_core1, Stack},
//     peripherals::{PIO0, DMA_CH0, PIN_21},
//     pio::{InterruptHandler, Pio},
//     pio_programs::ws2812::{PioWs2812, PioWs2812Program},
//     Peri,
// };
// use embassy_time::{Duration, Timer};
// use smart_leds::RGB8;
// use static_cell::StaticCell;
// use {defmt_rtt as _, panic_probe as _};
//
// bind_interrupts!(struct Irqs {
//     PIO0_IRQ_0 => InterruptHandler<PIO0>;
// });
//
// // ---- per-core executor stacks + static executors ----
// static mut CORE1_STACK: Stack<4096> = Stack::new();
// static EXECUTOR0: StaticCell<Executor> = StaticCell::new();
// static EXECUTOR1: StaticCell<Executor> = StaticCell::new();
//
// // ---- cheap shared flag between cores ----
// use core::sync::atomic::{AtomicBool, Ordering};
// static RUN_LIGHTS: AtomicBool = AtomicBool::new(false);
//
// #[cortex_m_rt::entry]
// fn main() -> ! {
//     let p = embassy_rp::init(Default::default());
//
//     // Input on PIN_4 with internal pull-down (switch to 3.3V when pressed)
//     let button = Input::new(p.PIN_4, Pull::Down);
//
//     // Move PIO/DMA/PIN resources to core1 by taking them out of `p`.
//     // We'll create the PIO WS2812 driver on core1.
//     let pio0 = p.PIO0;
//     let dma_ch0 = p.DMA_CH0;
//     let pin21 = p.PIN_21;
//
//     // Spawn core1: create executor1 and run core1_task (passing peripherals).
//     spawn_core1(
//         p.CORE1,
//         unsafe { &mut *core::ptr::addr_of_mut!(CORE1_STACK) },
//         move || {
//             let executor1 = EXECUTOR1.init(Executor::new());
//             executor1.run(|spawner| {
//                 unwrap!(spawner.spawn(core1_task(pio0, dma_ch0, pin21)));
//             });
//         },
//     );
//
//     // Start executor on core0 which monitors the button
//     let executor0 = EXECUTOR0.init(Executor::new());
//     executor0.run(|spawner| {
//         unwrap!(spawner.spawn(core0_task(button)));
//     });
// }
//
// // core0: monitors the switch and sets the atomic flag
// #[embassy_executor::task]
// async fn core0_task(button: Input<'static>) {
//     info!("core0: button monitor start");
//     loop {
//         let pressed = button.is_high();
//         RUN_LIGHTS.store(pressed, Ordering::Relaxed);
//         Timer::after(Duration::from_millis(50)).await;
//     }
// }
//
// #[embassy_executor::task]
// async fn core1_task(
//     pio0: Peri<'static, PIO0>,
//     dma_ch0: Peri<'static, DMA_CH0>,
//     pin21: Peri<'static, PIN_21>,
// ) {
//     info!("core1: ws2812 init");
//     let Pio { mut common, sm0, .. } = Pio::new(pio0, Irqs);
//     const NUM_LEDS: usize = 1;
//     let mut data = [RGB8::default(); NUM_LEDS];
//
//     let program = PioWs2812Program::new(&mut common);
//     let mut ws2812 = PioWs2812::new(&mut common, sm0, dma_ch0, pin21, &program);
//     let mut ticker = embassy_time::Ticker::every(Duration::from_millis(25));
//
//     loop {
//         if RUN_LIGHTS.load(Ordering::Relaxed) {
//             for j in 0..(256u32 * 3) {
//                 for i in 0..NUM_LEDS {
//                     data[i] = wheel(((i as u32 * 256 / NUM_LEDS as u32 + j) & 255) as u8);
//                 }
//                 ws2812.write(&data).await;
//                 ticker.next().await;
//                 if !RUN_LIGHTS.load(Ordering::Relaxed) {
//                     break;
//                 }
//             }
//         } else {
//             data.fill(RGB8::default());
//             ws2812.write(&data).await;
//             Timer::after(Duration::from_millis(100)).await;
//         }
//     }
// }
//
// fn wheel(mut wheel_pos: u8) -> RGB8 {
//     wheel_pos = 255 - wheel_pos;
//     if wheel_pos < 85 {
//         return (255 - wheel_pos * 3, 0, wheel_pos * 3).into();
//     }
//     if wheel_pos < 170 {
//         wheel_pos -= 85;
//         return (0, wheel_pos * 3, 255 - wheel_pos * 3).into();
//     }
//     wheel_pos -= 170;
//     (wheel_pos * 3, 255 - wheel_pos * 3, 0).into()
// }

#![no_std]
#![no_main]

// --- Imports ---
use embassy_rp::gpio::{Level, Output};
use embassy_rp::spi::{Spi, Config as SpiConfig};
use embassy_rp::config::Config as RpConfig;
use embassy_time::{Delay, Duration, Instant, Timer};
use embassy_executor::Spawner;

use embedded_graphics::{
    mono_font::{ascii::FONT_4X6, ascii::FONT_5X7, ascii::FONT_5X8, ascii::FONT_6X9, ascii::FONT_6X10, ascii::FONT_6X12, ascii::FONT_6X13, ascii::FONT_6X13_BOLD, ascii::FONT_10X20, MonoTextStyleBuilder, MonoFont},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Baseline, Text},
};
use oled_async::{prelude::*, Builder};
use display_interface_spi::SPIInterface;

use heapless::String;
use core::fmt::Write;

use embedded_hal_bus::spi::ExclusiveDevice;

use {defmt_rtt as _, panic_probe as _};

#[derive(Clone, Copy)]
pub enum FontSize {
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

impl FontSize {
    pub fn get_font(&self) -> &'static MonoFont<'static> {
        match self {
            FontSize::ExtraExtraSmall => &FONT_4X6,
            FontSize::ExtraSmall => &FONT_5X7,
            FontSize::Small => &FONT_5X8,
            FontSize::MediumSmall => &FONT_6X9,
            FontSize::Medium => &FONT_6X10,
            FontSize::MediumLarge => &FONT_6X12,
            FontSize::Large => &FONT_6X13,
            FontSize::LargeBold => &FONT_6X13_BOLD,
            FontSize::Header => &FONT_10X20,
        }
    }

    pub fn line_height(&self, spacing: i32) -> i32 {
        self.get_font().character_size.height as i32 + spacing
    }
}

#[derive(Clone, Copy)]
pub enum Justify {
    Left,
    Center,
    Right,
}

pub struct TextLayout<'a, D> {
    disp: &'a mut D,
    font_size: FontSize,
    justify: Justify,
    spacing: i32,
    y: i32,
    text_color: BinaryColor,
}

impl<'a, D> TextLayout<'a, D>
where
    D: DrawTarget<Color = BinaryColor>,
{
    pub fn new(disp: &'a mut D, font_size: FontSize, justify: Justify, spacing: i32, start_y: i32) -> Self {
        Self {
            disp,
            font_size,
            justify,
            spacing,
            y: start_y,
            text_color: BinaryColor::On,
        }
    }

    pub fn draw_line(&mut self, text: &str) {
        let font = self.font_size.get_font();
        let char_w = font.character_size.width as i32;
        let text_width = text.len() as i32 * char_w;
        let disp_width = 128;

        let x = match self.justify {
            Justify::Left => 0,
            Justify::Center => (disp_width - text_width) / 2,
            Justify::Right => disp_width - text_width,
        };

        let style = MonoTextStyleBuilder::new()
            .font(font)
            .text_color(self.text_color)
            .build();

        Text::with_baseline(text, Point::new(x, self.y), style, Baseline::Top)
            .draw(self.disp)
            .ok();

        // Advance to next line
        self.y += self.font_size.line_height(self.spacing);
    }
    
    pub fn set_spacing(&mut self, spacing: i32) {
        self.spacing = spacing;
    }

    pub fn set_font(&mut self, font_size: FontSize) {
        self.font_size = font_size;
    }

    pub fn set_justify(&mut self, justify: Justify) {
        self.justify = justify;
    }
}

macro_rules! format_array {
    ($($arg:tt)*) => {{
        let mut s: String<64> = String::new();
        let _ = write!(&mut s, $($arg)*);
        s
    }};
}

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    // 1. Initialize RP2350
    let p = embassy_rp::init(RpConfig::default());
    let mut delay = Delay;

    // Define the desired frame rate (10 updates per second = 100ms frame time)
    const TARGET_FPS: u32 = 120;
    const TARGET_FRAME_US: Duration = Duration::from_micros((1_000_000 / TARGET_FPS) as u64);
    // 2. Configure SPI
    let mut spi_config = SpiConfig::default();
    spi_config.frequency = 50_000_000;

    // 3. Init cs, dc and reset I/O pins
    let cs = Output::new(p.PIN_1, Level::High);
    let dc = Output::new(p.PIN_25, Level::High);
    let mut reset = Output::new(p.PIN_24, Level::High);

    // 4. Initialise the SPI peripheral
    let spi = Spi::new_txonly(
        p.SPI0,
        p.PIN_22, // SCK (Clock Pin for SPI0)
        p.PIN_23, // MOSI (Mosi Pin for SPI0)
        p.DMA_CH0, // DMA channel for asynchronous transfer
        spi_config,
    );

    // 5. Display Initialization
    
    let spi_dev = ExclusiveDevice::new(spi, cs, delay.clone()).expect("REASON");

    let di = SPIInterface::new(spi_dev, dc);

    let raw_disp = Builder::new(oled_async::displays::sh1108::Sh1108_128_160 {})
        .with_rotation(oled_async::prelude::DisplayRotation::Rotate180)
        .connect(di);

    let mut disp: GraphicsMode<_, _> = raw_disp.into();

    disp.reset(&mut reset, &mut delay).unwrap();

    disp.init().await.unwrap();

    // Initialize state variables
    let mut counter: u32 = 0;
    let mut next_update_instant = Instant::now();
    let mut last_frame_duration_us: u32 = 1000;

    // 7. Loop (Updated to show a frame counter with precise timing and FPS)
    loop {
        // --- 7.1 Timing Start ---
        let frame_start_instant = Instant::now();

        // 7.2 Update Counter
        counter = counter.wrapping_add(1);

        // 7.3 Draw New Frame
        disp.clear();

        // --- Instantaneous FPS Calculation (using last frame's time) ---
        // 10,000,000 = 1,000,000 us * 10 (scaling for 1 decimal place)
        // FPS_x10 = 10,000,000 / last_frame_duration_us
        let fps_x10 = 10_000_000 / last_frame_duration_us;
        let fps_whole = fps_x10 / 10;
        let fps_decimal = fps_x10 % 10;

        let mut layout = TextLayout::new(&mut disp, FontSize::Header, Justify::Left, 0, 0);

        layout.draw_line(&format_array!("Count: {}", counter));
        layout.draw_line(&format_array!("Target: {} us", TARGET_FRAME_US.as_micros()));
        layout.draw_line(&format_array!("Target {} FPS", TARGET_FPS));
        layout.draw_line(&format_array!("Work: {} us", last_frame_duration_us));
        layout.draw_line(&format_array!("Inst. FPS: {}.{}", fps_whole, fps_decimal));

        // 7.4 Flush Buffer (Updates the physical display)
        disp.flush().await.unwrap();

        // 7.6 Wait for next scheduled instant
        next_update_instant += TARGET_FRAME_US;
        Timer::at(next_update_instant).await;


        // --- 7.5 Measure Current Frame Work Time in Microseconds ---
        // Measure the total time for drawing AND flushing (the true work time).
        let time_spent_us = frame_start_instant.elapsed().as_micros() as u32;
        // Update state for next frame's FPS calculation. Ensure it's never 0.
        last_frame_duration_us = time_spent_us.max(1);
    }
}
