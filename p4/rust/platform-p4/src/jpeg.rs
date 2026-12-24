/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// The register sequence follows ESP-IDF's `esp_driver_jpeg` decoder and
// `hal/jpeg_hal.c` (Apache-2.0, Copyright Espressif Systems (Shanghai)
// CO LTD).

//! Baseline JPEG decoding on the P4's JPEG engine, straight to RGB565.
//!
//! The CPU parses the headers and loads the tables into the engine; DMA2D
//! TX channel 0 feeds it the scan, and RX channel 0 puts its macro blocks
//! back in raster order and converts YUV to RGB565. Both channels belong to
//! the PPA scaler otherwise (see [`crate::dma::Channel0`]).

use alloc::boxed::Box;
use core::sync::atomic::{AtomicBool, Ordering, compiler_fence};

use esp_hal::dma::aligned::DmaAlignedRef;
use esp_hal::peripherals::{DMA2D, HP_SYS_CLKRST, JPEG};

/// Why a picture was not decoded here (the caller can still decode it in
/// software).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Not a JPEG this engine takes: progressive, 12-bit, grayscale, odd
    /// sampling, no Huffman tables, too large, or a broken header.
    Unsupported(&'static str),
    /// The output does not fit the buffer, or is not 128-byte aligned.
    Buffer,
    /// The PPA scaler held the channels for too long.
    Busy,
    /// The engine reported an error (JPEG interrupt bits), or timed out (0).
    Decode(u32),
}

/// What [`decode`] writes: `padded_width x padded_height` RGB565 pixels
/// (rows of `padded_width`), the picture in the top-left `width x height`.
#[derive(Debug, Clone, Copy)]
pub struct Info {
    pub width: u32,
    pub height: u32,
    pub padded_width: u32,
    pub padded_height: u32,
}

/// The headers the engine needs, parsed.
pub struct Header {
    info: Info,
    /// Macro block height in pixels (8 or 16).
    mcu_height: u32,
    /// Sampling of the luma component: 0x11, 0x21 or 0x22.
    sampling: u8,
    /// (id, horizontal, vertical, quantization table) per component.
    components: [(u8, u8, u8, u8); 3],
    /// Quantization tables in natural order.
    quantization: [[u16; 64]; 4],
    /// Huffman code counts per length and values, by [class][id]: class 0
    /// is DC, 1 is AC.
    huffman_counts: [[[u8; 16]; 2]; 2],
    huffman_values: [[[u8; 256]; 2]; 2],
    restart_interval: u16,
    /// Offset of the SOS marker: the engine reads from there.
    scan: usize,
}

impl Header {
    /// To [`Header::parse`] into, for picture after picture.
    pub fn empty() -> Box<Self> {
        Box::new(Header {
            info: Info { width: 0, height: 0, padded_width: 0, padded_height: 0 },
            mcu_height: 0,
            sampling: 0,
            components: [(0, 0, 0, 0); 3],
            quantization: [[0; 64]; 4],
            huffman_counts: [[[0; 16]; 2]; 2],
            huffman_values: [[[0; 256]; 2]; 2],
            restart_interval: 0,
            scan: 0,
        })
    }

    pub fn info(&self) -> Info {
        self.info
    }

    /// Parse the headers of a baseline JPEG up to its scan.
    pub fn parse(&mut self, data: &[u8]) -> Result<(), Error> {
        let bad = Error::Unsupported("broken header");
        self.restart_interval = 0;
        let (mut frame, mut tables) = (false, false);
        let mut pos = 0;
        loop {
            let (&[0xff, marker], rest) = data.get(pos..).and_then(|d| d.split_first_chunk::<2>()).ok_or(bad)? else {
                return Err(bad);
            };
            match marker {
                0xd8 | 0xff => {
                    // Start of image; or a fill byte before a marker.
                    pos += if marker == 0xd8 { 2 } else { 1 };
                    continue;
                }
                0xda => {
                    self.scan = pos;
                    break;
                }
                0xc1..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => return Err(Error::Unsupported("not baseline")),
                _ => {}
            }
            let len = usize::from(u16::from_be_bytes(*rest.first_chunk::<2>().ok_or(bad)?));
            let body = rest.get(2..len).ok_or(bad)?;
            match marker {
                0xc0 => {
                    parse_frame(self, body)?;
                    frame = true;
                }
                0xc4 => {
                    parse_huffman(self, body)?;
                    tables = true;
                }
                0xdb => parse_quantization(self, body)?,
                0xdd => self.restart_interval = u16::from_be_bytes(*body.first_chunk::<2>().ok_or(bad)?),
                _ => {}
            }
            pos += 2 + len;
        }
        if !frame {
            return Err(bad);
        }
        if !tables {
            return Err(Error::Unsupported("no Huffman tables"));
        }
        Ok(())
    }
}

