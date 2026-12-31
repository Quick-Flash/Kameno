// SPDX-License-Identifier: GPL-3.0-or-later

//! Emulator lifecycle, configuration, plugin bindings, disc EXE loader, and
//! host bridge (`psxcommon.c`, `plugins.c`, `frontend/plugin.c`, `misc.c`,
//! `glue.c`).

use core::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use core::ptr;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::bios::hle::{psxBiosCheckExe, psxBiosCnfLoaded};
use crate::cdrom::{
    CdrStat, cdra_close, cdra_getBuffer, cdra_getStatus, cdra_init, cdra_open, cdra_readTrack,
    cdra_shutdown, ps1_cdr_alloc, ps1_cdr_free,
};
use crate::counters::{frame_counter, hSyncCount};
use crate::database::apply_hacks_cdrom;
use crate::events::{SPUirq, SPUschedule, gpu_state_change};
#[cfg(target_os = "none")]
use crate::gpu::types::PlVoutAsync;
use crate::gpu::types::{
    RearmedCbs, RearmedCbsNeon, RearmedCbsPeops, RearmedCbsPeopsgl, RearmedCbsUnai,
};
use crate::gpu::{
    GPUdmaChain, GPUfreeze, GPUgetScreenInfo, GPUinit, GPUreadData, GPUreadDataMem, GPUreadStatus,
    GPUrearmedCallbacks, GPUshutdown, GPUvBlank, GPUwriteData, GPUwriteDataMem, GPUwriteStatus,
};
use crate::mem::{bios_ptr, psxMapHook, psxUnmapHook};
use crate::pad_sio::PadDataS;
use crate::r3000a::{psxCpu, psxInit, psxReset, psxShutdown};
use crate::regs::{PSXINT_MDECINDMA, PSXINT_MDECOUTDMA, psxRegs};
use crate::sio::{Mcd1Data, Mcd2Data};
use crate::spu::{
    SPUasync, SPUclose, SPUconfigure, SPUfreeze, SPUinit, SPUopen, SPUplayADPCMchannel,
    SPUplayCDDAchannel, SPUreadDMAMem, SPUreadRegister, SPUregisterCallback,
    SPUregisterScheduleCb, SPUsetCDvol, SPUshutdown, SPUwriteDMAMem, SPUwriteRegister, spu_config,
};

const CYCLE_MULT_DEFAULT: i32 = 200;
const CPU_DYNAREC: u8 = 0;
const CPU_INTERPRETER: u8 = 1;
const PSX_TYPE_NTSC: u8 = 0;
const PSX_TYPE_PAL: u8 = 1;
const PSX_REGION_US: u8 = 0;
const PSX_REGION_EU: u8 = 1;
const PSX_REGION_JP: u8 = 2;
const MCD_SIZE: u32 = 128 * 1024;
const PSE_PAD_TYPE_MOUSE: i32 = 1;
const PSE_PAD_TYPE_NEGCON: i32 = 2;
const PSE_PAD_TYPE_GUN: i32 = 3;
const PSE_PAD_TYPE_STANDARD: i32 = 4;
const PSE_PAD_TYPE_ANALOGJOY: i32 = 5;
const PSE_PAD_TYPE_GUNCON: i32 = 6;
const PSE_PAD_TYPE_ANALOGPAD: i32 = 7;

const R3000ACPU_NOTIFY_BEFORE_SAVE: i32 = 2;
const R3000ACPU_NOTIFY_AFTER_LOAD: i32 = 3;

const C_AUTO: c_int = 0;
const C_INGAME: c_int = 3;
const GPU_HACK_NEEDS_INTERLACE: u8 = 1 << 0;

unsafe extern "C" {
    fn ps1_host_mode(width: c_int, height: c_int);
    fn ps1_host_flip(
        vram: *const c_void,
        offset: c_int,
        rgb24: c_int,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
    );
    fn ps1_host_map(size: u32) -> *mut c_void;
    fn ps1_host_unmap(ptr: *mut c_void);
    #[cfg(target_os = "none")]
    fn kameno_flip(frame: *const crate::gpu::types::PlVoutFrame) -> c_int;
    #[cfg(target_os = "none")]
    fn rv32rec_gen_free();
}

#[derive(Default, Clone, Copy)]
#[repr(C)]
pub struct ConfigHacks {
    pub cdr_read_timing: u8,
    pub gpu_slow_list_walking: u8,
    pub gpu_centering: u8,
    pub dualshock_init_analog: u8,
    pub fractional_framerate: u8,
    pub f1: u8,
    pub alt_flip: u8,
    pub drc_no_thread: u8,
    pub needs_interlace: u8,
}

/// Global emulator configuration. The prefix through `PsxStdIn` matches the
/// `#[repr(C)]` `PcsxConfig` layout imported by `src/bios/hle.rs`.
#[allow(non_snake_case)]
#[repr(C)]
pub struct PcsxConfig {
    pub Gpu: [c_char; 256],
    pub Spu: [c_char; 256],
    pub Sio1: [c_char; 256],
    pub Mcd1: [c_char; 256],
    pub Mcd2: [c_char; 256],
    pub Bios: [[c_char; 64]; 3],
    pub BiosDir: [c_char; 256],
    pub PluginsDir: [c_char; 256],
    pub PatchesDir: [c_char; 256],
    pub Xa: u8,
    pub Mdec: u8,
    pub PsxAuto: u8,
    pub Cdda: u8,
    pub CHD_Precache: u8,
    pub HLE: u8,
    pub SlowBoot: u8,
    pub Debug: u8,
    pub PsxStdOut: u8,
    pub PsxStdIn: u8,
    // Extended fields accessed via `kameno_config_*` and `database.rs`.
    pub Cpu: u8,
    pub PsxType: u8,
    pub PsxRegion: u8,
    pub DisableStalls: u8,
    pub PreciseExceptions: u8,
    pub TurboCD: u8,
    pub icache_emulation: u8,
    pub GpuListWalking: i8,
    pub FractionalFramerate: i8,
    pub AlternativeFlip: i8,
    pub cycle_multiplier: i32,
    pub cycle_multiplier_override: i32,
    pub gpu_timing_override: i32,
    pub hacks: ConfigHacks,
}

impl PcsxConfig {
    const fn zeroed() -> Self {
        Self {
            Gpu: [0; 256],
            Spu: [0; 256],
            Sio1: [0; 256],
            Mcd1: [0; 256],
            Mcd2: [0; 256],
            Bios: [[0; 64]; 3],
            BiosDir: [0; 256],
            PluginsDir: [0; 256],
            PatchesDir: [0; 256],
            Xa: 0,
            Mdec: 0,
            PsxAuto: 0,
            Cdda: 0,
            CHD_Precache: 0,
            HLE: 0,
            SlowBoot: 0,
            Debug: 0,
            PsxStdOut: 0,
            PsxStdIn: 0,
            Cpu: 0,
            PsxType: 0,
            PsxRegion: 0,
            DisableStalls: 0,
            PreciseExceptions: 0,
            TurboCD: 0,
            icache_emulation: 0,
            GpuListWalking: 0,
            FractionalFramerate: 0,
            AlternativeFlip: 0,
            cycle_multiplier: 0,
            cycle_multiplier_override: 0,
            gpu_timing_override: 0,
            hacks: ConfigHacks {
                cdr_read_timing: 0,
                gpu_slow_list_walking: 0,
                gpu_centering: 0,
                dualshock_init_analog: 0,
                fractional_framerate: 0,
                f1: 0,
                alt_flip: 0,
                drc_no_thread: 0,
                needs_interlace: 0,
            },
        }
    }
}

