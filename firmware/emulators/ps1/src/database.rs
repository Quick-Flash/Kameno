// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-game compatibility hack database (`database.c`).

use crate::pad_sio::padToggleAnalog;
use crate::sio::McdDisable;
use crate::system::{CdromId, Config, ConfigHacks};

const MEMORYCARD_HACK_DB: &[&str] = &[
    // Lifeforce Tenka / Codename Tenka
    "SLES00613", "SLED00690", "SLES00614", "SLES00615",
    "SLES00616", "SLES00617", "SCUS94409",
];

const CDR_READ_HACK_DB: &[&str] = &[
    // T'ai Fu - Wrath of the Tiger
    "SLUS00787",
];

const GPU_SLOW_LLIST_DB: &[&str] = &[
    "SLPS00636",
    "SLES01712", "SLPS01525", "SLPS91138", "SLPM87102", "SLUS00823",
    "SCES02834", "SCUS94570", "SCUS94616", "SCUS94654",
    "SLUS01120", "SLES02722", "SLES02723", "SLES02724", "SLPS02758", "SLPM80564",
    "SCES03840", "SLPM86028", "SLUS01360",
    "SCUS94550", "SCES00392", "SCUS94174", "SCES01022",
    "SCED00287", "SCES00886", "SLUS00481",
    "SLPM86715",
    "SLES00330", "SLPS00394", "SLUS00014",
    "SCES01338", "SCES02072", "SCUS94427",
    "SLES02731", "SLPS02477", "SLPS03198", "SLUS01138",
];

const GPU_CENTERING_HACK_DB: &[&str] = &[
    "SLPM86042", "SLPM86103", "SLPM87323",
    "SLPM86037",
    "SLPM86009",
];

const DUALSHOCK_INIT_ANALOG_HACK_DB: &[&str] = &["SLUS00546"];

const FRACTIONAL_FRAMERATE_HACK_DB: &[&str] = &[
    "SLUS00288", "SLES00608",
    "SLPM86503", "SLPM86752", "SLPM86266", "SLPM86831", "SLUS01446",
    "SLES04097", "SLES04163",
    "SCUS94425", "SCES02104",
];

const F1_HACK_DB: &[&str] = &[
    "SCES03886",
    "SLUS00870", "SCPS10101", "SCES01979", "SLES01979",
    "SLUS01134", "SCES02777", "SCES02778", "SCES02779",
    "SCES03404", "SCES03423", "SCES03424", "SCES03524",
];

const ALT_FLIP_DB: &[&str] = &[
    "SLPS00574", "SLPM80054",
    "SLUS00620",
];

const DRC_NO_THREAD_DB: &[&str] = &["SLUS01414"];

const NEEDS_INTERLACE_DB: &[&str] = &["SLES00483"];

// Games where DisableStalls hurts GPU/VBlank pacing on hardware.
const KEEP_STALLS_DB: &[&str] = &["TEKKEN3SL", "SLUS00402", "SCES01237", "SLPS01300"];

const CYCLE_MULTIPLIER_OVERRIDES: &[(i32, &[&str])] = &[
    // Gran Turismo 2 Arcade (US): 1.75 cycles/insn keeps its 30 fps in races.
    // Tony Hawk's Pro Skater 2 had it too, but then runs below full speed, and
    // the sound is stretched and lower for it.
    (175, &["SCUS94455"]),
    (202, &["SLPS01868"]),
    (190, &["SLPS02528", "SLPS02636"]),
    (174, &["SLES00477"]),
    (170, &["SLUS00726", "SLPS01490"]),
    (125, &["SLUS01042", "SLUS01055", "SLES02558", "SLES12558"]),
    (125, &["SLES02559", "SLES12559", "SLES02560", "SLES12560"]),
    (125, &["SLES02561", "SLES12561", "SLES02562", "SLES12562"]),
    (125, &["SCPS45467", "SCPS45468", "SLPS02480", "SLPS02481"]),
    (222, &["SLES01549", "SLES02063", "SLES02064"]),
    (153, &["SLUS01032", "SLES02914"]),
    (310, &["SLUS01114", "SLES03286"]),
    (169, &["SCUS94240"]),
    (200, &["SCES02873"]),
    (200, &["SLUS00183", "SLES00159", "SLPS00083", "SLPM80008"]),
    (153, &["SLUS00943"]),
    (200, &["SLUS01519", "SCPS45260", "SLPS01463"]),
    (160, &["SCUS94254", "SCUS94366", "SCES01752"]),
    (160, &["SCES01944", "SCES01945", "SCES01946", "SCES01947"]),
    (232, &["SLES03298"]),
    (200, &["SLPS03023"]),
    (161, &["SLUS00002", "SLPS00199", "SLES00068"]),
];

