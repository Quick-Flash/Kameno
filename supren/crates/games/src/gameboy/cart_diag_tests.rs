/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Included by `cart.rs`'s tests (`mod measure`): host measurements of a
// ROM file's speed and cache behaviour, all ignored, run one by one with
// `GB_ROM` set.

use super::*;

/// Host time per frame with and without line rendering.
/// `GB_ROM=game.gbc cargo test --release -p supren-games render_share -- --ignored --nocapture`
#[test]
#[ignore = "needs a ROM file in GB_ROM"]
fn render_share() {
    let rom = std::fs::read(std::env::var("GB_ROM").expect("GB_ROM")).expect("read GB_ROM");
    for draw in [true, false] {
        DRAW.store(draw, std::sync::atomic::Ordering::Relaxed);
        let mut gb = Box::new(Gb::new(Direct {
            ram: std::vec![0; 0x20000],
            rom: rom.clone(),
            frame: Box::new([[0; WIDTH]; HEIGHT]),
        }));
        assert_eq!(gb.init(), GbInitError::NoError);
        gb.init_lcd();
        for frame in 0..1200 {
            gb.direct.joypad = joypad(frame);
            gb.run_frame();
        }
        let start = std::time::Instant::now();
        for frame in 1200..3600 {
            gb.direct.joypad = joypad(frame);
            gb.run_frame();
        }
        std::println!(
            "draw {draw}: {:.1} us/frame",
            start.elapsed().as_secs_f64() * 1e6 / 2400.0
        );
    }
}

/// Distinct ROM pages touched per frame and per second.
/// `GB_ROM=game.gbc cargo test --release -p supren-games working_set -- --ignored --nocapture`
#[test]
#[ignore = "needs a ROM file in GB_ROM"]
fn working_set() {
    let rom = std::fs::read(std::env::var("GB_ROM").expect("GB_ROM")).expect("read GB_ROM");
    let mut gb = Box::new(Gb::new(Direct {
        ram: std::vec![0; 0x20000],
        rom,
        frame: Box::new([[0; WIDTH]; HEIGHT]),
    }));
    assert_eq!(gb.init(), GbInitError::NoError);
    gb.init_lcd();
    let mut window = std::collections::BTreeSet::new();
    for frame in 0..3600 {
        if frame % 60 == 0 {
            TOUCHED.lock().unwrap().clear();
        }
        gb.direct.joypad = joypad(frame);
        gb.run_frame();
        if frame % 60 == 59 {
            window = TOUCHED.lock().unwrap().clone();
            std::print!("{} ", window.len());
        }
    }
    std::println!();
    let _ = window;
    let mut per_frame = std::vec::Vec::new();
    let mut second = std::collections::BTreeSet::new();
    for frame in 1200..1260 {
        TOUCHED.lock().unwrap().clear();
        gb.direct.joypad = joypad(frame);
        gb.run_frame();
        let pages = TOUCHED.lock().unwrap().clone();
        per_frame.push(pages.len());
        second.extend(pages);
    }
    let banks: std::collections::BTreeSet<u32> = second.iter().map(|p| p / 32).collect();
    std::println!(
        "pages per frame {:?}.. second {} banks {:?}",
        &per_frame[..8],
        second.len(),
        banks
    );
}

/// Cache misses through the device-sized pool (`EXTRA` bytes more if
/// set) over 2400 frames, with no input as the device tools run (`INPUT`
/// set: the scripted input of the other tests):
/// `GB_ROM=game.gbc cargo test --release -p supren-games miss_bursts -- --ignored --nocapture`
#[test]
#[ignore = "needs a ROM file in GB_ROM"]
fn miss_bursts() {
    let rom = std::fs::read(std::env::var("GB_ROM").expect("GB_ROM")).expect("read GB_ROM");
    let sectors = rom.len().div_ceil(SECTOR);
    let card: &'static MemCard = Box::leak(Box::new(MemCard {
        bytes: std::sync::Mutex::new(rom.clone()),
    }));
    let store: &'static dyn RomStore = card;
    let mut layout = RomLayout {
        len: rom.len() as u32,
        extents: [Extent::default(); EXTENTS_MAX],
        extent_count: 1,
    };
    layout.extents[0] = Extent {
        file_sector: 0,
        lba: 0,
        sectors: sectors as u32,
    };
    let scratch: &'static mut GbScratch = Box::leak(Box::new(GbScratch::zero()));
    let pool: &'static mut [u8] = Box::leak(std::vec![0u8; TEST_POOL + std::env::var("EXTRA").map_or(0, |v| v.parse::<usize>().unwrap())].into_boxed_slice());
    let mut gb = Box::new(Gb::new(CartHost::new(scratch, pool, store)));
    gb.host.load(layout, RomName::EMPTY).unwrap();
    assert_eq!(gb.init(), GbInitError::NoError);
    let ram_len = gb.get_save_size() as usize;
    let mut save = RomLayout {
        len: 0,
        extents: [Extent::default(); EXTENTS_MAX],
        extent_count: 0,
    };
    store
        .open_save(
            crate::gameboy::store::RomFolder::GameBoy,
            &RomName::EMPTY,
            ram_len as u32,
            &mut save,
        )
        .unwrap();
    gb.host.fit_ram(ram_len, Some(save)).unwrap();
    gb.init_lcd();
    let (mut total, mut seq, mut max, mut over) = (0, 0, 0, 0);
    let input = std::env::var("INPUT").is_ok();
    for frame in 0..2400 {
        gb.direct.joypad = if input { joypad(frame) } else { 0xff };
        MISSLOG.lock().unwrap().clear();
        gb.run_frame();
        let log = MISSLOG.lock().unwrap().clone();
        total += log.len();
        seq += log.windows(2).filter(|w| w[1] == w[0] + 1).count();
        max = max.max(log.len());
        over += usize::from(log.len() >= 20);
    }
    std::println!(
        "RESULT total {total} max {max} frames>=20 {over} seq {seq} slots {}",
        gb.host.slots
    );
}