#[cfg_attr(target_os = "none", unsafe(link_section = ".bss.psram"))]
#[unsafe(no_mangle)]
pub static mut Config: PcsxConfig = PcsxConfig::zeroed();

#[unsafe(no_mangle)]
pub static mut CdromId: [u8; 10] = [0; 10];
#[unsafe(no_mangle)]
pub static mut CdromLabel: [u8; 33] = [0; 33];

#[unsafe(no_mangle)]
pub static mut sbi_sectors: *const u8 = ptr::null();
#[unsafe(no_mangle)]
pub static sbi_len: c_int = 0;

#[cfg(target_os = "none")]
#[unsafe(no_mangle)]
pub static pcsxr_sthread_core_count: c_int = 2;
#[cfg(not(target_os = "none"))]
#[unsafe(no_mangle)]
pub static pcsxr_sthread_core_count: c_int = 1;

// Pad input state
static mut IN_TYPE: [c_int; 8] = [0; 8];
static mut IN_ANALOG_LEFT: [[c_int; 2]; 8] = [[0; 2]; 8];
static mut IN_ANALOG_RIGHT: [[c_int; 2]; 8] = [[0; 2]; 8];
static mut IN_MOUSE: [[c_int; 2]; 8] = [[0; 2]; 8];
static mut IN_KEYSTATE: [u16; 8] = [0; 8];
static mut MULTITAP1: c_int = 0;
static mut MULTITAP2: c_int = 0;

// Direct plugin function pointers (wired directly to Rust GPU/SPU modules)
#[unsafe(no_mangle)]
pub static mut GPU_init: Option<unsafe extern "C" fn() -> c_long> = Some(GPUinit);
#[unsafe(no_mangle)]
pub static mut GPU_shutdown: Option<unsafe extern "C" fn() -> c_long> = Some(GPUshutdown);
#[unsafe(no_mangle)]
pub static mut GPU_readStatus: Option<unsafe extern "C" fn() -> u32> = Some(GPUreadStatus);
#[unsafe(no_mangle)]
pub static mut GPU_readData: Option<unsafe extern "C" fn() -> u32> = Some(GPUreadData);
#[unsafe(no_mangle)]
pub static mut GPU_readDataMem: Option<unsafe extern "C" fn(*mut u32, c_int)> = Some(GPUreadDataMem);
#[unsafe(no_mangle)]
pub static mut GPU_writeStatus: Option<unsafe extern "C" fn(u32)> = Some(GPUwriteStatus);
#[unsafe(no_mangle)]
pub static mut GPU_writeData: Option<unsafe extern "C" fn(u32)> = Some(GPUwriteData);
#[unsafe(no_mangle)]
pub static mut GPU_writeDataMem: Option<unsafe extern "C" fn(*mut u32, c_int)> =
    Some(GPUwriteDataMem);
#[unsafe(no_mangle)]
pub static mut GPU_dmaChain: Option<
    unsafe extern "C" fn(*mut u32, u32, *mut u32, *mut i32) -> c_long,
> = Some(GPUdmaChain);
#[unsafe(no_mangle)]
pub static mut GPU_freeze: Option<
    unsafe extern "C" fn(u32, *mut crate::gpu::types::GpuFreeze, *mut *mut u16) -> c_long,
> = Some(GPUfreeze);
#[unsafe(no_mangle)]
pub static mut GPU_vBlank: Option<unsafe extern "C" fn(c_int, c_int)> = Some(GPUvBlank);
#[unsafe(no_mangle)]
pub static mut GPU_getScreenInfo: Option<unsafe extern "C" fn(*mut c_int, *mut c_int)> =
    Some(GPUgetScreenInfo);

#[unsafe(no_mangle)]
pub static mut SPU_init: Option<unsafe extern "C" fn() -> c_long> = Some(SPUinit);
#[unsafe(no_mangle)]
pub static mut SPU_shutdown: Option<unsafe extern "C" fn() -> c_long> = Some(SPUshutdown);
#[unsafe(no_mangle)]
pub static mut SPU_open: Option<unsafe extern "C" fn() -> c_long> = Some(SPUopen);
#[unsafe(no_mangle)]
pub static mut SPU_close: Option<unsafe extern "C" fn() -> c_long> = Some(SPUclose);
#[unsafe(no_mangle)]
pub static mut SPU_configure: Option<unsafe extern "C" fn()> = Some(SPUconfigure);
#[unsafe(no_mangle)]
pub static mut SPU_writeRegister: Option<unsafe extern "C" fn(c_ulong, u16, u32)> =
    Some(SPUwriteRegister);
#[unsafe(no_mangle)]
pub static mut SPU_readRegister: Option<unsafe extern "C" fn(c_ulong, u32) -> u16> =
    Some(SPUreadRegister);
#[unsafe(no_mangle)]
pub static mut SPU_writeDMAMem: Option<unsafe extern "C" fn(*mut u16, c_int, u32)> =
    Some(SPUwriteDMAMem);
#[unsafe(no_mangle)]
pub static mut SPU_readDMAMem: Option<unsafe extern "C" fn(*mut u16, c_int, u32)> =
    Some(SPUreadDMAMem);
#[unsafe(no_mangle)]
pub static mut SPU_playADPCMchannel: Option<
    unsafe extern "C" fn(*const crate::decode_xa::XaDecode, u32, c_int),
> = Some(SPUplayADPCMchannel);
#[unsafe(no_mangle)]
pub static mut SPU_freeze: Option<
    unsafe extern "C" fn(c_int, *mut c_void, *mut *mut u16, *mut c_void, u32) -> c_long,
> = Some(SPUfreeze);
#[unsafe(no_mangle)]
pub static mut SPU_registerCallback: Option<unsafe extern "C" fn(Option<unsafe extern "C" fn(c_int)>)> =
    Some(SPUregisterCallback);
#[unsafe(no_mangle)]
pub static mut SPU_registerScheduleCb: Option<
    unsafe extern "C" fn(Option<unsafe extern "C" fn(u32)>),
> = Some(SPUregisterScheduleCb);
#[unsafe(no_mangle)]
pub static mut SPU_async: Option<unsafe extern "C" fn(u32, u32)> = Some(SPUasync);
#[unsafe(no_mangle)]
pub static mut SPU_playCDDAchannel: Option<
    unsafe extern "C" fn(*const i16, c_int, u32, c_int) -> c_int,
> = Some(SPUplayCDDAchannel);
#[unsafe(no_mangle)]
pub static mut SPU_setCDvol: Option<unsafe extern "C" fn(u8, u8, u8, u8, u32)> = Some(SPUsetCDvol);

// SaveFuncs (no save states yet)
#[repr(C)]
pub struct PcsxSaveFuncs {
    pub open: Option<unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_void>,
    pub read: Option<unsafe extern "C" fn(*mut c_void, *mut c_void, u32) -> c_int>,
    pub write: Option<unsafe extern "C" fn(*mut c_void, *const c_void, u32) -> c_int>,
    pub seek: Option<unsafe extern "C" fn(*mut c_void, c_long, c_int) -> c_long>,
    pub close: Option<unsafe extern "C" fn(*mut c_void)>,
}

unsafe extern "C" fn save_open(_name: *const c_char, _mode: *const c_char) -> *mut c_void {
    ptr::null_mut()
}
unsafe extern "C" fn save_read(_f: *mut c_void, _buf: *mut c_void, _len: u32) -> c_int {
    0
}
unsafe extern "C" fn save_write(_f: *mut c_void, _buf: *const c_void, _len: u32) -> c_int {
    0
}
unsafe extern "C" fn save_seek(_f: *mut c_void, _offs: c_long, _whence: c_int) -> c_long {
    0
}
unsafe extern "C" fn save_close(_f: *mut c_void) {}