/// Largest side the DMA2D descriptors can describe.
const MAX_SIDE: u32 = 0x3fff;

const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57,
    50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

fn parse_frame(header: &mut Header, body: &[u8]) -> Result<(), Error> {
    let bad = Error::Unsupported("broken frame header");
    let (&[precision, h0, h1, w0, w1, count], mut rest) = body.split_first_chunk::<6>().ok_or(bad)?;
    if precision != 8 {
        return Err(Error::Unsupported("not 8-bit"));
    }
    if count != 3 {
        return Err(Error::Unsupported("not YCbCr"));
    }
    let (height, width) = (u32::from(u16::from_be_bytes([h0, h1])), u32::from(u16::from_be_bytes([w0, w1])));
    for component in &mut header.components {
        let (&[id, factors, table], next) = rest.split_first_chunk::<3>().ok_or(bad)?;
        if table > 3 {
            return Err(bad);
        }
        *component = (id, factors >> 4, factors & 15, table);
        rest = next;
    }
    let sampling = (header.components[0].1 << 4) | header.components[0].2;
    let chroma_plain = header.components[1..].iter().all(|&(_, h, v, _)| h == 1 && v == 1);
    if !matches!(sampling, 0x11 | 0x21 | 0x22) || !chroma_plain {
        return Err(Error::Unsupported("sampling"));
    }
    let (mcu_w, mcu_h) = (u32::from(sampling >> 4) * 8, u32::from(sampling & 15) * 8);
    let (padded_width, padded_height) = (width.div_ceil(mcu_w) * mcu_w, height.div_ceil(mcu_h) * mcu_h);
    if width == 0 || height == 0 || padded_width > MAX_SIDE || padded_height > MAX_SIDE {
        return Err(Error::Unsupported("size"));
    }
    header.sampling = sampling;
    header.mcu_height = mcu_h;
    header.info = Info { width, height, padded_width, padded_height };
    Ok(())
}

fn parse_quantization(header: &mut Header, mut body: &[u8]) -> Result<(), Error> {
    let bad = Error::Unsupported("broken quantization table");
    while let Some((&info, rest)) = body.split_first() {
        let (precision, id) = (info >> 4, usize::from(info & 15));
        let table = header.quantization.get_mut(id).ok_or(bad)?;
        let size = if precision == 0 { 64 } else { 128 };
        let values = rest.get(..size).ok_or(bad)?;
        for (i, &natural) in ZIGZAG.iter().enumerate() {
            table[usize::from(natural)] = if precision == 0 {
                u16::from(values[i])
            } else {
                u16::from_be_bytes([values[i * 2], values[i * 2 + 1]])
            };
        }
        body = rest.get(size..).ok_or(bad)?;
    }
    Ok(())
}

fn parse_huffman(header: &mut Header, mut body: &[u8]) -> Result<(), Error> {
    let bad = Error::Unsupported("broken Huffman table");
    while let Some((&info, rest)) = body.split_first() {
        let (class, id) = (usize::from(info >> 4), usize::from(info & 15));
        if class > 1 || id > 1 {
            return Err(bad);
        }
        let counts = *rest.first_chunk::<16>().ok_or(bad)?;
        let total = counts.iter().map(|&n| usize::from(n)).sum::<usize>();
        let values = rest.get(16..16 + total).ok_or(bad)?;
        if total > 256 {
            return Err(bad);
        }
        header.huffman_counts[class][id] = counts;
        header.huffman_values[class][id] = [0; 256];
        header.huffman_values[class][id][..total].copy_from_slice(values);
        body = rest.get(16 + total..).ok_or(bad)?;
    }
    Ok(())
}

/// The first code of each length, left-aligned to 16 bits, as the engine
/// wants it (`0xffff` where a length has no codes).
fn minimum_codes(counts: &[u8; 16]) -> [u32; 16] {
    let mut minimum = [0xffff; 16];
    let mut code = 0u32;
    for (length, &count) in counts.iter().enumerate() {
        if count != 0 {
            minimum[length] = code << (15 - length);
        }
        code = (code + u32::from(count)) << 1;
    }
    minimum
}

