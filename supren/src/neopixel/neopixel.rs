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

/// Input a value 0 to 255 to get a color value
/// The colours are a transition r - g - b - back to r.
fn wheel(mut wheel_pos: u8) -> RGB8 {
    wheel_pos = 255 - wheel_pos;
    if wheel_pos < 85 {
        return (255 - wheel_pos * 3, 0, wheel_pos * 3).into();
    }
    if wheel_pos < 170 {
        wheel_pos -= 85;
        return (0, wheel_pos * 3, 255 - wheel_pos * 3).into();
    }
    wheel_pos -= 170;
    (wheel_pos * 3, 255 - wheel_pos * 3, 0).into()
}

#[embassy_executor::task]
pub async fn led_task(
    neo: Peri<'static, PIN_21>,
    dma: Peri<'static, DMA_CH1>,
    mut common: Common<'static, PIO0>,
    sm0: StateMachine<'static, PIO0, 0>,
    mut led: Output<'static>
) {
    const NUM_LEDS: usize = 1;
    let mut data = [RGB8::default(); NUM_LEDS];
    let program = PioWs2812Program::new(&mut common);
    
    let mut ws2812 = PioWs2812::new(&mut common, sm0, dma, neo, &program);
    
    // Test with static colors first
    let mut ticker = Ticker::every(Duration::from_millis(500)); // Slower for testing
    
    let colors = [
        RGB8::new(255, 0, 0),   // Red
        RGB8::new(0, 255, 0),   // Green
        RGB8::new(0, 0, 255),   // Blue
        RGB8::new(255, 255, 0), // Yellow
        RGB8::new(0, 0, 0),     // Off
    ];
    
    let mut color_idx = 0;
    
    loop {
        led.toggle();
        defmt::info!("LED toggle, setting neopixel to color {}", color_idx);
        
        data[0] = colors[color_idx];
        ws2812.write(&data).await;
        
        color_idx = (color_idx + 1) % colors.len();
        ticker.next().await;
    }
}
