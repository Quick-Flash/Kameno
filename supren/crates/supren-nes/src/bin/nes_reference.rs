/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    unused_assignments,
    unused_mut
)]
#![feature(extern_types)]
#[macro_use]
extern crate c2rust_bitfields;
#[allow(unused_imports)]
use ::supren_nes;
extern "C" {
    pub type _IO_wide_data;
    pub type _IO_codecvt;
    pub type _IO_marker;
    static mut stdout: *mut FILE;
    static mut stderr: *mut FILE;
    fn fclose(__stream: *mut FILE) -> ::core::ffi::c_int;
    fn fopen(
        __filename: *const ::core::ffi::c_char,
        __modes: *const ::core::ffi::c_char,
    ) -> *mut FILE;
    fn fprintf(
        __stream: *mut FILE,
        __format: *const ::core::ffi::c_char,
        ...
    ) -> ::core::ffi::c_int;
    fn printf(__format: *const ::core::ffi::c_char, ...) -> ::core::ffi::c_int;
    fn fputc(__c: ::core::ffi::c_int, __stream: *mut FILE) -> ::core::ffi::c_int;
    fn putc(__c: ::core::ffi::c_int, __stream: *mut FILE) -> ::core::ffi::c_int;
    fn fread(
        __ptr: *mut ::core::ffi::c_void,
        __size: size_t,
        __n: size_t,
        __stream: *mut FILE,
    ) -> ::core::ffi::c_ulong;
    fn fseek(
        __stream: *mut FILE,
        __off: ::core::ffi::c_long,
        __whence: ::core::ffi::c_int,
    ) -> ::core::ffi::c_int;
    fn ftell(__stream: *mut FILE) -> ::core::ffi::c_long;
    fn strcmp(
        __s1: *const ::core::ffi::c_char,
        __s2: *const ::core::ffi::c_char,
    ) -> ::core::ffi::c_int;
    fn nes_init() -> *mut nes_t;
    fn nes_deinit(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn nes_run(nes: *mut nes_t);
    fn nes_load_rom(nes: *mut nes_t, nes_rom: *const uint8_t) -> ::core::ffi::c_int;
    fn nes_unload_rom(nes: *mut nes_t) -> ::core::ffi::c_int;
    fn strtoul(
        __nptr: *const ::core::ffi::c_char,
        __endptr: *mut *mut ::core::ffi::c_char,
        __base: ::core::ffi::c_int,
    ) -> ::core::ffi::c_ulong;
    fn malloc(__size: size_t) -> *mut ::core::ffi::c_void;
    fn free(__ptr: *mut ::core::ffi::c_void);
}
pub type __int8_t = i8;
pub type __uint8_t = u8;
pub type __int16_t = i16;
pub type __uint16_t = u16;
pub type __int32_t = i32;
pub type __uint32_t = u32;
pub type __uint64_t = u64;
pub type __off_t = ::core::ffi::c_long;
pub type __off64_t = ::core::ffi::c_long;
pub type int8_t = __int8_t;
pub type int16_t = __int16_t;
pub type int32_t = __int32_t;
pub type uint8_t = __uint8_t;
pub type uint16_t = __uint16_t;
pub type uint32_t = __uint32_t;
pub type uint64_t = __uint64_t;
pub type size_t = usize;
#[derive(Copy, Clone, BitfieldStruct)]
#[repr(C)]
pub struct _IO_FILE {
    pub _flags: ::core::ffi::c_int,
    pub _IO_read_ptr: *mut ::core::ffi::c_char,
    pub _IO_read_end: *mut ::core::ffi::c_char,
    pub _IO_read_base: *mut ::core::ffi::c_char,
    pub _IO_write_base: *mut ::core::ffi::c_char,
    pub _IO_write_ptr: *mut ::core::ffi::c_char,
    pub _IO_write_end: *mut ::core::ffi::c_char,
    pub _IO_buf_base: *mut ::core::ffi::c_char,
    pub _IO_buf_end: *mut ::core::ffi::c_char,
    pub _IO_save_base: *mut ::core::ffi::c_char,
    pub _IO_backup_base: *mut ::core::ffi::c_char,
    pub _IO_save_end: *mut ::core::ffi::c_char,
    pub _markers: *mut _IO_marker,
    pub _chain: *mut _IO_FILE,
    pub _fileno: ::core::ffi::c_int,
    #[bitfield(name = "_flags2", ty = "::core::ffi::c_int", bits = "0..=23")]
    pub _flags2: [u8; 3],
    pub _short_backupbuf: [::core::ffi::c_char; 1],
    pub _old_offset: __off_t,
    pub _cur_column: ::core::ffi::c_ushort,
    pub _vtable_offset: ::core::ffi::c_schar,
    pub _shortbuf: [::core::ffi::c_char; 1],
    pub _lock: *mut ::core::ffi::c_void,
    pub _offset: __off64_t,
    pub _codecvt: *mut _IO_codecvt,
    pub _wide_data: *mut _IO_wide_data,
    pub _freeres_list: *mut _IO_FILE,
    pub _freeres_buf: *mut ::core::ffi::c_void,
    pub _prevchain: *mut *mut _IO_FILE,
    pub _mode: ::core::ffi::c_int,
    pub _unused3: ::core::ffi::c_int,
    pub _total_written: __uint64_t,
    pub _unused2: [::core::ffi::c_char; 8],
}
pub type _IO_lock_t = ();
pub type FILE = _IO_FILE;
pub type nes = supren_nes::nes::nes;
pub type nes_mapper_t = supren_nes::nes::nes_mapper_t;
pub type nes_t = nes;
pub type nes_state_reader_t = nes_state_reader;
pub type nes_state_reader = supren_nes::nes::nes_state_reader;
pub type nes_state_writer_t = nes_state_writer;
pub type nes_state_writer = supren_nes::nes::nes_state_writer;
pub type nes_apu_t = nes_apu;
pub type nes_apu = supren_nes::nes::nes_apu;
pub type nes_apu_exp_t = supren_nes::nes::nes_apu_exp_t;
pub type vrc7_t = supren_nes::nes::vrc7_t;
pub type vrc7_slot_t = supren_nes::nes::vrc7_slot_t;
pub type nes_apu_mmc5_square_t = supren_nes::nes::nes_apu_mmc5_square_t;
pub type C2RustUnnamed = supren_nes::nes::C2RustUnnamed;
pub type C2RustUnnamed_0 = supren_nes::nes::C2RustUnnamed_0;
pub type C2RustUnnamed_1 = supren_nes::nes::C2RustUnnamed_1;
pub type C2RustUnnamed_2 = supren_nes::nes::C2RustUnnamed_2;
pub type C2RustUnnamed_3 = supren_nes::nes::C2RustUnnamed_3;
pub type C2RustUnnamed_4 = supren_nes::nes::C2RustUnnamed_4;
pub type dmc_t = supren_nes::nes::dmc_t;
pub type C2RustUnnamed_5 = supren_nes::nes::C2RustUnnamed_5;
pub type C2RustUnnamed_6 = supren_nes::nes::C2RustUnnamed_6;
pub type C2RustUnnamed_7 = supren_nes::nes::C2RustUnnamed_7;
pub type C2RustUnnamed_8 = supren_nes::nes::C2RustUnnamed_8;
pub type noise_t = supren_nes::nes::noise_t;
pub type C2RustUnnamed_9 = supren_nes::nes::C2RustUnnamed_9;
pub type C2RustUnnamed_10 = supren_nes::nes::C2RustUnnamed_10;
pub type C2RustUnnamed_11 = supren_nes::nes::C2RustUnnamed_11;
pub type C2RustUnnamed_12 = supren_nes::nes::C2RustUnnamed_12;
pub type C2RustUnnamed_13 = supren_nes::nes::C2RustUnnamed_13;
pub type C2RustUnnamed_14 = supren_nes::nes::C2RustUnnamed_14;
pub type C2RustUnnamed_15 = supren_nes::nes::C2RustUnnamed_15;
pub type C2RustUnnamed_16 = supren_nes::nes::C2RustUnnamed_16;
pub type triangle_t = supren_nes::nes::triangle_t;
pub type C2RustUnnamed_17 = supren_nes::nes::C2RustUnnamed_17;
pub type C2RustUnnamed_18 = supren_nes::nes::C2RustUnnamed_18;
pub type C2RustUnnamed_19 = supren_nes::nes::C2RustUnnamed_19;
pub type C2RustUnnamed_20 = supren_nes::nes::C2RustUnnamed_20;
pub type pulse_t = supren_nes::nes::pulse_t;
pub type C2RustUnnamed_21 = supren_nes::nes::C2RustUnnamed_21;
pub type C2RustUnnamed_22 = supren_nes::nes::C2RustUnnamed_22;
pub type C2RustUnnamed_23 = supren_nes::nes::C2RustUnnamed_23;
pub type C2RustUnnamed_24 = supren_nes::nes::C2RustUnnamed_24;
pub type C2RustUnnamed_25 = supren_nes::nes::C2RustUnnamed_25;
pub type C2RustUnnamed_26 = supren_nes::nes::C2RustUnnamed_26;
pub type nes_timing_t = supren_nes::nes::nes_timing_t;
pub type nes_ppu_t = nes_ppu;
pub type nes_ppu = supren_nes::nes::nes_ppu;
pub type C2RustUnnamed_27 = supren_nes::nes::C2RustUnnamed_27;
pub type C2RustUnnamed_28 = supren_nes::nes::C2RustUnnamed_28;
pub type C2RustUnnamed_29 = supren_nes::nes::C2RustUnnamed_29;
pub type C2RustUnnamed_30 = supren_nes::nes::C2RustUnnamed_30;
pub type C2RustUnnamed_31 = supren_nes::nes::C2RustUnnamed_31;
pub type sprite_info_t = supren_nes::nes::sprite_info_t;
pub type C2RustUnnamed_32 = supren_nes::nes::C2RustUnnamed_32;
pub type C2RustUnnamed_33 = supren_nes::nes::C2RustUnnamed_33;
pub type C2RustUnnamed_34 = supren_nes::nes::C2RustUnnamed_34;
pub type C2RustUnnamed_35 = supren_nes::nes::C2RustUnnamed_35;
pub type C2RustUnnamed_36 = supren_nes::nes::C2RustUnnamed_36;
pub type C2RustUnnamed_37 = supren_nes::nes::C2RustUnnamed_37;
pub type C2RustUnnamed_38 = supren_nes::nes::C2RustUnnamed_38;
pub type C2RustUnnamed_39 = supren_nes::nes::C2RustUnnamed_39;
pub type C2RustUnnamed_40 = supren_nes::nes::C2RustUnnamed_40;
pub type C2RustUnnamed_41 = supren_nes::nes::C2RustUnnamed_41;
pub type C2RustUnnamed_42 = supren_nes::nes::C2RustUnnamed_42;
pub type C2RustUnnamed_43 = supren_nes::nes::C2RustUnnamed_43;
pub type C2RustUnnamed_44 = supren_nes::nes::C2RustUnnamed_44;
pub type C2RustUnnamed_45 = supren_nes::nes::C2RustUnnamed_45;
pub type C2RustUnnamed_46 = supren_nes::nes::C2RustUnnamed_46;
pub type nes_cpu_t = nes_cpu;
pub type nes_cpu = supren_nes::nes::nes_cpu;
pub type nes_joypad_t = nes_joypad;
pub type nes_joypad = supren_nes::nes::nes_joypad;
pub type C2RustUnnamed_47 = supren_nes::nes::C2RustUnnamed_47;
pub type C2RustUnnamed_48 = supren_nes::nes::C2RustUnnamed_48;
pub type C2RustUnnamed_49 = supren_nes::nes::C2RustUnnamed_49;
pub type C2RustUnnamed_50 = supren_nes::nes::C2RustUnnamed_50;
pub type nes_rom_info_t = nes_rom_info;
pub type nes_rom_info = supren_nes::nes::nes_rom_info;
pub const SEEK_SET: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const SEEK_END: ::core::ffi::c_int = 2 as ::core::ffi::c_int;
#[inline]
unsafe extern "C" fn putchar(mut __c: ::core::ffi::c_int) -> ::core::ffi::c_int {
    return putc(__c, stdout);
}
pub const NES_DRAW_SIZE: ::core::ffi::c_int = NES_WIDTH * NES_HEIGHT;
pub const NES_WIDTH: ::core::ffi::c_int = 256 as ::core::ffi::c_int;
pub const NES_HEIGHT: ::core::ffi::c_int = 240 as ::core::ffi::c_int;
pub const NES_OK: ::core::ffi::c_int = 0 as ::core::ffi::c_int;
pub const NULL: *mut ::core::ffi::c_void = ::core::ptr::null_mut::<::core::ffi::c_void>();
struct RunnerConfig {
    limit: u32,
    stats: bool,
    raw_dir: Option<std::path::PathBuf>,
    raw_frames: Vec<u32>,
    input_masks: Vec<(u32, u16)>,
}
struct RunnerState {
    frames: u32,
    pcm_hash: u64,
    audio_samples: u64,
    lines: u64,
    frame: Vec<u32>,
    raw_write_failed: bool,
    region: supren_nes::cartridge::Region,
    prg_rom: *mut uint8_t,
    prg_ram: *mut uint8_t,
    chr: *mut uint8_t,
}
impl RunnerState {
    fn new() -> Self {
        Self {
            frames: 0,
            pcm_hash: 14695981039346656037,
            audio_samples: 0,
            lines: 0,
            frame: vec![0; NES_DRAW_SIZE as usize],
            raw_write_failed: false,
            region: supren_nes::cartridge::Region::Ntsc,
            prg_rom: ::core::ptr::null_mut(),
            prg_ram: ::core::ptr::null_mut(),
            chr: ::core::ptr::null_mut(),
        }
    }
}
static RUNNER_CONFIG: std::sync::OnceLock<RunnerConfig> = std::sync::OnceLock::new();
static RUNNER_CPU_BUS: supren_nes::bus::BusVtable = supren_nes::bus::BusVtable {
    prg_read: runner_prg_read,
    ram_read: runner_ram_read,
    ram_write: runner_ram_write,
    chr_read: runner_chr_read,
    chr_write: runner_chr_write,
};

#[no_mangle]
pub unsafe extern "C" fn nes_initex(nes: *mut nes_t) -> ::core::ffi::c_int {
    let state = Box::new(RunnerState::new());
    (*nes).output = supren_nes::output::OutputCallbacks {
        data: Box::into_raw(state) as *mut ::core::ffi::c_void,
        line: Some(runner_line),
        audio: Some(runner_audio),
        frame: Some(runner_frame),
    };
    0
}

#[no_mangle]
pub unsafe extern "C" fn nes_deinitex(nes: *mut nes_t) -> ::core::ffi::c_int {
    let data = (*nes).output.data as *mut RunnerState;
    (*nes).bus = supren_nes::bus::BusCallbacks {
        data: ::core::ptr::null_mut(),
        table: None,
    };
    (*nes).output = supren_nes::output::OutputCallbacks {
        data: ::core::ptr::null_mut(),
        line: None,
        audio: None,
        frame: None,
    };
    if !data.is_null() {
        drop(Box::from_raw(data));
    }
    0
}

unsafe fn runner_prg_read(data: *mut ::core::ffi::c_void, offset: u32) -> u8 {
    let state = &mut *(data as *mut RunnerState);
    *state.prg_rom.add(offset as usize)
}

unsafe fn runner_ram_read(data: *mut ::core::ffi::c_void, offset: u16) -> u8 {
    let state = &mut *(data as *mut RunnerState);
    *state.prg_ram.add((offset & 0x1fff) as usize)
}

unsafe fn runner_ram_write(data: *mut ::core::ffi::c_void, offset: u16, value: u8) {
    let state = &mut *(data as *mut RunnerState);
    *state.prg_ram.add((offset & 0x1fff) as usize) = value;
}

unsafe fn runner_chr_read(data: *mut ::core::ffi::c_void, offset: u32) -> u8 {
    let state = &mut *(data as *mut RunnerState);
    *state.chr.add(offset as usize)
}

unsafe fn runner_chr_write(data: *mut ::core::ffi::c_void, offset: u32, value: u8) {
    let state = &mut *(data as *mut RunnerState);
    *state.chr.add(offset as usize) = value;
}

unsafe fn runner_install_cpu_bus(nes: *mut nes_t) {
    let state = (*nes).output.data as *mut RunnerState;
    (*state).region = if (*nes).timing.frame_rate == 50 {
        supren_nes::cartridge::Region::Pal
    } else {
        supren_nes::cartridge::Region::Ntsc
    };
    if !matches!((*nes).nes_rom.mapper_number, 0 | 1 | 2 | 3 | 4 | 7 | 9) {
        return;
    }
    (*state).prg_rom = (*nes).nes_rom.prg_rom;
    (*state).prg_ram = (*nes).nes_rom.sram;
    (*state).chr = (*nes).nes_rom.chr_rom;
    (*nes).bus = supren_nes::bus::BusCallbacks {
        data: state as *mut ::core::ffi::c_void,
        table: Some(&RUNNER_CPU_BUS),
    };
    for bank in &mut (*nes).nes_cpu.prg_banks {
        *bank = ::core::ptr::null_mut();
    }
    for bank in &mut (*nes).nes_ppu.c2rust_unnamed_7.c2rust_unnamed.pattern_table {
        *bank = ::core::ptr::null_mut();
    }
}

unsafe fn runner_clear_cpu_bus_for_unload(nes: *mut nes_t) {
    let state = (*nes).output.data as *mut RunnerState;
    (*nes).bus = supren_nes::bus::BusCallbacks {
        data: ::core::ptr::null_mut(),
        table: None,
    };
    if !state.is_null() && !(*state).prg_rom.is_null() {
        for (index, bank) in (*nes).nes_cpu.prg_banks.iter_mut().enumerate() {
            *bank = (*state).prg_rom.add((*nes).prg_offsets[index] as usize);
        }
    }
    if !state.is_null() && !(*state).chr.is_null() {
        for (index, bank) in (*nes)
            .nes_ppu
            .c2rust_unnamed_7
            .c2rust_unnamed
            .pattern_table
            .iter_mut()
            .enumerate()
        {
            if bank.is_null() {
                *bank = (*state).chr.add((*nes).chr_offsets[index] as usize);
            }
        }
    }
}

unsafe fn runner_line(data: *mut ::core::ffi::c_void, y: uint16_t, indices: &[u8; 256], mask: u8) {
    let state = &mut *(data as *mut RunnerState);
    state.lines += 1;
    let offset = y as usize * NES_WIDTH as usize;
    for (x, index) in indices.iter().enumerate() {
        state.frame[offset + x] = supren_nes::output::rgb(*index, mask, state.region);
    }
}

unsafe fn runner_audio(data: *mut ::core::ffi::c_void, samples: &[u8]) {
    let state = &mut *(data as *mut RunnerState);
    state.audio_samples += samples.len() as u64;
    for sample in samples {
        state.pcm_hash = (state.pcm_hash ^ *sample as u64).wrapping_mul(1099511628211);
    }
}

unsafe fn runner_frame(data: *mut ::core::ffi::c_void, nes: *mut nes_t) {
    let state = &mut *(data as *mut RunnerState);
    emit_frame(state, nes, (*nes).nes_rom.sram);
    let config = RUNNER_CONFIG.get().expect("runner config initialized");
    if !config.input_masks.is_empty() {
        (*nes).nes_cpu.joypad.c2rust_unnamed.joypad = next_buttons(state.frames);
    }
    if state.frames >= config.limit {
        (*nes).nes_quit = 1;
    }
}
fn next_buttons(frame: u32) -> u16 {
    let config = RUNNER_CONFIG.get().expect("runner config initialized");
    config
        .input_masks
        .binary_search_by_key(&frame.saturating_add(1), |(frame, _)| *frame)
        .ok()
        .map(|index| config.input_masks[index].1)
        .unwrap_or(0)
}
unsafe fn emit_frame(state: &mut RunnerState, nes: *const nes_t, sram: *mut u8) {
    let config = RUNNER_CONFIG.get().expect("runner config initialized");
    state.frames = state.frames.wrapping_add(1);
    let current_frame = state.frames;
    let mut hash: uint64_t = 14695981039346656037;
    for pixel in &state.frame {
        let mut shift = 0;
        while shift < 32 {
            hash = (hash ^ ((*pixel >> shift) & 255) as uint64_t).wrapping_mul(1099511628211);
            shift += 8;
        }
    }
    let mut memory: uint64_t = 14695981039346656037;
    let mut i = 0usize;
    while i < 2048 {
        memory = (memory ^ (*nes).nes_cpu.cpu_ram[i] as uint64_t).wrapping_mul(1099511628211);
        i += 1;
    }
    if !sram.is_null() {
        let mut i = 0usize;
        while i < 8192 {
            memory = (memory ^ *sram.add(i) as uint64_t).wrapping_mul(1099511628211);
            i += 1;
        }
    }
    if config.raw_frames.contains(&current_frame) {
        if let Some(dir) = &config.raw_dir {
            let mut bytes = Vec::with_capacity(NES_DRAW_SIZE as usize * 4);
            for pixel in &state.frame {
                bytes.extend_from_slice(&pixel.to_le_bytes());
            }
            let path = dir.join(format!("frame-{}.argb", current_frame));
            if std::fs::write(path, bytes).is_err() {
                state.raw_write_failed = true;
            }
        }
    }
    printf(
        b"%u %04x %02x %02x %02x %02x %02x %u %016llx %016llx %016llx\0" as *const u8
            as *const ::core::ffi::c_char,
        current_frame,
        (*nes).nes_cpu.PC as ::core::ffi::c_int,
        (*nes).nes_cpu.A as ::core::ffi::c_int,
        (*nes).nes_cpu.X as ::core::ffi::c_int,
        (*nes).nes_cpu.Y as ::core::ffi::c_int,
        (*nes).nes_cpu.c2rust_unnamed.P as ::core::ffi::c_int,
        (*nes).nes_cpu.SP as ::core::ffi::c_int,
        (*nes).nes_cpu.cycles as ::core::ffi::c_int,
        memory as ::core::ffi::c_ulonglong,
        hash as ::core::ffi::c_ulonglong,
        state.pcm_hash as ::core::ffi::c_ulonglong,
    );
    if !sram.is_null() {
        printf(
            b" %02x%02x%02x%02x\0" as *const u8 as *const ::core::ffi::c_char,
            *sram.offset(0) as ::core::ffi::c_int,
            *sram.offset(1) as ::core::ffi::c_int,
            *sram.offset(2) as ::core::ffi::c_int,
            *sram.offset(3) as ::core::ffi::c_int,
        );
        if *sram.offset(1) as ::core::ffi::c_int == 0xde
            && *sram.offset(2) as ::core::ffi::c_int == 0xb0
            && *sram.offset(3) as ::core::ffi::c_int == 0x61
        {
            fprintf(
                stderr,
                b"status=%u \0" as *const u8 as *const ::core::ffi::c_char,
                *sram.offset(0) as ::core::ffi::c_int,
            );
            let mut i = 4usize;
            while i < 8192 && *sram.add(i) != 0 {
                fputc(*sram.add(i) as ::core::ffi::c_int, stderr);
                i += 1;
            }
            fputc('\n' as i32, stderr);
        }
    }
    putchar('\n' as i32);
}

fn json_numbers(values: &[u32]) -> String {
    values
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn report_stats(state: &RunnerState, core: &nes_t, rom_stats: Option<&RomPageStats>) {
    if RUNNER_CONFIG
        .get()
        .expect("runner config initialized")
        .stats
    {
        let timing = &core.timing;
        let rom_fields = rom_stats
            .map(|stats| format!(
                ",\"rom_page_size_bytes\":512,\"rom_page_reads_per_frame\":[{}],\"rom_unique_pages_per_frame\":[{}],\"rom_rolling_60_frame_unique_pages\":[{}]",
                json_numbers(&stats.frame_reads),
                json_numbers(&stats.frame_unique_pages),
                json_numbers(&stats.rolling_unique_pages),
            ))
            .unwrap_or_default();
        eprintln!("NES_STATS {{\"frames\":{},\"lines\":{},\"audio_samples\":{},\"region\":\"{}\",\"samples_per_frame\":{},\"cpu_clock\":{},\"line_clocks\":{},\"remainder_add\":{},\"remainder_mod\":{},\"vblank_lines\":{}{}}}",
            state.frames, state.lines, state.audio_samples,
            if timing.frame_rate == 50 { "pal" } else { "ntsc" }, timing.samples_per_frame,
            timing.cpu_clock, timing.line_clocks, timing.remainder_add, timing.remainder_mod, timing.vblank_lines,
            rom_fields);
    }
}

struct OwnedRunnerHost<'a> {
    rom: &'a [u8],
    ram: [u8; 8192],
    chr_ram: [u8; 8192],
    output: RunnerState,
    rom_stats: Option<RomPageStats>,
}

struct RomPageStats {
    seen_this_frame: Vec<bool>,
    current_pages: Vec<usize>,
    current_reads: u32,
    frame_reads: Vec<u32>,
    frame_unique_pages: Vec<u32>,
    rolling_unique_pages: Vec<u32>,
    window: std::collections::VecDeque<Vec<usize>>,
    page_window_counts: Vec<u8>,
    window_unique_pages: usize,
}
impl RomPageStats {
    const PAGE_SIZE: usize = 512;
    const WINDOW_FRAMES: usize = 60;

    fn new(rom_len: usize) -> Self {
        let page_count = rom_len.div_ceil(Self::PAGE_SIZE);
        Self {
            seen_this_frame: vec![false; page_count],
            current_pages: Vec::new(),
            current_reads: 0,
            frame_reads: Vec::new(),
            frame_unique_pages: Vec::new(),
            rolling_unique_pages: Vec::new(),
            window: std::collections::VecDeque::new(),
            page_window_counts: vec![0; page_count],
            window_unique_pages: 0,
        }
    }

    fn read(&mut self, offset: u32) {
        self.current_reads = self.current_reads.saturating_add(1);
        let page = offset as usize / Self::PAGE_SIZE;
        if !self.seen_this_frame[page] {
            self.seen_this_frame[page] = true;
            self.current_pages.push(page);
        }
    }

    fn finish_frame(&mut self) {
        self.frame_reads.push(self.current_reads);
        self.frame_unique_pages
            .push(self.current_pages.len() as u32);
        if self.window.len() == Self::WINDOW_FRAMES {
            for page in self.window.pop_front().unwrap() {
                let count = &mut self.page_window_counts[page];
                *count -= 1;
                if *count == 0 {
                    self.window_unique_pages -= 1;
                }
            }
        }
        for &page in &self.current_pages {
            let count = &mut self.page_window_counts[page];
            if *count == 0 {
                self.window_unique_pages += 1;
            }
            *count += 1;
            self.seen_this_frame[page] = false;
        }
        self.window
            .push_back(std::mem::take(&mut self.current_pages));
        self.rolling_unique_pages
            .push(self.window_unique_pages as u32);
        self.current_reads = 0;
    }

    fn reset(&mut self) {
        self.seen_this_frame.fill(false);
        self.current_pages.clear();
        self.current_reads = 0;
        self.frame_reads.clear();
        self.frame_unique_pages.clear();
        self.rolling_unique_pages.clear();
        self.window.clear();
        self.page_window_counts.fill(0);
        self.window_unique_pages = 0;
    }
}

impl supren_nes::Host for OwnedRunnerHost<'_> {
    fn rom_len(&self) -> u32 {
        self.rom.len() as u32
    }
    fn rom_read(&mut self, offset: u32) -> u8 {
        if let Some(stats) = &mut self.rom_stats {
            stats.read(offset);
        }
        self.rom[offset as usize]
    }
    fn prg_ram_len(&self) -> u32 {
        8192
    }
    fn prg_ram_read(&mut self, offset: u16) -> u8 {
        self.ram[offset as usize]
    }
    fn prg_ram_write(&mut self, offset: u16, value: u8) {
        self.ram[offset as usize] = value;
    }
    fn chr_ram_len(&self) -> u32 {
        8192
    }
    fn chr_ram_read(&mut self, offset: u32) -> u8 {
        self.chr_ram[offset as usize]
    }
    fn chr_ram_write(&mut self, offset: u32, value: u8) {
        self.chr_ram[offset as usize] = value;
    }
    fn draw_line(&mut self, y: u16, indices: &[u8; 256], mask: u8) {
        unsafe {
            runner_line(
                (&mut self.output as *mut RunnerState).cast(),
                y,
                indices,
                mask,
            );
        }
    }
    fn audio(&mut self, samples: &[u8]) {
        unsafe {
            runner_audio((&mut self.output as *mut RunnerState).cast(), samples);
        }
    }
}
fn run_owned(rom: &[u8]) -> Result<i32, supren_nes::InitError> {
    let host = OwnedRunnerHost {
        rom,
        ram: [0; 8192],
        chr_ram: [0; 8192],
        output: RunnerState::new(),
        rom_stats: RUNNER_CONFIG
            .get()
            .expect("runner config initialized")
            .stats
            .then(|| RomPageStats::new(rom.len())),
    };
    let mut slot = Box::<supren_nes::Nes<OwnedRunnerHost<'_>>>::new_uninit();
    let mut vm = unsafe { supren_nes::Nes::init_in_place(slot.as_mut_ptr(), host)? };
    let region = vm.cartridge().region;
    vm.as_mut().host_mut().output.region = region;
    if let Some(stats) = &mut vm.as_mut().host_mut().rom_stats {
        stats.reset();
    }
    let config = RUNNER_CONFIG.get().expect("runner config initialized");
    for _ in 0..config.limit.max(1) {
        vm.as_mut().run_frame();
        let (context, host) = vm.as_mut().context_and_host();
        if let Some(stats) = &mut host.rom_stats {
            stats.finish_frame();
        }
        unsafe {
            emit_frame(&mut host.output, context, host.ram.as_mut_ptr());
        }
        let frame = host.output.frames;
        if !config.input_masks.is_empty() {
            vm.as_mut().set_buttons(next_buttons(frame));
        }
    }
    report_stats(
        &vm.host().output,
        vm.context(),
        vm.host().rom_stats.as_ref(),
    );
    let failed = vm.host().output.raw_write_failed;
    unsafe {
        ::core::ptr::drop_in_place(slot.as_mut_ptr());
    }
    if failed {
        eprintln!("failed to write raw frame capture");
        Ok(2)
    } else {
        Ok(0)
    }
}