/// DMA2D descriptors (tx, rx), alone in their cache lines.
#[repr(C, align(128))]
struct Descs([[u32; 6]; 2]);
static mut DESCS: Descs = Descs([[0; 6]; 2]);

static CLOCK_ON: AtomicBool = AtomicBool::new(false);

/// Microseconds to wait for a picture before giving up (a 12 MP photo
/// takes well under this).
const TIMEOUT_US: u64 = 3_000_000;
/// How long to wait for a running scale to give the channels back.
const BUSY_US: u64 = 200_000;

/// The JPEG interrupt bits that mean the decode failed (all decoder events
/// but the end of output).
const ERRORS: u32 = 0x01fc_e1fc;

/// Decode the picture `header` was parsed from into `out`, blocking until
/// the engine is done.
pub fn decode(data: &[u8], header: &Header, out: &mut [u16]) -> Result<(), Error> {
    let info = header.info;
    let pixels = (info.padded_width * info.padded_height) as usize;
    let out_addr = out.as_ptr() as usize;
    if out.len() < pixels || out_addr % 128 != 0 || pixels * 2 % 128 != 0 {
        return Err(Error::Buffer);
    }
    let scan = data.get(header.scan..).ok_or(Error::Unsupported("broken header"))?;

    let start = crate::now_us();
    let channels = loop {
        if let Some(channels) = crate::dma::Channel0::take() {
            break channels;
        }
        if crate::now_us().wrapping_sub(start) > BUSY_US {
            return Err(Error::Busy);
        }
        core::hint::spin_loop();
    };

    let clkrst = HP_SYS_CLKRST::regs();
    if !CLOCK_ON.swap(true, Ordering::Relaxed) {
        clkrst.soc_clk_ctrl1().modify(|_, w| w.jpeg_sys_clk_en().set_bit());
    }
    clkrst.hp_rst_en0().modify(|_, w| w.rst_en_jpeg().set_bit());
    clkrst.hp_rst_en0().modify(|_, w| w.rst_en_jpeg().clear_bit());

    load_tables(header);
    start_dma(scan, header, out_addr, pixels * 2);
    let result = wait();
    // The channels reset (and go back to the scaler) when `channels` drops.
    drop(channels);
    if result.is_err() {
        clkrst.hp_rst_en0().modify(|_, w| w.rst_en_jpeg().set_bit());
        clkrst.hp_rst_en0().modify(|_, w| w.rst_en_jpeg().clear_bit());
    }
    // SAFETY: `out` is 128-byte aligned and a whole number of cache lines
    // (checked above), and the engine is done with it.
    unsafe { DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(out_addr as *const u8, pixels * 2)).invalidate() };
    result
}

