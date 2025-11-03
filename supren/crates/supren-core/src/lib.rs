#![no_std]

pub mod app;
pub mod io;
pub mod settings;

// Re-export key types
pub use app::{App, AppConfig, AppState};
pub use io::{
    ButtonAction, EncoderAction, RadioIO, RadioIOConfig, RadioIOState, SwitchAction,
    ThreePosSwitchPosition, TwoPosSwitchPosition, UIButtons, TrimButtons, Switches,
};
pub use settings::{GlobalSettings, Profile, AppCache, StorageKey, VERSION, NUM_PROFILES};