unsafe fn main_0(
    mut argc: ::core::ffi::c_int,
    mut argv: *mut *mut ::core::ffi::c_char,
) -> ::core::ffi::c_int {
    if argc == 2 as ::core::ffi::c_int
        && strcmp(
            *argv.offset(1 as ::core::ffi::c_int as isize),
            b"--sizes\0" as *const u8 as *const ::core::ffi::c_char,
        ) == 0 as ::core::ffi::c_int
    {
        printf(
            b"nes_t=%zu framebuffer=%zu\n\0" as *const u8 as *const ::core::ffi::c_char,
            ::core::mem::size_of::<nes_t>(),
            ::core::mem::size_of::<[uint32_t; 256]>(),
        );
        return 0 as ::core::ffi::c_int;
    }
    if argc != 3 as ::core::ffi::c_int {
        return 2 as ::core::ffi::c_int;
    }
    let mut file: *mut FILE = fopen(
        *argv.offset(1 as ::core::ffi::c_int as isize),
        b"rb\0" as *const u8 as *const ::core::ffi::c_char,
    ) as *mut FILE;
    if file.is_null() || fseek(file, 0 as ::core::ffi::c_long, SEEK_END) != 0 {
        return 2 as ::core::ffi::c_int;
    }
    let mut size: ::core::ffi::c_long = ftell(file);
    if size < 16 as ::core::ffi::c_long || fseek(file, 0 as ::core::ffi::c_long, SEEK_SET) != 0 {
        return 2 as ::core::ffi::c_int;
    }
    let mut rom: *mut uint8_t = malloc(size as size_t) as *mut uint8_t;
    if rom.is_null()
        || fread(
            rom as *mut ::core::ffi::c_void,
            1 as size_t,
            size as size_t,
            file,
        ) as size_t
            != size as size_t
    {
        return 2 as ::core::ffi::c_int;
    }
    fclose(file);
    let bytes = ::core::slice::from_raw_parts(rom, size as usize);
    let info = match supren_nes::cartridge::parse(bytes, bytes.len()) {
        Ok(info) => info,
        Err(error) => {
            eprintln!("invalid cartridge: {error:?}");
            free(rom.cast());
            return 2;
        }
    };
    if matches!(info.mapper, 0 | 1 | 2 | 3 | 4 | 7 | 9) {
        match run_owned(bytes) {
            Ok(status) => {
                free(rom.cast());
                return status;
            }
            Err(supren_nes::InitError::UnsupportedMapper(mapper))
                if !matches!(mapper, 0 | 1 | 2 | 3 | 4 | 7 | 9) => {}
            Err(error) => {
                eprintln!("cannot initialize cartridge: {error:?}");
                free(rom.cast());
                return 2;
            }
        }
    }
    let mut nes: *mut nes_t = nes_init();
    if nes.is_null() {
        free(rom as *mut ::core::ffi::c_void);
        return 2 as ::core::ffi::c_int;
    }
    if nes_load_rom(nes, rom) != NES_OK {
        nes_deinit(nes);
        free(rom as *mut ::core::ffi::c_void);
        return 2 as ::core::ffi::c_int;
    }
    runner_install_cpu_bus(nes);
    nes_run(nes);
    let raw_write_failed = !(*nes).output.data.is_null()
        && (*((*nes).output.data as *const RunnerState)).raw_write_failed;
    report_stats(&*((*nes).output.data as *const RunnerState), &*nes, None);
    runner_clear_cpu_bus_for_unload(nes);
    nes_unload_rom(nes);
    nes_deinit(nes);
    free(rom as *mut ::core::ffi::c_void);
    if raw_write_failed {
        eprintln!("failed to write raw frame capture");
        return 2 as ::core::ffi::c_int;
    }
    return 0 as ::core::ffi::c_int;
}
pub fn main() {
    let original_args: Vec<String> = ::std::env::args().collect();
    if matches!(
        original_args.get(1).map(String::as_str),
        Some("--bench" | "--export-bench")
    ) {
        if original_args.len() != 4 {
            eprintln!("usage: nes_reference --bench NAME FRAMES | --export-bench NAME OUTPUT.nes");
            ::std::process::exit(2);
        }
        let Some(case) = supren_nes::bench::BenchCase::parse(&original_args[2]) else {
            eprintln!("unknown bench case: {}", original_args[2]);
            ::std::process::exit(2);
        };
        if original_args[1] == "--export-bench" {
            let mut host = supren_nes::bench::BenchHost::new(case);
            let bytes: Vec<u8> = (0..supren_nes::Host::rom_len(&host))
                .map(|offset| supren_nes::Host::rom_read(&mut host, offset))
                .collect();
            if let Err(error) = std::fs::write(&original_args[3], bytes) {
                eprintln!("cannot export benchmark ROM: {error}");
                ::std::process::exit(2);
            }
            return;
        }
        let frames = match original_args[3].parse::<u32>() {
            Ok(frames) if frames > 0 => frames,
            _ => {
                eprintln!("bench frame count must be positive");
                ::std::process::exit(2);
            }
        };
        let mut slot = Box::<supren_nes::Nes<supren_nes::bench::BenchHost>>::new_uninit();
        let mut vm = match unsafe {
            supren_nes::Nes::init_in_place(
                slot.as_mut_ptr(),
                supren_nes::bench::BenchHost::new(case),
            )
        } {
            Ok(vm) => vm,
            Err(error) => {
                eprintln!("cannot initialize benchmark: {error:?}");
                ::std::process::exit(2);
            }
        };
        for _ in 0..frames {
            vm.as_mut().run_frame();
        }
        println!(
            "digest={:08x} state={:08x}",
            vm.host().digest(),
            supren_nes::bench::state_digest(vm.as_ref().get_ref())
        );
        unsafe { ::core::ptr::drop_in_place(slot.as_mut_ptr()) };
        return;
    }
    let mut args: Vec<String> = vec![original_args[0].clone()];
    let mut raw_dir = None;
    let mut raw_frames = Vec::new();
    let mut input_masks = Vec::new();
    let mut saw_raw = false;
    let mut saw_at = false;
    let mut saw_input = false;
    let mut stats = false;
    let mut i = 1;
    while i < original_args.len() {
        match original_args[i].as_str() {
            "--stats" => {
                if stats {
                    eprintln!("--stats may appear once");
                    ::std::process::exit(2);
                }
                stats = true;
            }
            "--raw" => {
                if saw_raw || original_args.get(i + 1).is_none() {
                    eprintln!("--raw requires one directory and may appear once");
                    ::std::process::exit(2);
                }
                saw_raw = true;
                i += 1;
                raw_dir = Some(std::path::PathBuf::from(&original_args[i]));
            }
            "--at" => {
                if saw_at || original_args.get(i + 1).is_none() {
                    eprintln!(
                        "--at requires comma-separated positive frame numbers and may appear once"
                    );
                    ::std::process::exit(2);
                }
                saw_at = true;
                i += 1;
                let parsed: Result<Vec<u32>, _> = original_args[i]
                    .split(',')
                    .map(|s| s.parse::<u32>().ok().filter(|frame| *frame > 0).ok_or(()))
                    .collect();
                match parsed {
                    Ok(capture_frames) if !capture_frames.is_empty() => raw_frames = capture_frames,
                    _ => {
                        eprintln!("invalid --at frame list");
                        ::std::process::exit(2);
                    }
                }
            }
            "--input" => {
                if saw_input || original_args.get(i + 1).is_none() {
                    eprintln!("--input requires one script path and may appear once");
                    ::std::process::exit(2);
                }
                saw_input = true;
                i += 1;
                let script = match std::fs::read_to_string(&original_args[i]) {
                    Ok(script) => script,
                    Err(error) => {
                        eprintln!("cannot read input script: {error}");
                        ::std::process::exit(2);
                    }
                };
                let mut previous_frame = None;
                for line in script.lines() {
                    let fields: Vec<&str> = line.split_whitespace().collect();
                    if fields.len() != 2 {
                        eprintln!("malformed input script line: {line}");
                        ::std::process::exit(2);
                    }
                    let frame = match fields[0].parse::<u32>() {
                        Ok(frame) => frame,
                        Err(_) => {
                            eprintln!("invalid frame in input script: {}", fields[0]);
                            ::std::process::exit(2);
                        }
                    };
                    let mask = match u16::from_str_radix(fields[1].trim_start_matches("0x"), 16) {
                        Ok(mask) => mask,
                        Err(_) => {
                            eprintln!("invalid mask in input script: {}", fields[1]);
                            ::std::process::exit(2);
                        }
                    };
                    if previous_frame
                        .map(|previous| frame <= previous)
                        .unwrap_or(false)
                    {
                        eprintln!("input script frames must be strictly increasing");
                        ::std::process::exit(2);
                    }
                    previous_frame = Some(frame);
                    input_masks.push((frame, mask));
                }
                if input_masks.is_empty() {
                    eprintln!("input script is empty");
                    ::std::process::exit(2);
                }
            }
            _ => args.push(original_args[i].clone()),
        }
        i += 1;
    }
    if saw_raw != saw_at {
        eprintln!("--raw and --at must be supplied together");
        ::std::process::exit(2);
    }
    let limit = args
        .get(2)
        .map(|arg| {
            let c_arg = ::std::ffi::CString::new(arg.as_bytes()).expect("argument has no NUL");
            unsafe { strtoul(c_arg.as_ptr(), ::core::ptr::null_mut(), 10) as u32 }
        })
        .unwrap_or(0);
    let _ = RUNNER_CONFIG.set(RunnerConfig {
        limit,
        stats,
        raw_dir,
        raw_frames,
        input_masks,
    });
    let mut args_strings: Vec<Vec<u8>> = args
        .into_iter()
        .map(|arg| {
            ::std::ffi::CString::new(arg)
                .expect("Failed to convert argument into CString.")
                .into_bytes_with_nul()
        })
        .collect();
    let mut args_ptrs: Vec<*mut ::core::ffi::c_char> = args_strings
        .iter_mut()
        .map(|arg| arg.as_mut_ptr() as *mut ::core::ffi::c_char)
        .chain(::core::iter::once(::core::ptr::null_mut()))
        .collect();
    unsafe {
        ::std::process::exit(main_0(
            (args_ptrs.len() - 1) as ::core::ffi::c_int,
            args_ptrs.as_mut_ptr() as *mut *mut ::core::ffi::c_char,
        ) as i32)
    }
}
