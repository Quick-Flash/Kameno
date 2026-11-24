/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![no_std]

#[cfg(target_os = "none")]
mod arch;
pub mod cpu_monitor;
#[cfg(feature = "fixed-signals")]
pub mod fixed_signal;
pub mod linker;
pub mod macros;
pub mod manifest;
pub mod perf;
pub mod task_handle;
pub mod trace;

#[cfg(any(feature = "diagnostics", test))]
mod diagnostics;

// Unit tests exercise accounting without a platform trace consumer. Integration
// tests supply their own lifecycle callbacks in their separate test binaries.
#[cfg(test)]
mod host_trace_stubs {
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_static_poll_start(_: u8, _: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_static_idle(_: u8, _: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_static_exec_begin(_: u8, _: u32, _: *const (), _: bool) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_static_exec_end(_: u8, _: u32, _: *const ()) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_poll_start(_: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_executor_idle(_: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_new(_: u32, _: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_end(_: u32, _: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_ready_begin(_: u32, _: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_exec_begin(_: u32, _: u32) {}
    #[unsafe(no_mangle)]
    pub extern "Rust" fn _embassy_trace_task_exec_end(_: u32, _: u32) {}
}