fn load_tables(header: &Header) {
    let jpeg = JPEG::regs();
    let info = header.info;
    // SAFETY (all register writes below): the values fit their fields, as
    // ESP-IDF's decoder writes them.
    jpeg.config().modify(|_, w| w.soft_rst().set_bit());
    jpeg.config().modify(|_, w| w.soft_rst().clear_bit());
    jpeg.config().modify(|_, w| w.mode().set_bit());
    // The engine needs a zero size before each new picture (ESP-IDF).
    unsafe { jpeg.pic_size().write(|w| w.va().bits(0).ha().bits(0)) };

    for (id, table) in header.quantization.iter().enumerate() {
        unsafe {
            jpeg.dqt_info().modify(|_, w| match id {
                0 => w.t0_dqt_info().bits(0),
                1 => w.t1_dqt_info().bits(1),
                2 => w.t2_dqt_info().bits(2),
                _ => w.t3_dqt_info().bits(3),
            });
        }
        for &q in table {
            let q = u32::from(q);
            unsafe {
                match id {
                    0 => jpeg.t0qnr().write(|w| w.t0_qnr_val().bits(q)),
                    1 => jpeg.t1qnr().write(|w| w.t1_qnr_val().bits(q)),
                    2 => jpeg.t2qnr().write(|w| w.t2_qnr_val().bits(q)),
                    _ => jpeg.t3qnr().write(|w| w.t3_qnr_val().bits(q)),
                };
            }
        }
    }

    unsafe {
        jpeg.pic_size().write(|w| w.va().bits(info.padded_height as u16).ha().bits(info.padded_width as u16));
        jpeg.decode_conf().modify(|_, w| w.component_num().bits(3).restart_interval().bits(header.restart_interval));
    }
    for (i, &(id, h, v, table)) in header.components.iter().enumerate() {
        unsafe { jpeg.c(i).modify(|_, w| w.id().bits(id).x_factor().bits(h).y_factor().bits(v).dqt_tbl_sel().bits(table)) };
    }

    // DC 0, DC 1, AC 0, AC 1: code counts as running totals, the first code
    // of each length, then the values.
    for (class, id) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        let counts = &header.huffman_counts[class][id];
        let minimum = minimum_codes(counts);
        let mut total = 0u32;
        for (&count, &min) in counts.iter().zip(&minimum) {
            total += u32::from(count);
            unsafe {
                match (class, id) {
                    (0, 0) => {
                        jpeg.dht_totlen_dc0().write(|w| w.dht_totlen_dc0().bits(total));
                        jpeg.dht_codemin_dc0().write(|w| w.dht_codemin_dc0().bits(min));
                    }
                    (0, _) => {
                        jpeg.dht_totlen_dc1().write(|w| w.dht_totlen_dc1().bits(total));
                        jpeg.dht_codemin_dc1().write(|w| w.dht_codemin_dc1().bits(min));
                    }
                    (_, 0) => {
                        jpeg.dht_totlen_ac0().write(|w| w.dht_totlen_ac0().bits(total));
                        jpeg.dht_codemin_ac0().write(|w| w.dht_codemin_ac0().bits(min));
                    }
                    _ => {
                        jpeg.dht_totlen_ac1().write(|w| w.dht_totlen_ac1().bits(total));
                        jpeg.dht_codemin_ac1().write(|w| w.dht_codemin_ac1().bits(min));
                    }
                }
            }
        }
        let values = &header.huffman_values[class][id];
        let values = if class == 0 { &values[..16] } else { &values[..] };
        for &value in values {
            let value = u32::from(value);
            unsafe {
                match (class, id) {
                    (0, 0) => jpeg.dht_val_dc0().write(|w| w.dht_val_dc0().bits(value)),
                    (0, _) => jpeg.dht_val_dc1().write(|w| w.dht_val_dc1().bits(value)),
                    (_, 0) => jpeg.dht_val_ac0().write(|w| w.dht_val_ac0().bits(value)),
                    _ => jpeg.dht_val_ac1().write(|w| w.dht_val_ac1().bits(value)),
                };
            }
        }
    }
    unsafe { jpeg.int_clr().write(|w| w.bits(u32::MAX)) };
}

/// YUV to RGB, full range (JFIF), in 1/256: rows R, G, B of
/// (Y, U, V, offset), the offset including the -128 of U and V and +0.5
/// for rounding.
const YUV_TO_RGB: [[i32; 4]; 3] = [[256, 0, 359, -45_824], [256, -88, -183, 34_816], [256, 454, 0, -57_984]];