const GPU_TIMING_HACK_DB: &[(i32, &[&str])] = &[
    (1024, &["SLUS00630", "SLES00755"]),
    (300 * 1024, &["SLUS01120", "SLES02722", "SLES02723", "SLES02724"]),
    (300 * 1024, &["SLPS02758", "SLPM80564"]),
    (512 * 1024, &["SLUS00240", "SCES00577"]),
];

fn cdrom_id_str() -> &'static str {
    let raw = unsafe { &*(&raw const CdromId) };
    let len = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    core::str::from_utf8(&raw[..len]).unwrap_or("")
}

fn id_in(id: &str, list: &[&str]) -> bool {
    list.contains(&id)
}

pub fn apply_hacks_cdrom() {
    let id = cdrom_id_str();
    let cfg = unsafe { &mut *(&raw mut Config) };
    cfg.hacks = ConfigHacks::default();

    // Driver (US) copies 16x10 pixels of the picture being drawn aside every
    // frame and reads them back. Waiting for that stalls the city drive for
    // about 7 ms a frame; the game gets the previous frame's pixels instead.
    crate::gpu::STALE_SMALL_READS.store(id == "SLUS00842", core::sync::atomic::Ordering::Relaxed);

    cfg.hacks.cdr_read_timing = u8::from(id_in(id, CDR_READ_HACK_DB));
    cfg.hacks.gpu_slow_list_walking = u8::from(id_in(id, GPU_SLOW_LLIST_DB));
    cfg.hacks.gpu_centering = u8::from(id_in(id, GPU_CENTERING_HACK_DB));
    cfg.hacks.dualshock_init_analog = u8::from(id_in(id, DUALSHOCK_INIT_ANALOG_HACK_DB));
    cfg.hacks.fractional_framerate = u8::from(id_in(id, FRACTIONAL_FRAMERATE_HACK_DB));
    cfg.hacks.f1 = u8::from(id_in(id, F1_HACK_DB));
    cfg.hacks.alt_flip = u8::from(id_in(id, ALT_FLIP_DB));
    cfg.hacks.drc_no_thread = u8::from(id_in(id, DRC_NO_THREAD_DB));
    cfg.hacks.needs_interlace = u8::from(id_in(id, NEEDS_INTERLACE_DB));

    if cfg.hacks.dualshock_init_analog != 0 {
        for i in 0..8u32 {
            unsafe { padToggleAnalog(i) };
        }
    }

    if id_in(id, MEMORYCARD_HACK_DB) {
        cfg.Mcd2[0] = 0;
        unsafe { (*(&raw mut McdDisable))[1] = 1 };
    }

    if id_in(id, KEEP_STALLS_DB) {
        cfg.DisableStalls = 0;
    }

    cfg.cycle_multiplier_override = 0;
    for &(mult, ids) in CYCLE_MULTIPLIER_OVERRIDES {
        if id_in(id, ids) {
            cfg.cycle_multiplier_override = mult;
            break;
        }
    }

    cfg.gpu_timing_override = 0;
    for &(cycles, ids) in GPU_TIMING_HACK_DB {
        if id_in(id, ids) {
            cfg.gpu_timing_override = cycles;
            break;
        }
    }
}
