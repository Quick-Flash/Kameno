// SPDX-License-Identifier: GPL-3.0-or-later

//! PlayStation controller protocol (Digital, DualShock, Analog Joystick,
//! Mouse, neGcon, GunCon, Multitap) (`pad.c`).
//!
//! Replaces `core/libpcsxcore/pad.c` with matching C ABI symbols.

use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::ptr;

use crate::counters::frame_counter;

const REPLUG_FRAMES: u32 = 32;

const PSE_PAD_TYPE_MOUSE: u8 = 1;
const PSE_PAD_TYPE_NEGCON: u8 = 2;
const PSE_PAD_TYPE_GUN: u8 = 3;
const PSE_PAD_TYPE_STANDARD: u8 = 4;
const PSE_PAD_TYPE_ANALOGJOY: u8 = 5;
const PSE_PAD_TYPE_GUNCON: u8 = 6;
const PSE_PAD_TYPE_ANALOGPAD: u8 = 7;

const CMD_READ_DATA_AND_VIBRATE: u8 = 0x42;
const CMD_CONFIG_MODE: u8 = 0x43;
const CMD_SET_MODE_AND_LOCK: u8 = 0x44;
const CMD_QUERY_MODEL_AND_MODE: u8 = 0x45;
const CMD_QUERY_ACT: u8 = 0x46;
const CMD_QUERY_COMB: u8 = 0x47;
const CMD_QUERY_MODE: u8 = 0x4c;
const CMD_VIBRATION_TOGGLE: u8 = 0x4d;

