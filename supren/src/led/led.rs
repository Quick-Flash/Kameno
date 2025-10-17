use embassy_rp::Peri;
use embassy_time::{Duration, Ticker};
use embassy_rp::gpio::Output;
use embassy_rp::{
    pio::{Common, StateMachine},
    pio_programs::ws2812::{PioWs2812, PioWs2812Program}
};
use embassy_rp::peripherals::{PIO0, DMA_CH1, PIN_21};
use panic_probe as _;
use smart_leds::RGB8;
use embassy_sync::signal::Signal;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;

pub static LED_COLOR: Signal<CriticalSectionRawMutex, LedColor> = Signal::new();
pub static LED_BRIGHTNESS: Signal<CriticalSectionRawMutex, u8> = Signal::new();

#[derive(Clone, Copy, Debug)]
pub enum LedColor {
    Off,
    Red,
    Green,
    Blue,
    Yellow,
    Cyan,
    Magenta,
    White,
    Orange,
    Purple,
    Pink,
    // Add more as needed
}

impl LedColor {
    pub fn to_rgb8(self, brightness: u8) -> RGB8 {
        let (r, g, b) = match self {
            LedColor::Off => (0, 0, 0),
            LedColor::Red => (255, 0, 0),
            LedColor::Green => (0, 255, 0),
            LedColor::Blue => (0, 0, 255),
            LedColor::Yellow => (255, 255, 0),
            LedColor::Cyan => (0, 255, 255),
            LedColor::Magenta => (255, 0, 255),
            LedColor::White => (255, 255, 255),
            LedColor::Orange => (255, 165, 0),
            LedColor::Purple => (128, 0, 128),
            LedColor::Pink => (255, 192, 203),
        };
        
        // Apply brightness scaling
        RGB8::new(
            ((r as u16 * brightness as u16) / 255) as u8,
            ((g as u16 * brightness as u16) / 255) as u8,
            ((b as u16 * brightness as u16) / 255) as u8,
        )
    }
}

#[embassy_executor::task]
pub async fn neopixel_task(
    neo: Peri<'static, PIN_21>,
    dma: Peri<'static, DMA_CH1>,
    mut common: Common<'static, PIO0>,
    sm0: StateMachine<'static, PIO0, 0>,
    mut led: Output<'static>
) {
    let mut brightness: u8 = 25;
    let mut current_color = LedColor::Off;   
    
    let mut data = [RGB8::default(); 1];
    let program = PioWs2812Program::new(&mut common);
    let mut ws2812 = PioWs2812::new(&mut common, sm0, dma, neo, &program);


    let mut ticker = Ticker::every(Duration::from_millis(100));
    
    loop {
        // Check for color updates
        if let Some(new_color) = LED_COLOR.try_take() {
            current_color = new_color;
            data[0] = current_color.to_rgb8(brightness);
            ws2812.write(&data).await;
        }
        
        // Check for brightness updates
        if let Some(new_brightness) = LED_BRIGHTNESS.try_take() {
            brightness = new_brightness;
            data[0] = current_color.to_rgb8(brightness);
            ws2812.write(&data).await;
        }
        
        ticker.next().await;
    }
}