fn start_dma(scan: &[u8], header: &Header, out_addr: usize, out_bytes: usize) {
    const BURST_128_BYTES: u8 = 4;
    const MACRO_BLOCK_NONE: u8 = 3;
    const JPEG_TRIGGER: u8 = 0;
    let dma = DMA2D::regs();
    let (macro_block, block_width, input) = match header.sampling {
        0x11 => (0, 32, 2),
        0x21 => (1, 64, 0),
        _ => (2, 48, 0),
    };
    // SAFETY (register writes): the values fit their fields, as ESP-IDF's
    // decoder and 2D-DMA driver write them.
    unsafe {
        dma.out_peri_sel_ch(0).write(|w| w.out_peri_sel_ch().bits(JPEG_TRIGGER));
        dma.in_peri_sel_ch(0).write(|w| w.in_peri_sel_ch().bits(JPEG_TRIGGER));
        dma.out_conf0_ch(0).modify(|_, w| {
            w.out_eof_mode_ch().set_bit();
            w.out_page_bound_en_ch().set_bit();
            w.out_mem_burst_length_ch().bits(BURST_128_BYTES);
            w.out_macro_block_size_ch().bits(MACRO_BLOCK_NONE);
            w.outdscr_burst_en_ch().set_bit()
        });
        dma.in_conf0_ch(0).modify(|_, w| {
            w.in_page_bound_en_ch().set_bit();
            w.in_mem_burst_length_ch().bits(BURST_128_BYTES);
            w.in_macro_block_size_ch().bits(macro_block);
            w.in_reorder_en_ch().set_bit();
            w.indscr_burst_en_ch().set_bit()
        });
        // Input YUV (4:2:x or 4:4:4), the converter on, output RGB565 (the
        // scramble stays at its reset value, which keeps red high).
        dma.in_color_convert_ch0().write(|w| w.bits((input << 3) | (1 << 2)));
        let field = |value: i32, bits: u32| (value as u32) & ((1 << bits) - 1);
        let words = YUV_TO_RGB.map(|[a, b, c, d]| (field(a, 10) | field(b, 11) << 10, field(c, 10) | field(d, 18) << 10));
        dma.in_color_param0_ch0().write(|w| w.bits(words[0].0));
        dma.in_color_param1_ch0().write(|w| w.bits(words[0].1));
        dma.in_color_param2_ch0().write(|w| w.bits(words[1].0));
        dma.in_color_param3_ch0().write(|w| w.bits(words[1].1));
        dma.in_color_param4_ch0().write(|w| w.bits(words[2].0));
        dma.in_color_param5_ch0().write(|w| w.bits(words[2].1));
    }

    const DMA2D_EN: u32 = 1 << 29;
    const OWNER: u32 = 1 << 31;
    const MODE_MULTIPLE: u32 = 1 << 28;
    const PBYTE_1: u32 = 1 << 28;
    const PBYTE_2: u32 = 3 << 28;
    let len = scan.len() as u32;
    let (low, high) = (len & 0x3fff, (len >> 14) & 0x3fff);
    let info = header.info;
    // SAFETY: the descriptors are only used here, while this decode holds
    // the channels, and the hardware is idle.
    let descs = unsafe { &mut *(&raw mut DESCS) };
    descs.0 = [
        // The scan as one 1D block: its length split over both size fields.
        [low | low << 14 | OWNER, high | high << 14 | PBYTE_1, 0, scan.as_ptr() as u32, 0, 0],
        // The picture in macro-block rows, written as whole blocks.
        [
            header.mcu_height | block_width << 14 | DMA2D_EN | OWNER,
            info.padded_height | info.padded_width << 14 | PBYTE_2,
            MODE_MULTIPLE,
            out_addr as u32,
            0,
            0,
        ],
    ];
    // SAFETY: the scan is only read, `out` is whole cache lines (checked by
    // `decode`) that the engine overwrites, and the descriptors are alone
    // in their cache lines.
    unsafe {
        DmaAlignedRef::new_unchecked(scan).writeback();
        DmaAlignedRef::new_unchecked(core::slice::from_raw_parts(out_addr as *const u8, out_bytes)).invalidate();
        DmaAlignedRef::new_unchecked(core::slice::from_raw_parts((&raw const descs.0).cast::<u8>(), core::mem::size_of_val(&descs.0))).writeback();
    }
    compiler_fence(Ordering::SeqCst);
    // SAFETY: the descriptors address valid buffers, as above.
    unsafe {
        dma.out_link_addr_ch(0).write(|w| w.outlink_addr_ch().bits(&raw const descs.0[0] as u32));
        dma.in_link_addr_ch(0).write(|w| w.inlink_addr_ch().bits(&raw const descs.0[1] as u32));
    }
    dma.out_link_conf_ch(0).modify(|_, w| w.outlink_start_ch().set_bit());
    dma.in_link_conf_ch(0).modify(|_, w| w.inlink_start_ch().set_bit());
    JPEG::regs().config().modify(|_, w| w.jpeg_start().set_bit());
}

fn wait() -> Result<(), Error> {
    let dma = DMA2D::regs();
    let start = crate::now_us();
    loop {
        let rx = dma.in_int_raw_ch(0).read();
        let tx = dma.out_int_raw_ch(0).read();
        let jpeg = JPEG::regs().int_raw().read().bits();
        if jpeg & ERRORS != 0 {
            return Err(Error::Decode(jpeg));
        }
        if rx.in_dscr_err_ch_int_raw().bit() || rx.in_err_eof_ch_int_raw().bit() || tx.out_dscr_err_ch_int_raw().bit() {
            return Err(Error::Decode(0));
        }
        if rx.in_suc_eof_ch_int_raw().bit() {
            return Ok(());
        }
        if crate::now_us().wrapping_sub(start) > TIMEOUT_US {
            return Err(Error::Decode(0));
        }
        core::hint::spin_loop();
    }
}