#[unsafe(no_mangle)]
pub static SaveFuncs: PcsxSaveFuncs = PcsxSaveFuncs {
    open: Some(save_open),
    read: Some(save_read),
    write: Some(save_write),
    seek: Some(save_seek),
    close: Some(save_close),
};

// Rearmed GPU callbacks
static MAP_FAILED: AtomicBool = AtomicBool::new(false);

unsafe extern "C" fn vout_open() -> c_int {
    0
}
unsafe extern "C" fn vout_close() {}
unsafe extern "C" fn vout_set_mode(w: c_int, h: c_int, _rw: c_int, _rh: c_int, _bpp: c_int) {
    unsafe { ps1_host_mode(w, h) };
}
unsafe extern "C" fn vout_flip(
    vram: *const c_void,
    offset: c_int,
    bgr24: c_int,
    x: c_int,
    y: c_int,
    w: c_int,
    h: c_int,
    _dims_changed: c_int,
) {
    unsafe { ps1_host_flip(vram, offset, bgr24, x, y, w, h) };
}
unsafe extern "C" fn cspace_blit(_dst: *mut c_void, _src: *const c_void, _bytes: c_int) {}
unsafe extern "C" fn gpu_map(size: c_uint) -> *mut c_void {
    let ptr = unsafe { ps1_host_map(size) };
    if ptr.is_null() {
        MAP_FAILED.store(true, Ordering::Relaxed);
    }
    ptr
}
unsafe extern "C" fn gpu_unmap(ptr: *mut c_void, _size: c_uint) {
    unsafe { ps1_host_unmap(ptr) };
}

#[cfg(target_os = "none")]
static QUEUED_FLIPS: PlVoutAsync = PlVoutAsync {
    flip: Some(kameno_flip),
    done: None,
    finish: None,
};

static mut PL_REARMED_CBS: RearmedCbs = RearmedCbs {
    pl_get_layer_pos: None,
    pl_vout_open: Some(vout_open),
    pl_vout_set_mode: Some(vout_set_mode),
    pl_vout_flip: Some(vout_flip),
    pl_vout_close: Some(vout_close),
    cspace_blit: Some(cspace_blit),
    mmap: Some(gpu_map),
    munmap: Some(gpu_unmap),
    pl_vout_set_raw_vram: None,
    pl_set_gpu_caps: None,
    gpu_state_change: Some(gpu_state_change),
    flips_per_sec: 0,
    cpu_usage: 0,
    vsps_cur: 0.0,
    screen_w: 0,
    screen_h: 0,
    gles_display: ptr::null_mut(),
    gles_surface: ptr::null_mut(),
    frameskip: 0,
    fskip_advice: 0,
    fskip_force: 0,
    fskip_dirty: 0,
    gpu_frame_count: ptr::null_mut(),
    gpu_hcnt: ptr::null_mut(),
    flip_cnt: 0,
    only_16bpp: 0,
    dithering: 0,
    scale_hires: 0,
    alt_flip: 0,
    gpu_caps: 0,
    gpu_hacks: 0,
    pad: [0; 2],
    thread_rendering: 0,
    gpu_neon: RearmedCbsNeon {
        allow_interlace: 0,
        enhancement_enable: 0,
        enhancement_no_main: 0,
        enhancement_tex_adj: 0,
    },
    gpu_peops: RearmedCbsPeops {
        dw_act_fixes: 0,
        f_frame_rate_hz: 0.0,
        dw_frame_rate_ticks: 0,
    },
    gpu_unai: RearmedCbsUnai {
        old_renderer: 0,
        ilace_force: 0,
        lighting: 0,
        fast_lighting: 0,
        blending: 0,
    },
    gpu_peopsgl: RearmedCbsPeopsgl {
        dw_act_fixes: 0,
        b_draw_dither: 0,
        i_filter_type: 0,
        i_frame_tex_type: 0,
        i_use_mask: 0,
        b_opaque_pass: 0,
        b_advanced_blend: 0,
        b_use_fast_mdec: 0,
        i_vram_size: 0,
        i_tex_garbage_collection: 0,
    },
    screen_centering_type: 0,
    screen_centering_type_default: 0,
    screen_centering_x: 0,
    screen_centering_y: 0,
    screen_centering_h_adj: 0,
    show_overscan: 0,
    pl_vout_async: ptr::null(),
    ilace_mode: 2, // GPU_ILACE_BOB
};