/// Host speed of the device path (page cache included):
/// `GB_ROM=game.gbc cargo test --release -p supren-games host_speed -- --ignored --nocapture`
#[test]
#[ignore = "needs a ROM file in GB_ROM"]
fn host_speed_through_the_page_cache() {
    let path = std::env::var("GB_ROM").expect("GB_ROM");
    let rom = std::fs::read(path).expect("read GB_ROM");
    let sectors = rom.len().div_ceil(SECTOR);
    let card: &'static MemCard = Box::leak(Box::new(MemCard {
        bytes: std::sync::Mutex::new(rom.clone()),
    }));
    let store: &'static dyn RomStore = card;
    let mut layout = RomLayout {
        len: rom.len() as u32,
        extents: [Extent::default(); EXTENTS_MAX],
        extent_count: 1,
    };
    layout.extents[0] = Extent {
        file_sector: 0,
        lba: 0,
        sectors: sectors as u32,
    };
    let scratch: &'static mut GbScratch = Box::leak(Box::new(GbScratch::zero()));
    let pool: &'static mut [u8] = Box::leak(std::vec![0u8; TEST_POOL].into_boxed_slice());
    let mut gb = Box::new(Gb::new(CartHost::new(scratch, pool, store)));
    gb.host.load(layout, RomName::EMPTY).unwrap();
    assert_eq!(gb.init(), GbInitError::NoError);
    let ram_len = gb.get_save_size() as usize;
    let mut save = RomLayout {
        len: 0,
        extents: [Extent::default(); EXTENTS_MAX],
        extent_count: 0,
    };
    store
        .open_save(
            crate::gameboy::store::RomFolder::GameBoy,
            &RomName::EMPTY,
            ram_len as u32,
            &mut save,
        )
        .unwrap();
    gb.host.fit_ram(ram_len, Some(save)).unwrap();
    gb.init_lcd();
    let frames = 3600;
    let start = std::time::Instant::now();
    for frame in 0..frames {
        gb.direct.joypad = joypad(frame);
        gb.run_frame();
    }
    std::println!(
        "{:.1} us/frame",
        start.elapsed().as_secs_f64() * 1e6 / f64::from(frames)
    );
}

/// Where a ROM spends its instructions: PC histogram over 60 frames
/// after 20 s. `GB_ROM=game.gbc cargo test --release -p supren-games pc_histogram -- --ignored --nocapture`
#[test]
#[ignore = "needs a ROM file in GB_ROM"]
fn pc_histogram() {
    let rom = std::fs::read(std::env::var("GB_ROM").expect("GB_ROM")).expect("read GB_ROM");
    let mut gb = Box::new(Gb::new(Direct {
        ram: std::vec![0; 0x20000],
        rom,
        frame: Box::new([[0; WIDTH]; HEIGHT]),
    }));
    assert_eq!(gb.init(), GbInitError::NoError);
    gb.init_lcd();
    for frame in 0..1200 {
        gb.direct.joypad = joypad(frame);
        gb.run_frame();
    }
    let mut counts = std::collections::HashMap::<(u16, u16), u32>::new();
    let mut total = 0u32;
    let mut halted = 0u32;
    for frame in 1200..1260 {
        gb.direct.joypad = joypad(frame);
        gb.flags.gb_frame = false;
        while !gb.flags.gb_frame {
            let bank = if gb.cpu_reg.pc >= 0x4000 && gb.cpu_reg.pc < 0x8000 {
                gb.selected_rom_bank
            } else {
                0
            };
            *counts.entry((bank, gb.cpu_reg.pc)).or_default() += 1;
            total += 1;
            halted += u32::from(gb.flags.gb_halt);
            let _ = gb.step();
        }
    }
    let mut top: Vec<_> = counts.into_iter().collect();
    top.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
    std::println!(
        "steps/frame {} halted {}% double speed {} tac {:02x} ie {:02x}",
        total / 60,
        halted * 100 / total.max(1),
        gb.cgb.double_speed,
        gb.tac(),
        gb.interrupt_enable()
    );
    for ((bank, pc), n) in top.iter().take(16) {
        std::println!(
            "{bank:02x}:{pc:04x} {:.1}%",
            f64::from(*n) * 100.0 / f64::from(total)
        );
    }
}
