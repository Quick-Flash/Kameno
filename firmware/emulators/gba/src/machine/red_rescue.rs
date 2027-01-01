/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! USA/Australia cartridge. Fresh boot, no BIOS or save file.
extern crate std;

use super::*;
use crate::packed::{PAGE, PREFIX, Packer, Tail};
use alloc::vec;

// Answer the quiz, accept both names, then attack in place in Tiny Woods.
fn buttons(frame: u32) -> u16 {
    match frame {
        5500..=5503 | 5550..=5553 | 8720..=8723 => 64,
        5520..=5523 | 5580..=5583 | 8750..=8753 => 1,
        0..=219 | 5400..=5999 | 8701..=8799 => 0,
        _ => u16::from(frame % 22 < 4),
    }
}

#[test]
#[ignore = "set RED_RESCUE_ROM to a local B24E cartridge"]
fn tiny_woods() {
    let rom = std::fs::read(std::env::var_os("RED_RESCUE_ROM").expect("RED_RESCUE_ROM")).unwrap();
    assert_eq!(rom.len(), MAX_ROM_SIZE);
    assert_eq!(&rom[0xac..0xb0], b"B24E");
    let mut packer = Packer::new(true);
    let mut tail = Tail::new(&rom[..PREFIX], &packer).unwrap();
    for pos in (PREFIX..rom.len()).step_by(PAGE) {
        tail.push(&rom[pos - 16..pos + PAGE], &mut packer).unwrap();
    }
    let mut game = GameBoyAdvance::with_save_type(
        rom_words(&rom[..PREFIX]),
        Boot::Cartridge,
        tail.save_type(),
    )
    .unwrap();
    game.attach_tail(tail);
    // Code memory as on the device: 2 MiB, replaced 256 KiB at a time.
    #[cfg(feature = "jit")]
    game.enable_jit(Box::new(crate::jit::code::HeapCode::with_runs(
        2 << 20,
        crate::jit::emu::CODE_BASE,
        256 << 10,
    )));
    let mut audio = [0; AUDIO_FRAME_SAMPLES];
    let mut start = 0;
    for frame in 0..=14400 {
        game.set_keys(buttons(frame));
        if game.run(280896) != RunResult::FrameReady {
            assert_eq!(game.run(280896), RunResult::FrameReady, "frame {frame}");
        }
        game.copy_audio(&mut audio);
        if frame == 10100 {
            start = game.cpu.bus.tail.as_ref().unwrap().misses();
        }
        // Pixel hashes from the flat 32 MiB interpreter, using headless --frame-log.
        let expected = match frame {
            5400 => 0x2659f363b37a74e7,  // partner name
            8700 => 0x2f1160f9b3029328,  // player name
            10800 => 0x2cae35779bfc0cfe, // Tiny Woods
            12600 => 0x4f0f48e13962579e, // Pidgey
            13600 => 0x115c26f5f37e3704, // Wurmple and Sunkern
            13700 => 0x26bad4c4c03b90de, // Wurmple defeated
            14000 => 0x9adfff1ad274a5e2, // Sunkern defeated
            14400 => 0xeff78bf8cd172c35,
            _ => continue,
        };
        let hash = game.frame().iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &p| {
            (h ^ u64::from(p)).wrapping_mul(0x100_0000_01b3)
        });
        assert_eq!(hash, expected, "frame {frame}");
    }
    let misses = game.cpu.bus.tail.as_ref().unwrap().misses() - start;
    std::println!(
        "Tiny Woods: {misses} misses, {} KiB decoded",
        misses * PAGE / 1024
    );
    assert!(misses * PAGE < 8 * 1024 * 1024, "cartridge cache thrashing");
}
