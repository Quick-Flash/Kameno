mod actions;
mod button;
mod config;
mod detector;
mod encoder;
mod radio_io;
mod state;
mod switch;
mod trim_button;

pub use actions::*;
pub use config::*;
pub use encoder::Encoder;
pub use radio_io::RadioIO;
pub use state::*;

pub const TWO_POS_SWITCH_MAX_COUNT: usize = 4;
pub const THREE_POS_SWITCH_MAX_COUNT: usize = 4;