const RESP45: [u8; 8] = [0xf3, 0x5a, 0x01, 0x02, 0x00, 0x02, 0x01, 0x00];
const RESP46_00: [u8; 8] = [0xf3, 0x5a, 0x00, 0x00, 0x01, 0x02, 0x00, 0x0a];
const RESP46_01: [u8; 8] = [0xf3, 0x5a, 0x00, 0x00, 0x01, 0x01, 0x01, 0x14];
const RESP47: [u8; 8] = [0xf3, 0x5a, 0x00, 0x00, 0x02, 0x00, 0x01, 0x00];
const RESP4C_00: [u8; 8] = [0xf3, 0x5a, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00];
const RESP4C_01: [u8; 8] = [0xf3, 0x5a, 0x00, 0x00, 0x00, 0x07, 0x00, 0x00];
const RESP4X: [u8; 8] = [0xf3, 0x5a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DualShockState {
    pub config_mode: u8,
    pub pad_mode: u8,
    pub cmd4d_config: [u8; 6],
    pub last_use_frame: u32,
    pub unused: u32,
    pub config_mode_used: u8,
    pub auto_analog_tried: u8,
    pub user_toggled: u8,
    pub padding: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PadDataS {
    pub controller_type: u8,
    pub padding: u8,
    pub save_size: u16,
    pub port_multitap: i32,
    pub request_pad_index: i32,
    pub button_status: u16,
    pub right_joy_x: u8,
    pub right_joy_y: u8,
    pub left_joy_x: u8,
    pub left_joy_y: u8,
    pub move_x: u8,
    pub move_y: u8,
    pub absolute_x: i32,
    pub absolute_y: i32,
    pub vib: [u8; 2],
    pub vib_f: [u8; 2],
    pub ds: DualShockState,
    pub multitap_long_mode_enabled: u8,
    pub resp_size: u8,
    pub tx_data: [u8; 8],
    pub tx_data1: u8,
    pub reserved1: [u8; 25],
    pub rx_data: [u8; 8],
    pub rx_data_old: [u8; 8],
    pub resp_size_old: u8,
    pub reserved2: [u8; 5],
}

impl PadDataS {
    const fn zero() -> Self {
        Self {
            controller_type: 0,
            padding: 0,
            save_size: 0,
            port_multitap: 0,
            request_pad_index: 0,
            button_status: 0,
            right_joy_x: 0,
            right_joy_y: 0,
            left_joy_x: 0,
            left_joy_y: 0,
            move_x: 0,
            move_y: 0,
            absolute_x: 0,
            absolute_y: 0,
            vib: [0; 2],
            vib_f: [0; 2],
            ds: DualShockState {
                config_mode: 0,
                pad_mode: 0,
                cmd4d_config: [0; 6],
                last_use_frame: 0,
                unused: 0,
                config_mode_used: 0,
                auto_analog_tried: 0,
                user_toggled: 0,
                padding: 0,
            },
            multitap_long_mode_enabled: 0,
            resp_size: 0,
            tx_data: [0; 8],
            tx_data1: 0,
            reserved1: [0; 25],
            rx_data: [0; 8],
            rx_data_old: [0; 8],
            resp_size_old: 0,
            reserved2: [0; 5],
        }
    }
}

struct PadState {
    pads: [PadDataS; 8],
    req_pos: i32,
    replug_frame: u32,
}

impl PadState {
    const fn new() -> Self {
        Self {
            pads: [PadDataS::zero(); 8],
            req_pos: 0,
            replug_frame: 0,
        }
    }
}

struct SyncPad(UnsafeCell<PadState>);
// SAFETY: Pad state is only accessed on the PS1 core thread.
unsafe impl Sync for SyncPad {}

static STATE: SyncPad = SyncPad(UnsafeCell::new(PadState::new()));

unsafe extern "C" {
    fn PAD1_readPort(pad: *mut PadDataS, is_multitap: *mut i32);
    fn PAD2_readPort(pad: *mut PadDataS, is_multitap: *mut i32);
    static GPU_getScreenInfo: Option<unsafe extern "C" fn(*mut i32, *mut i32)>;

    fn plat_trigger_vibrate(pad: i32, low: i32, high: i32);
    fn pl_gun_byte2(port: i32, byte: u8);
    fn kameno_psx_type() -> i32;
    fn kameno_dualshock_init_analog() -> i32;
    fn kameno_gzfreeze(f: *mut c_void, mode: i32, ptr: *mut c_void, size: u32);
}

fn init_buf_for_request(pad: &mut PadDataS, value: u8) {
    if pad.ds.config_mode != 0 {
        pad.rx_data[0] = 0xf3;
        pad.rx_data[1] = 0x5a;
        pad.resp_size = 8;
    } else if value != 0x42 && value != 0x43 {
        pad.resp_size = 1;
        return;
    }

    let fcnt = unsafe { frame_counter };
    if fcnt.wrapping_sub(pad.ds.last_use_frame) > 120
        && pad.ds.config_mode_used != 0
        && unsafe { kameno_dualshock_init_analog() == 0 }
    {
        pad.ds.pad_mode = 0;
        pad.ds.auto_analog_tried = 0;
    } else if pad.ds.pad_mode == 0
        && value == CMD_READ_DATA_AND_VIBRATE
        && pad.ds.config_mode_used != 0
        && pad.ds.config_mode == 0
        && pad.ds.user_toggled == 0
    {
        if pad.ds.auto_analog_tried == 16 {
            pad.ds.pad_mode = 1;
            pad.ds.auto_analog_tried = 255;
        } else if pad.ds.auto_analog_tried < 16 {
            pad.ds.auto_analog_tried += 1;
        }
    }
    pad.ds.last_use_frame = fcnt;

    match value {
        CMD_SET_MODE_AND_LOCK => {}
        CMD_QUERY_MODEL_AND_MODE => {
            pad.rx_data = RESP45;
            pad.rx_data[4] = pad.ds.pad_mode;
        }
        CMD_QUERY_ACT => pad.rx_data = RESP46_00,
        CMD_QUERY_COMB => pad.rx_data = RESP47,
        CMD_QUERY_MODE => pad.rx_data = RESP4C_00,
        CMD_VIBRATION_TOGGLE => pad.rx_data[2..8].copy_from_slice(&pad.ds.cmd4d_config),
        0x40 | 0x41 | 0x49 | 0x4a | 0x4b | 0x4e | 0x4f => pad.rx_data = RESP4X,
        _ => {}
    }
}

fn req_index2_treatment(pad: &mut PadDataS, value: u8) {
    match pad.tx_data[0] {
        CMD_CONFIG_MODE => {
            if value == 0 {
                pad.ds.config_mode = 0;
            } else if value == 1 {
                pad.ds.config_mode = 1;
                pad.ds.config_mode_used = 1;
            }
        }
        CMD_SET_MODE_AND_LOCK => {
            if (value & !1) == 0 {
                pad.ds.pad_mode = value;
            }
        }
        CMD_QUERY_ACT if value == 1 => pad.rx_data = RESP46_01,
        CMD_QUERY_MODE if value == 1 => pad.rx_data = RESP4C_01,
        _ => {}
    }
}

fn ds_update_vibrate(pad: &mut PadDataS, pad_index: usize) {
    if pad.ds.config_mode_used != 0 {
        pad.vib[0] = u8::from(pad.vib[0] == 1);
    } else {
        pad.vib[0] = u8::from((pad.vib[0] & 0xc0) == 0x40 && (pad.vib[1] & 1) != 0);
        pad.vib[1] = 0;
    }
    if pad.vib != pad.vib_f {
        pad.vib_f = pad.vib;
        unsafe { plat_trigger_vibrate(pad_index as i32, i32::from(pad.vib_f[0]), i32::from(pad.vib_f[1])) };
    }
}

fn adjust_analog(b: &mut [u8; 8]) {
    if b[6] == 0x7f || b[6] == 0x80 {
        b[6] = 0x81;
    }
}

fn start_poll_pad(pad: &mut PadDataS) {
    pad.resp_size_old = pad.resp_size;
    let bl = (pad.button_status & 0xff) as u8;
    let bh = (pad.button_status >> 8) as u8;
    match pad.controller_type {
        PSE_PAD_TYPE_MOUSE => {
            pad.rx_data[..6].copy_from_slice(&[0x12, 0x5a, bl, bh, pad.move_x, pad.move_y]);
            pad.resp_size = 6;
        }
        PSE_PAD_TYPE_NEGCON => {
            pad.rx_data = [0x23, 0x5a, bl, bh, pad.right_joy_x, pad.right_joy_y, pad.left_joy_x, pad.left_joy_y];
            pad.resp_size = 8;
        }
        PSE_PAD_TYPE_GUNCON => {
            pad.rx_data[..4].copy_from_slice(&[0x63, 0x5a, bl, bh]);
            if pad.absolute_x == 65536 || pad.absolute_y == 65536 {
                pad.rx_data[4..8].copy_from_slice(&[0x01, 0x00, 0x0a, 0x00]);
            } else {
                let (mut y_ofs, mut yres) = (0i32, 240i32);
                if let Some(f) = unsafe { GPU_getScreenInfo } {
                    unsafe { f(&raw mut y_ofs, &raw mut yres) };
                }
                let pal = unsafe { kameno_psx_type() != 0 };
                let y_top = (if pal { 0x30 } else { 0x19 }) + y_ofs;
                let w = if pal { 385 } else { 378 };
                let x = 0x40 + ((w * pad.absolute_x) >> 10);
                let y = y_top + ((yres * pad.absolute_y) >> 10);
                pad.rx_data[4] = x as u8;
                pad.rx_data[5] = (x >> 8) as u8;
                pad.rx_data[6] = y as u8;
                pad.rx_data[7] = (y >> 8) as u8;
            }
            pad.resp_size = 8;
        }
        PSE_PAD_TYPE_GUN => {
            pad.rx_data[..4].copy_from_slice(&[0x31, 0x5a, bl, bh]);
            pad.resp_size = 4;
        }
        PSE_PAD_TYPE_ANALOGPAD => {
            if (pad.ds.pad_mode | pad.ds.config_mode) == 0 {
                pad.rx_data[..4].copy_from_slice(&[0x41, 0x5a, bl, bh]);
                pad.resp_size = 4;
            } else {
                pad.rx_data = [0x73, 0x5a, bl, bh, pad.right_joy_x, pad.right_joy_y, pad.left_joy_x, pad.left_joy_y];
                adjust_analog(&mut pad.rx_data);
                pad.resp_size = 8;
            }
        }
        PSE_PAD_TYPE_ANALOGJOY => {
            pad.rx_data = [0x53, 0x5a, bl, bh, pad.right_joy_x, pad.right_joy_y, pad.left_joy_x, pad.left_joy_y];
            adjust_analog(&mut pad.rx_data);
            pad.resp_size = 8;
        }
        PSE_PAD_TYPE_STANDARD => {
            pad.rx_data[..4].copy_from_slice(&[0x41, 0x5a, bl, bh]);
            pad.resp_size = 4;
        }
        _ => {
            pad.rx_data[0] = 0xff;
            pad.resp_size = 1;
        }
    }
}

fn poll_dualshock(pad: &mut PadDataS, pad_index: usize, value: u8, pos: usize) {
    match pos {
        0 => init_buf_for_request(pad, value),
        2 => req_index2_treatment(pad, value),
        7 if pad.tx_data[0] == CMD_VIBRATION_TOGGLE => {
            pad.ds.cmd4d_config.copy_from_slice(&pad.tx_data[2..8]);
        }
        _ => {}
    }

    if pad.tx_data[0] == CMD_READ_DATA_AND_VIBRATE && pad.ds.config_mode_used == 0 && (2..4).contains(&pos) {
        pad.vib[pos - 2] = value;
    } else if pad.tx_data[0] == CMD_READ_DATA_AND_VIBRATE && (2..8).contains(&pos) {
        let dev = usize::from(pad.ds.cmd4d_config[pos - 2]);
        if dev < 2 {
            pad.vib[dev] = value;
        }
    }
    if pos + 1 == usize::from(pad.resp_size) {
        ds_update_vibrate(pad, pad_index);
    }
}

fn poll_single(pads: &mut [PadDataS; 8], port: usize, value: u8, pos: usize, more_data: &mut i32) -> u8 {
    let pad = &mut pads[port];
    if pos < pad.tx_data.len() {
        pad.tx_data[pos] = value;
    }
    if pos == 0 && value != 0x42 && pad.controller_type != PSE_PAD_TYPE_ANALOGPAD {
        pad.resp_size = 1;
        pad.rx_data[0] = 0xff;
    }
    match pad.controller_type {
        PSE_PAD_TYPE_ANALOGPAD => poll_dualshock(pad, port, value, pos),
        PSE_PAD_TYPE_GUN if pos == 2 => unsafe { pl_gun_byte2(port as i32, value) },
        _ => {}
    }
    *more_data = i32::from(pos + 1 < usize::from(pad.resp_size));
    if pos >= usize::from(pad.resp_size) {
        0xff
    } else {
        pad.rx_data[pos]
    }
}

fn poll_multitap(pads: &mut [PadDataS; 8], port: usize, value: u8, pos: usize, more_data: &mut i32) -> u8 {
    if pos == 0 {
        *more_data = i32::from(value == 0x42);
        return 0x80;
    }
    *more_data = i32::from(pos < 33);
    if pos == 1 {
        return 0x5a;
    }
    if pos >= 34 {
        return 0xff;
    }
    let pos_dev = pos - 2;
    let dev = pos_dev / 8;
    let idx = port + dev;
    if pos_dev.is_multiple_of(8) {
        pads[idx].rx_data_old = pads[idx].rx_data;
        start_poll_pad(&mut pads[idx]);
    }
    let sub = pos_dev & 7;
    let mut unused = 0i32;
    poll_single(pads, idx, value, sub, &mut unused);
    if sub < usize::from(pads[idx].resp_size_old) {
        pads[idx].rx_data_old[sub]
    } else {
        0xff
    }
}

fn poll_main(port: usize, value: u8, more_data: &mut i32) -> u8 {
    let g = unsafe { &mut *STATE.0.get() };
    let pos = g.req_pos as usize;
    g.req_pos += 1;
    if pos == 1 {
        g.pads[port].tx_data1 = value;
    }
    if g.replug_frame != 0 {
        if unsafe { frame_counter }.wrapping_sub(g.replug_frame) > REPLUG_FRAMES {
            g.replug_frame = 0;
        }
        *more_data = 0;
        return 0xff;
    }
    if g.pads[port].port_multitap == 0 || g.pads[port].multitap_long_mode_enabled == 0 {
        poll_single(&mut g.pads, port, value, pos, more_data)
    } else {
        poll_multitap(&mut g.pads, port, value, pos, more_data)
    }
}

fn start_poll_main(g: &mut PadState, idx: usize) -> bool {
    g.req_pos = 0;
    let pad = &mut g.pads[idx];
    pad.multitap_long_mode_enabled = if pad.port_multitap != 0 { pad.tx_data1 & 1 } else { 0 };
    if pad.port_multitap == 0 || pad.multitap_long_mode_enabled == 0 {
        start_poll_pad(pad);
        false
    } else {
        true
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn PAD1_startPoll() -> u8 {
    let g = unsafe { &mut *STATE.0.get() };
    g.pads[0].request_pad_index = 0;
    let mut mt = g.pads[0].port_multitap;
    unsafe { PAD1_readPort(&raw mut g.pads[0], &raw mut mt) };
    g.pads[0].port_multitap = mt;
    if start_poll_main(g, 0) {
        for i in 1..4 {
            g.pads[i].request_pad_index = i as i32;
            unsafe { PAD1_readPort(&raw mut g.pads[i], ptr::null_mut()) };
        }
    }
    0xff
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn PAD1_poll(value: u8, more_data: *mut i32) -> u8 {
    poll_main(0, value, unsafe { &mut *more_data })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn PAD2_startPoll() -> u8 {
    let g = unsafe { &mut *STATE.0.get() };
    let idx = if g.pads[0].port_multitap != 0 { 4 } else { 1 };
    g.pads[idx].request_pad_index = idx as i32;
    let mut mt = g.pads[idx].port_multitap;
    unsafe { PAD2_readPort(&raw mut g.pads[idx], &raw mut mt) };
    g.pads[idx].port_multitap = mt;
    if start_poll_main(g, idx) {
        for i in 1..4 {
            g.pads[idx + i].request_pad_index = (idx + i) as i32;
            unsafe { PAD2_readPort(&raw mut g.pads[idx + i], ptr::null_mut()) };
        }
    }
    0xff
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn PAD2_poll(value: u8, more_data: *mut i32) -> u8 {
    let g = unsafe { &*STATE.0.get() };
    let idx = if g.pads[0].port_multitap != 0 { 4 } else { 1 };
    poll_main(idx, value, unsafe { &mut *more_data })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn padReset() {
    let g = unsafe { &mut *STATE.0.get() };
    *g = PadState::new();
    for pad in &mut g.pads {
        pad.rx_data.fill(0xff);
        pad.ds.cmd4d_config.fill(0xff);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn padFreeze(f: *mut c_void, mode: i32) -> i32 {
    let g = unsafe { &mut *STATE.0.get() };
    let sz = core::mem::size_of::<PadDataS>();
    let mut changed = false;
    for pad in &mut g.pads {
        let ct = pad.controller_type;
        let mt = pad.port_multitap;
        pad.save_size = sz as u16;
        unsafe { kameno_gzfreeze(f, mode, ptr::from_mut(pad).cast(), sz as u32) };
        if mode == 0 {
            if ct != 0 && ct != pad.controller_type {
                changed = true;
            }
            if mt != pad.port_multitap {
                changed = true;
            }
        }
    }
    if changed {
        unsafe { padChanged() };
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn padToggleAnalog(index: u32) -> i32 {
    let g = unsafe { &mut *STATE.0.get() };
    if let Some(pad) = g.pads.get_mut(index as usize) {
        pad.ds.pad_mode ^= 1;
        pad.ds.user_toggled = 1;
        i32::from(pad.ds.pad_mode)
    } else {
        -1
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn padChanged() {
    unsafe { padReset() };
    let g = unsafe { &mut *STATE.0.get() };
    let fcnt = unsafe { frame_counter };
    g.replug_frame = if fcnt != 0 { fcnt } else { u32::MAX };
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" {
        fn kameno_pad_size() -> usize;
    }

    #[test]
    fn pad_data_layout_matches_c() {
        assert_eq!(core::mem::size_of::<PadDataS>(), unsafe { kameno_pad_size() });
    }
}
