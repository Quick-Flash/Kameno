#![no_std]

pub mod app;
pub mod io;
pub mod settings;
pub mod ui;

// Re-export key types
pub use app::{App, AppConfig, AppState};
pub use io::{
    ButtonAction, EncoderAction, RadioIO, RadioIOConfig, RadioIOState, SwitchAction, Switches,
    ThreePosSwitchPosition, TrimButtons, TwoPosSwitchPosition, UIControls,
};
pub use settings::{AppCache, GlobalSettings, NUM_PROFILES, Profile, StorageKey, VERSION};
pub use ui::display::DisplayData;
