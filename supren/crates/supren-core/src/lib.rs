#![no_std]

pub mod app;
pub mod display;
pub mod font;
pub mod io;
pub mod menu;
pub mod settings;

// Re-export key types
pub use app::{App, AppConfig, AppState};
pub use display::DisplayData;
pub use io::{
    ButtonAction, EncoderAction, RadioIO, RadioIOConfig, RadioIOState, SwitchAction, Switches,
    ThreePosSwitchPosition, TrimButtons, TwoPosSwitchPosition, UIButtons,
};
pub use settings::{AppCache, GlobalSettings, NUM_PROFILES, Profile, StorageKey, VERSION};
