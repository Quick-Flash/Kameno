/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub mod analyze;
pub mod build;
pub mod deploy;
pub mod device;
pub mod gb_play_device;
pub mod gb_upload;
pub mod license_checker;
pub mod nes_play_device;
pub mod nes_upload;
pub mod no_panic;
pub mod play_device;
pub mod ram_code;
pub mod scheduler_compare;
pub mod stack_high_water;
pub mod unused_deps;
pub use stack_high_water::stack_high_water;
pub use unused_deps::unused_dependencies;

pub use analyze::{MemoryInfo, analyze, read_memory_summary};
pub use build::{
    DynError, PANIC_FIXTURE_ELF, build, build_diagnostics, build_diagnostics_usb, build_gui,
    build_panic_check_diagnostics_elf, build_panic_check_elf, build_panic_fixture, check_gui,
    clean, clean_firmware, clippy, fmt, regenerate_panic_fixture, run_command, run_diagnostics,
    run_gui, run_probe, test,
};
pub use deploy::deploy;
pub use device::{
    USB_PID, USB_VID, find_rp2350_mount, find_supren_port, is_bootsel_mode, try_usb_bootloader,
};
pub use license_checker::check_licenses;
pub use no_panic::no_panic;