// Pad port readers
unsafe fn read_pad_port(pad: *mut PadDataS, is_multitap: *mut c_int, multitap: c_int) {
    let p = unsafe { &mut *pad };
    let idx = (p.request_pad_index as usize).min(7);
    let ty = unsafe { (*(&raw const IN_TYPE))[idx] };
    p.controller_type = ty as u8;
    p.button_status = !unsafe { (*(&raw const IN_KEYSTATE))[idx] };

    if matches!(
        ty,
        PSE_PAD_TYPE_ANALOGJOY
            | PSE_PAD_TYPE_ANALOGPAD
            | PSE_PAD_TYPE_NEGCON
            | PSE_PAD_TYPE_GUNCON
            | PSE_PAD_TYPE_GUN
    ) {
        let left = unsafe { (*(&raw const IN_ANALOG_LEFT))[idx] };
        let right = unsafe { (*(&raw const IN_ANALOG_RIGHT))[idx] };
        p.left_joy_x = left[0] as u8;
        p.left_joy_y = left[1] as u8;
        p.right_joy_x = right[0] as u8;
        p.right_joy_y = right[1] as u8;
        p.absolute_x = left[0];
        p.absolute_y = left[1];
    }

    if ty == PSE_PAD_TYPE_MOUSE {
        let mouse = unsafe { (*(&raw const IN_MOUSE))[idx] };
        p.move_x = mouse[0] as u8;
        p.move_y = mouse[1] as u8;
    }

    if !is_multitap.is_null() {
        unsafe { *is_multitap = multitap };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn PAD1_readPort(pad: *mut PadDataS, is_multitap: *mut c_int) {
    unsafe { read_pad_port(pad, is_multitap, *(&raw const MULTITAP1)) };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn PAD2_readPort(pad: *mut PadDataS, is_multitap: *mut c_int) {
    unsafe { read_pad_port(pad, is_multitap, *(&raw const MULTITAP2)) };
}

// Frontend / core lifecycle hooks
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pl_frame_limit() {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    regs.stop = regs.stop.wrapping_add(1);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pl_gun_byte2(_port: c_int, _byte: u8) {}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plat_trigger_vibrate(_pad: c_int, _low: c_int, _high: c_int) {}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn EmuUpdate() {
    unsafe { pl_frame_limit() };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn CheckPPFCache(_buf: *mut u8, _m: u8, _s: u8, _f: u8) {}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn GetIsoFile() -> *const c_char {
    c"disc".as_ptr()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn CDR__getStatus(stat: *mut CdrStat) -> c_int {
    let s = unsafe { &mut *stat };
    s.nodisk = 0;
    s.mode1 = 0;
    s.status = 0;
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn BiosBootBypass() -> c_int {
    let cpu = unsafe { &*psxCpu };
    if let Some(notify) = cpu.notify {
        unsafe { notify(R3000ACPU_NOTIFY_BEFORE_SAVE, ptr::null_mut()) };
    }
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    regs.pc = regs.gpr[31];
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn MiscShutdown() {}

// CRC-16 CCITT (used by CD-ROM subchannel Q verification)
const CRCTAB: [u16; 256] = [
    0x0000, 0x1021, 0x2042, 0x3063, 0x4084, 0x50A5, 0x60C6, 0x70E7, 0x8108, 0x9129, 0xA14A, 0xB16B,
    0xC18C, 0xD1AD, 0xE1CE, 0xF1EF, 0x1231, 0x0210, 0x3273, 0x2252, 0x52B5, 0x4294, 0x72F7, 0x62D6,
    0x9339, 0x8318, 0xB37B, 0xA35A, 0xD3BD, 0xC39C, 0xF3FF, 0xE3DE, 0x2462, 0x3443, 0x0420, 0x1401,
    0x64E6, 0x74C7, 0x44A4, 0x5485, 0xA56A, 0xB54B, 0x8528, 0x9509, 0xE5EE, 0xF5CF, 0xC5AC, 0xD58D,
    0x3653, 0x2672, 0x1611, 0x0630, 0x76D7, 0x66F6, 0x5695, 0x46B4, 0xB75B, 0xA77A, 0x9719, 0x8738,
    0xF7DF, 0xE7FE, 0xD79D, 0xC7BC, 0x48C4, 0x58E5, 0x6886, 0x78A7, 0x0840, 0x1861, 0x2802, 0x3823,
    0xC9CC, 0xD9ED, 0xE98E, 0xF9AF, 0x8948, 0x9969, 0xA90A, 0xB92B, 0x5AF5, 0x4AD4, 0x7AB7, 0x6A96,
    0x1A71, 0x0A50, 0x3A33, 0x2A12, 0xDBFD, 0xCBDC, 0xFBBF, 0xEB9E, 0x9B79, 0x8B58, 0xBB3B, 0xAB1A,
    0x6CA6, 0x7C87, 0x4CE4, 0x5CC5, 0x2C22, 0x3C03, 0x0C60, 0x1C41, 0xEDAE, 0xFD8F, 0xCDEC, 0xDDCD,
    0xAD2A, 0xBD0B, 0x8D68, 0x9D49, 0x7E97, 0x6EB6, 0x5ED5, 0x4EF4, 0x3E13, 0x2E32, 0x1E51, 0x0E70,
    0xFF9F, 0xEFBE, 0xDFDD, 0xCFFC, 0xBF1B, 0xAF3A, 0x9F59, 0x8F78, 0x9188, 0x81A9, 0xB1CA, 0xA1EB,
    0xD10C, 0xC12D, 0xF14E, 0xE16F, 0x1080, 0x00A1, 0x30C2, 0x20E3, 0x5004, 0x4025, 0x7046, 0x6067,
    0x83B9, 0x9398, 0xA3FB, 0xB3DA, 0xC33D, 0xD31C, 0xE37F, 0xF35E, 0x02B1, 0x1290, 0x22F3, 0x32D2,
    0x4235, 0x5214, 0x6277, 0x7256, 0xB5EA, 0xA5CB, 0x95A8, 0x8589, 0xF56E, 0xE54F, 0xD52C, 0xC50D,
    0x34E2, 0x24C3, 0x14A0, 0x0481, 0x7466, 0x6447, 0x5424, 0x4405, 0xA7DB, 0xB7FA, 0x8799, 0x97B8,
    0xE75F, 0xF77E, 0xC71D, 0xD73C, 0x26D3, 0x36F2, 0x0691, 0x16B0, 0x6657, 0x7676, 0x4615, 0x5634,
    0xD94C, 0xC96D, 0xF90E, 0xE92F, 0x99C8, 0x89E9, 0xB98A, 0xA9AB, 0x5844, 0x4865, 0x7806, 0x6827,
    0x18C0, 0x08E1, 0x3882, 0x28A3, 0xCB7D, 0xDB5C, 0xEB3F, 0xFB1E, 0x8BF9, 0x9BD8, 0xABBB, 0xBB9A,
    0x4A75, 0x5A54, 0x6A37, 0x7A16, 0x0AF1, 0x1AD0, 0x2AB3, 0x3A92, 0xFD2E, 0xED0F, 0xDD6C, 0xCD4D,
    0xBDAA, 0xAD8B, 0x9DE8, 0x8DC9, 0x7C26, 0x6C07, 0x5C64, 0x4C45, 0x3CA2, 0x2C83, 0x1CE0, 0x0CC1,
    0xEF1F, 0xFF3E, 0xCF5D, 0xDF7C, 0xAF9B, 0xBFBA, 0x8FD9, 0x9FF8, 0x6E17, 0x7E36, 0x4E55, 0x5E74,
    0x2E93, 0x3EB2, 0x0ED1, 0x1EF0,
];

#[unsafe(no_mangle)]
pub unsafe extern "C" fn calcCrc(d: *const u8, len: c_int) -> u16 {
    let mut crc = 0u16;
    for i in 0..(len.max(0) as usize) {
        let byte = unsafe { *d.add(i) };
        crc = CRCTAB[((crc >> 8) as u8 ^ byte) as usize] ^ (crc << 8);
    }
    !crc
}

// ISO-9660 disc & PS-X EXE loader (`misc.c`)
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExeHeader {
    pub id: [u8; 8],
    pub text: u32,
    pub data: u32,
    pub pc0: u32,
    pub gp0: u32,
    pub t_addr: u32,
    pub t_size: u32,
    pub d_addr: u32,
    pub d_size: u32,
    pub b_addr: u32,
    pub b_size: u32,
    pub s_addr: u32,
    pub s_size: u32,
    pub saved_sp: u32,
    pub saved_fp: u32,
    pub saved_gp: u32,
    pub saved_ra: u32,
    pub saved_s0: u32,
}

fn mmssdd(extent: &[u8], out: &mut [u8; 4]) {
    let block = u32::from_le_bytes([extent[0], extent[1], extent[2], extent[3]]).wrapping_add(150);
    let m = block / 4500;
    let rem = block - m * 4500;
    let s = rem / 75;
    let d = rem - s * 75;
    out[0] = m as u8;
    out[1] = s as u8;
    out[2] = d as u8;
}

fn inc_time(time: &mut [u8; 4]) {
    time[2] = time[2].wrapping_add(1);
    if time[2] == 75 {
        time[2] = 0;
        time[1] = time[1].wrapping_add(1);
        if time[1] == 60 {
            time[1] = 0;
            time[0] = time[0].wrapping_add(1);
        }
    }
}

unsafe fn read_track(time: &[u8; 4]) -> Option<*const u8> {
    if unsafe { cdra_readTrack(time.as_ptr()) } != 0 {
        return None;
    }
    let buf = unsafe { cdra_getBuffer() };
    if buf.is_null() {
        None
    } else {
        Some(buf.cast())
    }
}

unsafe fn read_dir(time: &mut [u8; 4], out: &mut [u8; 4096]) -> bool {
    let Some(b0) = (unsafe { read_track(time) }) else {
        return false;
    };
    unsafe { ptr::copy_nonoverlapping(b0.add(12), out.as_mut_ptr(), 2048) };
    inc_time(time);
    let Some(b1) = (unsafe { read_track(time) }) else {
        return false;
    };
    unsafe { ptr::copy_nonoverlapping(b1.add(12), out.as_mut_ptr().add(2048), 2048) };
    true
}

fn eq_ignore_ascii_case(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(&x, &y)| x.eq_ignore_ascii_case(&y))
}

unsafe fn get_cdrom_file(mdir: &[u8; 4096], time: &mut [u8; 4], mut filename: &[u8]) -> bool {
    if filename.is_empty() {
        return false;
    }
    let mut cur = *mdir;
    let mut i = 0usize;
    while i < 4096 {
        let len = cur[i] as usize;
        if len == 0 || i + 33 > 4096 {
            return false;
        }
        let flags = cur[i + 25];
        let name_len = cur[i + 32] as usize;
        if i + 33 + name_len > 4096 {
            return false;
        }
        let extent = [cur[i + 2], cur[i + 3], cur[i + 4], cur[i + 5]];
        let name = &cur[i + 33..i + 33 + name_len];
        let next_i = i + len;

        if (flags & 0x2) != 0 {
            if filename.len() > name_len
                && eq_ignore_ascii_case(name, &filename[..name_len])
                && filename[name_len] == b'\\'
            {
                filename = &filename[name_len + 1..];
                mmssdd(&extent, time);
                if !unsafe { read_dir(time, &mut cur) } {
                    return false;
                }
                i = 0;
                continue;
            }
        } else if name.len() >= filename.len()
            && eq_ignore_ascii_case(&name[..filename.len()], filename)
        {
            mmssdd(&extent, time);
            return true;
        }
        i = next_i;
    }
    false
}

fn parse_boot_exename(cnf: &[u8], out: &mut [u8; 256]) -> usize {
    // Look for "cdrom:" (case-insensitive) on a BOOT line or anywhere in SYSTEM.CNF.
    let lower_match = |slice: &[u8], pat: &[u8]| {
        slice.len() >= pat.len()
            && slice[..pat.len()]
                .iter()
                .zip(pat.iter())
                .all(|(&a, &b)| a.to_ascii_lowercase() == b)
    };
    let mut pos = 0usize;
    while pos + 6 <= cnf.len() {
        if lower_match(&cnf[pos..], b"cdrom:") {
            let mut p = pos + 6;
            while p < cnf.len() && (cnf[p] == b'\\' || cnf[p] == b'/') {
                p += 1;
            }
            let start = p;
            while p < cnf.len()
                && !matches!(cnf[p], 0 | b'\r' | b'\n' | b' ' | b'\t')
            {
                p += 1;
            }
            let n = (p - start).min(255);
            out[..n].copy_from_slice(&cnf[start..start + n]);
            out[n] = 0;
            return n;
        }
        pos += 1;
    }
    0
}

fn parse_cnf_hex(cnf: &[u8], key: &[u8], out: &mut u32) {
    let mut i = 0usize;
    while i + key.len() <= cnf.len() {
        if &cnf[i..i + key.len()] == key {
            let mut p = i + key.len();
            while p < cnf.len() && cnf[p] != b'=' && cnf[p] != b'\n' {
                p += 1;
            }
            if p < cnf.len() && cnf[p] == b'=' {
                p += 1;
                while p < cnf.len() && matches!(cnf[p], b' ' | b'\t') {
                    p += 1;
                }
                if p + 2 <= cnf.len() && cnf[p] == b'0' && (cnf[p + 1] == b'x' || cnf[p + 1] == b'X')
                {
                    p += 2;
                }
                let mut val = 0u32;
                let mut any = false;
                while p < cnf.len() {
                    let d = match cnf[p] {
                        b'0'..=b'9' => (cnf[p] - b'0') as u32,
                        b'a'..=b'f' => (cnf[p] - b'a' + 10) as u32,
                        b'A'..=b'F' => (cnf[p] - b'A' + 10) as u32,
                        _ => break,
                    };
                    val = val.wrapping_shl(4) | d;
                    any = true;
                    p += 1;
                }
                if any {
                    *out = val;
                }
                return;
            }
        }
        i += 1;
    }
}

unsafe fn set_boot_regs(pc: u32, gp: u32, sp: u32) {
    let cpu = unsafe { &*psxCpu };
    if let Some(notify) = cpu.notify {
        unsafe { notify(R3000ACPU_NOTIFY_BEFORE_SAVE, ptr::null_mut()) };
    }
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    regs.pc = pc;
    regs.gpr[28] = gp;
    regs.gpr[29] = if sp != 0 { sp } else { 0x801f_ff00 };
    regs.gpr[30] = regs.gpr[29];
    regs.gpr[8] = regs.gpr[29]; // t0
    regs.gpr[11] = pc; // t3
    if let Some(notify) = cpu.notify {
        unsafe { notify(R3000ACPU_NOTIFY_AFTER_LOAD, ptr::null_mut()) };
    }
}

fn itob(i: u8) -> u8 {
    ((i / 10) << 4) | (i % 10)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn LoadCdromMainExe(_exe_save_path: *const c_char) -> c_int {
    let cfg = unsafe { &*(&raw const Config) };
    let regs = unsafe { &*(&raw const psxRegs) };
    if cfg.HLE == 0 && (regs.pc != 0x8003_0000 || cfg.SlowBoot != 0) {
        return 0;
    }

    let mut time = [0u8, 2, 0x10, 0];
    let Some(buf) = (unsafe { read_track(&time) }) else {
        return -1;
    };
    let root_extent = unsafe { core::slice::from_raw_parts(buf.add(12 + 156 + 2), 4) };
    mmssdd(root_extent, &mut time);

    let mut mdir = [0u8; 4096];
    if !unsafe { read_dir(&mut time, &mut mdir) } {
        return -1;
    }

    let mut exename = [0u8; 256];
    let mut cnf_tcb = 4u32;
    let mut cnf_event = 16u32;
    let mut cnf_stack = 0u32;

    let exe_hdr_buf = if !unsafe { get_cdrom_file(&mdir, &mut time, b"SYSTEM.CNF;1") } {
        if !unsafe { get_cdrom_file(&mdir, &mut time, b"PSX.EXE;1") } {
            return -1;
        }
        exename[..9].copy_from_slice(b"PSX.EXE;1");
        let Some(b) = (unsafe { read_track(&time) }) else {
            return -1;
        };
        b
    } else {
        let Some(cnf_buf) = (unsafe { read_track(&time) }) else {
            return -1;
        };
        let cnf_slice = unsafe { core::slice::from_raw_parts(cnf_buf.add(12), 1011) };
        let n = parse_boot_exename(cnf_slice, &mut exename);
        if n == 0 || !unsafe { get_cdrom_file(&mdir, &mut time, &exename[..n]) } {
            return -1;
        }
        parse_cnf_hex(cnf_slice, b"TCB", &mut cnf_tcb);
        parse_cnf_hex(cnf_slice, b"EVENT", &mut cnf_event);
        parse_cnf_hex(cnf_slice, b"STACK", &mut cnf_stack);
        if cfg.HLE != 0 {
            unsafe { psxBiosCnfLoaded(cnf_tcb, cnf_event, cnf_stack) };
        }
        let Some(b) = (unsafe { read_track(&time) }) else {
            return -1;
        };
        b
    };

    let head = unsafe { ptr::read_unaligned(exe_hdr_buf.add(12).cast::<ExeHeader>()) };
    let pc0 = u32::from_le(head.pc0);
    let gp0 = u32::from_le(head.gp0);
    let s_addr = u32::from_le(head.s_addr);
    let t_addr_base = u32::from_le(head.t_addr);
    let t_size_total = u32::from_le(head.t_size);

    #[cfg(target_os = "none")]
    {
        let n = exename.iter().position(|&b| b == 0).unwrap_or(exename.len());
        if let Ok(name) = core::str::from_utf8(&exename[..n]) {
            log::info!("ps1: manual booting '{name}' pc={pc0:x}");
        }
    }

    let sp = if cnf_stack != 0 { cnf_stack } else { s_addr };
    unsafe { set_boot_regs(pc0, gp0, sp) };

    let mut t_addr = t_addr_base;
    let mut t_size = t_size_total;
    while (t_size & !2047) != 0 {
        let ptr = unsafe { bios_ptr(&*(&raw const psxRegs), t_addr) };
        inc_time(&mut time);
        let Some(b) = (unsafe { read_track(&time) }) else {
            return -1;
        };
        if let Some(dst) = ptr {
            unsafe { ptr::copy_nonoverlapping(b.add(12), dst, 2048) };
        }
        t_addr = t_addr.wrapping_add(2048);
        t_size = t_size.wrapping_sub(2048);
    }

    let cpu = unsafe { &*psxCpu };
    if let Some(clear) = cpu.clear {
        unsafe { clear(t_addr_base, t_size_total / 4) };
    }
    if cfg.HLE != 0 {
        unsafe { psxBiosCheckExe(t_addr_base, t_size_total, 0) };
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn LoadCdromFile(
    filename: *const c_char,
    full: c_int,
    head_out: *mut ExeHeader,
    time_bcd_out: *mut u8,
) -> c_int {
    if filename.is_null() {
        return -1;
    }
    let mut len = 0usize;
    while len < 255 && unsafe { *filename.add(len) } != 0 {
        len += 1;
    }
    let raw = unsafe { core::slice::from_raw_parts(filename.cast::<u8>(), len) };
    let mut p = match raw.iter().position(|&b| b == b':') {
        Some(idx) => &raw[idx + 1..],
        None => raw,
    };
    while let Some((&b'\\', rest)) = p.split_first() {
        p = rest;
    }

    let mut time = [0u8, 2, 0x10, 0];
    let Some(buf) = (unsafe { read_track(&time) }) else {
        return -1;
    };
    let root_extent = unsafe { core::slice::from_raw_parts(buf.add(12 + 156 + 2), 4) };
    mmssdd(root_extent, &mut time);

    let mut mdir = [0u8; 4096];
    if !unsafe { read_dir(&mut time, &mut mdir) } {
        return -1;
    }
    if !unsafe { get_cdrom_file(&mdir, &mut time, p) } {
        return -1;
    }
    let Some(hdr_buf) = (unsafe { read_track(&time) }) else {
        return -1;
    };
    inc_time(&mut time);

    let head = unsafe { ptr::read_unaligned(hdr_buf.add(12).cast::<ExeHeader>()) };
    if !head_out.is_null() {
        unsafe { ptr::write_unaligned(head_out, head) };
    }

    if full != 0 {
        let mut size = u32::from_le(head.t_size);
        let mut addr = u32::from_le(head.t_addr);
        let cpu = unsafe { &*psxCpu };
        if let Some(clear) = cpu.clear {
            unsafe { clear(addr, size / 4) };
        }
        while (size & !2047) != 0 {
            let Some(b) = (unsafe { read_track(&time) }) else {
                return -1;
            };
            inc_time(&mut time);
            if let Some(dst) = unsafe { bios_ptr(&*(&raw const psxRegs), addr) } {
                unsafe { ptr::copy_nonoverlapping(b.add(12), dst, 2048) };
            }
            size = size.wrapping_sub(2048);
            addr = addr.wrapping_add(2048);
        }
    }

    if !time_bcd_out.is_null() {
        unsafe {
            *time_bcd_out.add(0) = itob(time[0]);
            *time_bcd_out.add(1) = itob(time[1]);
            *time_bcd_out.add(2) = itob(time[2]);
        }
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn CheckCdrom() -> c_int {
    let cfg = unsafe { &mut *(&raw mut Config) };
    let label = unsafe { &mut *(&raw mut CdromLabel) };
    let id = unsafe { &mut *(&raw mut CdromId) };
    label.fill(0);
    id.fill(0);
    cfg.PsxRegion = PSX_REGION_US;

    let mut time = [0u8, 2, 4, 0];
    if cfg.HLE == 0 && cfg.SlowBoot != 0 {
        let mut stat = CdrStat {
            kind: 0,
            status: 0,
            nodisk: 0,
            mode1: 0,
        };
        unsafe { cdra_getStatus(&raw mut stat) };
        if (stat.status & 0x10) != 0 || stat.kind == 2 || unsafe { cdra_readTrack(time.as_ptr()) } != 0
        {
            return 0;
        }
    }

    let Some(lic_buf) = (unsafe { read_track(&time) }) else {
        return -1;
    };
    let lic_slice = unsafe { core::slice::from_raw_parts(lic_buf.add(12 + 60), 32) };
    let lic_strings: &[(u8, &[u8])] = &[
        (PSX_REGION_JP, b"Inc."),
        (PSX_REGION_US, b"Amer  ica"),
        (PSX_REGION_US, b"of America"),
        (PSX_REGION_EU, b"Euro pe"),
    ];
    let mut psxtype_from_lic: i32 = -1;
    for &(region, pat) in lic_strings {
        if lic_slice.starts_with(pat) {
            cfg.PsxRegion = region;
            psxtype_from_lic = if region == PSX_REGION_EU {
                i32::from(PSX_TYPE_PAL)
            } else {
                i32::from(PSX_TYPE_NTSC)
            };
            break;
        }
    }

    time = [0, 2, 0x10, 0];
    let Some(pvd_buf) = (unsafe { read_track(&time) }) else {
        return -1;
    };
    unsafe { ptr::copy_nonoverlapping(pvd_buf.add(52), label.as_mut_ptr(), 32) };

    let root_extent = unsafe { core::slice::from_raw_parts(pvd_buf.add(12 + 156 + 2), 4) };
    mmssdd(root_extent, &mut time);
    let mut mdir = [0u8; 4096];
    if !unsafe { read_dir(&mut time, &mut mdir) } {
        return -1;
    }

    let mut exename = [0u8; 256];
    let mut exename_len;
    if unsafe { get_cdrom_file(&mdir, &mut time, b"SYSTEM.CNF;1") } {
        let Some(cnf_buf) = (unsafe { read_track(&time) }) else {
            return -1;
        };
        let cnf_slice = unsafe { core::slice::from_raw_parts(cnf_buf.add(12), 1011) };
        exename_len = parse_boot_exename(cnf_slice, &mut exename);
        if exename_len == 0 || !unsafe { get_cdrom_file(&mdir, &mut time, &exename[..exename_len]) } {
            return -1;
        }
        if exename_len >= 4 && &exename[..4] == b"EXE\\" {
            exename.copy_within(4..exename_len, 0);
            exename_len -= 4;
            exename[exename_len] = 0;
        }
    } else if unsafe { get_cdrom_file(&mdir, &mut time, b"PSX.EXE;1") } {
        exename[..9].copy_from_slice(b"PSX.EXE;1");
        exename_len = 9;
        id[..9].copy_from_slice(b"SLUS99999");
    } else {
        return -1;
    }

    if id[0] == 0 {
        let mut c = 0usize;
        for &b in &exename[..exename_len] {
            if b == b';' || c >= 9 {
                break;
            }
            if b.is_ascii_alphanumeric() {
                id[c] = b;
                c += 1;
            }
        }
    }
    if id[0] == 0 {
        id[..9].copy_from_slice(b"SLUS99999");
    }

    if cfg.PsxAuto != 0 {
        if psxtype_from_lic >= 0 {
            cfg.PsxType = psxtype_from_lic as u8;
        } else if ((id[0] == b's' || id[0] == b'S') && (id[2] == b'e' || id[2] == b'E'))
            || &id[..8] == b"DTLS3035"
            || &id[..9] == b"PBPX95001"
            || &id[..9] == b"PBPX95007"
            || &id[..9] == b"PBPX95008"
        {
            cfg.PsxType = PSX_TYPE_PAL;
        } else {
            cfg.PsxType = PSX_TYPE_NTSC;
        }
    }

    if label[0] == b' ' {
        label[..9].copy_from_slice(&id[..9]);
    }

    #[cfg(target_os = "none")]
    {
        fn trim_str(s: &[u8]) -> &str {
            let n = s.iter().position(|&b| b == 0).unwrap_or(s.len());
            core::str::from_utf8(&s[..n]).unwrap_or("").trim_end()
        }
        log::info!("ps1: CD-ROM Label: {}", trim_str(label));
        log::info!("ps1: CD-ROM ID: {}", trim_str(id));
        log::info!("ps1: CD-ROM EXE Name: {}", trim_str(&exename[..exename_len]));
    }

    apply_hacks_cdrom();
    0
}

// Memory mapping hooks for `psxMemInit`
unsafe extern "C" fn ps1_map_hook(
    _addr: c_ulong,
    size: usize,
    _tag: c_int,
    can_retry: *mut c_int,
) -> *mut c_void {
    if !can_retry.is_null() {
        unsafe { *can_retry = 0 };
    }
    let ptr = unsafe { ps1_host_map(size as u32) };
    if ptr.is_null() {
        !0usize as *mut c_void
    } else {
        ptr
    }
}

unsafe extern "C" fn ps1_unmap_hook(ptr: *mut c_void, _size: usize, _tag: c_int) {
    unsafe { ps1_host_unmap(ptr) };
}

fn copy_cstr(dst: &mut [c_char], src: &[u8]) {
    let n = src.len().min(dst.len().saturating_sub(1));
    for i in 0..n {
        dst[i] = src[i] as c_char;
    }
    if !dst.is_empty() {
        dst[n] = 0;
    }
}

// Top-level lifecycle called by `src/lib.rs`
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps1_start() -> c_int {
    unsafe {
        psxMapHook = ps1_map_hook;
        psxUnmapHook = ps1_unmap_hook;
    }
    MAP_FAILED.store(false, Ordering::Relaxed);

    let cfg = unsafe { &mut *(&raw mut Config) };
    *cfg = PcsxConfig::zeroed();
    copy_cstr(&mut cfg.Gpu, b"builtin_gpu");
    copy_cstr(&mut cfg.Spu, b"builtin_spu");
    copy_cstr(&mut cfg.PluginsDir, b".");
    copy_cstr(&mut cfg.Bios[0], b"HLE");
    copy_cstr(&mut cfg.Mcd1, b"none");
    copy_cstr(&mut cfg.Mcd2, b"none");
    cfg.PsxAuto = 1;
    cfg.HLE = 1;
    cfg.DisableStalls = if cfg!(target_os = "none") { 1 } else { 0 };
    cfg.cycle_multiplier = CYCLE_MULT_DEFAULT;
    cfg.GpuListWalking = -1;
    cfg.FractionalFramerate = -1;
    cfg.AlternativeFlip = -1;
    cfg.Cpu = if cfg!(target_os = "none") {
        CPU_DYNAREC
    } else {
        CPU_INTERPRETER
    };

    let cbs = unsafe { &mut *(&raw mut PL_REARMED_CBS) };
    cbs.gpu_hcnt = &raw mut hSyncCount;
    cbs.gpu_frame_count = &raw mut frame_counter;
    cbs.gpu_unai.lighting = 1;
    cbs.gpu_unai.blending = 1;
    cbs.dithering = if cfg!(target_os = "none") { 0 } else { 1 };
    cbs.ilace_mode = 2; // GPU_ILACE_BOB
    #[cfg(target_os = "none")]
    {
        cbs.pl_vout_async = &raw const QUEUED_FLIPS;
        cbs.thread_rendering = 1;
        // Auto frameskip: skip drawing a frame (at most one in a row) when the
        // GPU worker on core 1 is behind, so core 0 logic and audio stay at 60 Hz.
        cbs.frameskip = -1;
    }

    unsafe {
        spu_config.i_use_reverb = 0;
        spu_config.i_use_interpolation = 0;
        spu_config.i_volume = 768;
        spu_config.i_use_thread = 0;
    }

    unsafe {
        (*(&raw mut IN_TYPE))[0] = PSE_PAD_TYPE_STANDARD;
        (*(&raw mut IN_TYPE))[1] = PSE_PAD_TYPE_STANDARD;
    }

    let mcd1 = unsafe { ps1_host_map(MCD_SIZE) }.cast::<u8>();
    let mcd2 = unsafe { ps1_host_map(MCD_SIZE) }.cast::<u8>();
    unsafe {
        Mcd1Data = mcd1;
        Mcd2Data = mcd2;
    }
    if mcd1.is_null() || mcd2.is_null() || unsafe { ps1_cdr_alloc() } < 0 {
        return 1;
    }
    if unsafe { psxInit() } == -1 {
        return 1;
    }
    if unsafe { cdra_init() } < 0 || unsafe { GPUinit() } < 0 || unsafe { SPUinit() } < 0 {
        return 2;
    }
    if unsafe { cdra_open() } < 0 {
        return 3;
    }
    if unsafe { SPUopen() } < 0 {
        return 4;
    }
    unsafe {
        SPUregisterCallback(Some(SPUirq));
        SPUregisterScheduleCb(Some(SPUschedule));
    }
    if unsafe { CheckCdrom() } == -1 {
        return 5;
    }

    cbs.screen_centering_type_default = if cfg.hacks.gpu_centering != 0 {
        C_INGAME
    } else {
        C_AUTO
    };
    cbs.alt_flip = u8::from(
        cfg.AlternativeFlip > 0 || (cfg.AlternativeFlip < 0 && cfg.hacks.alt_flip != 0),
    );
    cbs.gpu_hacks = if cfg.hacks.needs_interlace != 0 {
        GPU_HACK_NEEDS_INTERLACE
    } else {
        0
    };
    unsafe { GPUrearmedCallbacks(cbs) };
    if MAP_FAILED.load(Ordering::Relaxed) {
        return 7;
    }

    unsafe { psxReset() };
    if unsafe { LoadCdromMainExe(ptr::null()) } != 0 {
        return 6;
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps1_memory_card() -> *mut u8 {
    unsafe { Mcd1Data }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps1_stop() {
    unsafe {
        SPUclose();
        cdra_close();
        cdra_shutdown();
        GPUshutdown();
        SPUshutdown();
        psxShutdown();
        ps1_host_unmap(Mcd1Data.cast());
        ps1_host_unmap(Mcd2Data.cast());
        Mcd1Data = ptr::null_mut();
        Mcd2Data = ptr::null_mut();
        ps1_cdr_free();
        #[cfg(target_os = "none")]
        rv32rec_gen_free();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps1_sticks(sticks: *const u8) {
    let in_type = unsafe { &mut *(&raw mut IN_TYPE) };
    if sticks.is_null() {
        in_type[0] = PSE_PAD_TYPE_STANDARD;
        return;
    }
    in_type[0] = PSE_PAD_TYPE_ANALOGPAD;
    unsafe {
        (*(&raw mut IN_ANALOG_LEFT))[0] = [c_int::from(*sticks.add(0)), c_int::from(*sticks.add(1))];
        (*(&raw mut IN_ANALOG_RIGHT))[0] =
            [c_int::from(*sticks.add(2)), c_int::from(*sticks.add(3))];
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps1_run_frame(pad: u32) {
    unsafe { (*(&raw mut IN_KEYSTATE))[0] = pad as u16 };
    #[cfg(target_os = "none")]
    {
        unsafe extern "C" {
            fn gpu_async_backlog() -> c_int;
        }
        unsafe { (*(&raw mut PL_REARMED_CBS)).fskip_advice = gpu_async_backlog() };
    }
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    regs.stop = 0;
    let cpu = unsafe { &*psxCpu };
    if let Some(exec) = cpu.execute {
        unsafe { exec(regs) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps1_pc() -> u32 {
    unsafe { (*(&raw const psxRegs)).pc }
}

// Config & runtime shims formerly in `glue.c`
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_psx_ram() -> *mut u8 {
    unsafe { (*(&raw const psxRegs)).ptrs.psx_m }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_dma_ram(addr: u32, words_max: *mut u32) -> *mut c_void {
    let regs = unsafe { &*(&raw const psxRegs) };
    let (ptr, max) = regs.get_dma_ram(addr);
    if !words_max.is_null() {
        unsafe { *words_max = max };
    }
    ptr.cast()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_mdec_dma_clear(channel: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let off = if channel == 0 { 0x1088 } else { 0x1098 };
    unsafe { *regs.hw_u32_mut(off) &= !0x0100_0000 };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_mdec_dma_done(channel: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let (off, n) = if channel == 0 { (0x1088, 0) } else { (0x1098, 1) };
    if (unsafe { regs.hw_u32(off) } & 0x0100_0000) != 0 {
        unsafe {
            *regs.hw_u32_mut(off) &= !0x0100_0000;
            regs.dma_interrupt(n);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_mdec_schedule(out_dma: u32, cycles: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let event = if out_dma != 0 {
        PSXINT_MDECOUTDMA
    } else {
        PSXINT_MDECINDMA
    };
    regs.set_event(event, cycles);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_mdec_stall(cycles: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    regs.gte_busy_refresh(cycles);
    regs.cycle = regs.cycle.wrapping_add(cycles);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_mdec_bw() -> c_int {
    c_int::from(unsafe { (*(&raw const Config)).Mdec })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_gzfreeze(
    f: *mut c_void,
    mode: c_int,
    ptr: *mut c_void,
    size: u32,
) {
    if mode == 1 {
        if let Some(write) = SaveFuncs.write {
            unsafe { write(f, ptr, size) };
        }
    } else if mode == 0
        && let Some(read) = SaveFuncs.read
    {
        unsafe { read(f, ptr, size) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_gte_check_stall(op_cycles: u32) {
    let regs = unsafe { &mut *(&raw mut psxRegs) };
    let left = regs.gte_busy_cycle.wrapping_sub(regs.cycle);
    if left <= 44 {
        regs.cycle = regs.gte_busy_cycle;
    }
    regs.gte_busy_cycle = regs.cycle.wrapping_add(op_cycles);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_cpu_clear(addr: u32, size: u32) {
    let cpu = unsafe { psxCpu };
    if !cpu.is_null()
        && let Some(clear) = unsafe { (*cpu).clear }
    {
        unsafe { clear(addr, size) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_cpu_notify(note: c_int) {
    let cpu = unsafe { psxCpu };
    if !cpu.is_null()
        && let Some(notify) = unsafe { (*cpu).notify }
    {
        unsafe { notify(note, ptr::null_mut()) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_load_bios(psx_r: *mut u8) {
    let cfg = unsafe { &mut *(&raw mut Config) };
    cfg.HLE = 1;
    if !psx_r.is_null() {
        unsafe { psx_r.write_bytes(0, 0x80000) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_gpu_list_walking() -> c_int {
    let cfg = unsafe { &*(&raw const Config) };
    if cfg.GpuListWalking < 0 {
        c_int::from(cfg.hacks.gpu_slow_list_walking)
    } else {
        c_int::from(cfg.GpuListWalking)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_gpu_timing_override() -> c_int {
    unsafe { (*(&raw const Config)).gpu_timing_override }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_psx_type() -> c_int {
    c_int::from(unsafe { (*(&raw const Config)).PsxType })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_fractional_framerate() -> c_int {
    let cfg = unsafe { &*(&raw const Config) };
    if cfg.FractionalFramerate >= 0 {
        c_int::from(cfg.FractionalFramerate)
    } else {
        c_int::from(cfg.hacks.fractional_framerate)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_config_hle() -> c_int {
    c_int::from(unsafe { (*(&raw const Config)).HLE })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_config_cpu() -> c_int {
    c_int::from(unsafe { (*(&raw const Config)).Cpu })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_set_config_cpu(cpu: c_int) {
    unsafe { (*(&raw mut Config)).Cpu = cpu as u8 };
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_config_slow_boot() -> c_int {
    c_int::from(unsafe { (*(&raw const Config)).SlowBoot })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_config_precise_exceptions() -> c_int {
    c_int::from(unsafe { (*(&raw const Config)).PreciseExceptions })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_config_disable_stalls() -> c_int {
    c_int::from(unsafe { (*(&raw const Config)).DisableStalls })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_config_turbo_cd() -> c_int {
    c_int::from(unsafe { (*(&raw const Config)).TurboCD })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_config_cdda() -> c_int {
    c_int::from(unsafe { (*(&raw const Config)).Cdda })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_config_xa() -> c_int {
    c_int::from(unsafe { (*(&raw const Config)).Xa })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_config_cdr_read_timing() -> c_int {
    c_int::from(unsafe { (*(&raw const Config)).hacks.cdr_read_timing })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_config_icache_emulation() -> c_int {
    c_int::from(unsafe { (*(&raw const Config)).icache_emulation })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_config_cycle_multiplier() -> c_int {
    let cfg = unsafe { &*(&raw const Config) };
    if cfg.cycle_multiplier_override != 0 && cfg.cycle_multiplier == CYCLE_MULT_DEFAULT {
        cfg.cycle_multiplier_override
    } else {
        cfg.cycle_multiplier
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kameno_dualshock_init_analog() -> c_int {
    c_int::from(unsafe { (*(&raw const Config)).hacks.dualshock_init_analog })
}

// Keep `PsxRegisters` referenced cleanly for tests if needed.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc16_ccitt_matches_expected() {
        let data = b"123456789";
        let crc = unsafe { calcCrc(data.as_ptr(), data.len() as c_int) };
        assert_eq!(crc, !0x31c3u16);
    }

    #[test]
    fn system_cnf_parsing_extracts_boot_and_hex_fields() {
        let cnf = b"BOOT = cdrom:\\TEKKEN3\\SLUS_004.02;1\r\nTCB = 4\r\nEVENT = 10\r\nSTACK = 801fff00\r\n";
        let mut name = [0u8; 256];
        let n = parse_boot_exename(cnf, &mut name);
        assert_eq!(&name[..n], b"TEKKEN3\\SLUS_004.02;1");
        let mut tcb = 0;
        let mut ev = 0;
        let mut stack = 0;
        parse_cnf_hex(cnf, b"TCB", &mut tcb);
        parse_cnf_hex(cnf, b"EVENT", &mut ev);
        parse_cnf_hex(cnf, b"STACK", &mut stack);
        assert_eq!(tcb, 0x4);
        assert_eq!(ev, 0x10);
        assert_eq!(stack, 0x801f_ff00);
    }
}
