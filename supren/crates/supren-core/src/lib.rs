#![no_std]

pub mod app;
pub mod io;

// Re-export key types
pub use app::{App, AppConfig, AppState};
pub use io::{
    ButtonAction, EncoderAction, RadioIO, RadioIOConfig, RadioIOState, SwitchAction, Switches,
    ThreePosSwitchPosition, TrimButtons, TwoPosSwitchPosition, UIButtons,
};
