/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Async SD-card access through the Audio BFF.

use embassy_rp::gpio::Output;
use embassy_rp::peripherals::PIO1;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::mutex::Mutex;
use embassy_time::{Instant, Timer};
use embedded_io_async::{Read, Seek, SeekFrom};
use static_cell::StaticCell;
use supren_games::rng::{RandomGenerator, XorShift64};
use supren_protocol::messages::ErrorCode;
use task_runtime::periodic_task;
use task_runtime::task_handle::TaskHandle;

use crate::boards::get_cached_global_settings;
use crate::driver::pio_i2s::PioI2sRing;
use crate::driver::sd_init::{SdBus, SdCard, init_sd_card, log_sd_error};
use crate::tasks::file_ops::{
    FILE_NAME_MAX_LEN, FileEntryData, FileOpReply, FileOpRequest, FILE_OP_QUEUE, FILE_OP_REPLY,
    MUSIC_LIST_QUEUE, MUSIC_LIST_REPLY,
};
use crate::tasks::playback::{NOW_PLAYING, NowPlaying, PLAYBACK_CONTROL, PlaybackCommand};
use supren_protocol::file_ops::{FILE_LIST_PAGE_MAX, FILE_PATH_MAX_LEN};

type FatFsStorage = block_device_adapters::StreamSlice<block_device_adapters::BufStream<SdCard, 512>>;
type FatFs =
    embedded_fatfs::FileSystem<FatFsStorage, embedded_fatfs::DefaultTimeProvider, embedded_fatfs::LossyOemCpConverter>;

static FILESYSTEM: StaticCell<FatFs> = StaticCell::new();

/// Guards every touch of `fs` (the shared `&'static FatFs`). `file_op_loop`
/// (USB/Music-list directory operations) and the playback loop (opening and
/// reading track files) run as two independently-polled futures joined
/// together — without this, their `.await` points can interleave, meaning
/// two logically separate SD command sequences can end up interleaved on
/// the wire. SD-over-SPI is a strict command/response protocol: one command
/// must fully complete, including its response/data phase, before the next
/// begins. `embedded_fatfs`/`sdspi` assume a single sequential caller, not
/// two concurrent streams — interleaving them is a real way to corrupt
/// communication with the card and wedge it, not just a theoretical
/// concern. Held only around each individual logical SD operation (a
/// directory listing, opening a file, one chunk read — never a whole
/// track), so a Music-list-while-playing request only waits for the
/// current chunk to finish, not the whole song.
static SD_ACCESS: Mutex<CriticalSectionRawMutex, ()> = Mutex::new(());

// Smaller/shallower than they need to be for steady-state throughput —
// deliberately, to bound how much audio can be buffered ahead of
// real-time. That lookahead is exactly what a track switch has to drain
// before it can take effect: at the old sizes (2048 frames * 3 deep),
// up to ~139ms of already-decoded audio could be queued ahead, and
// measurement showed that dominating total switch latency (~100ms of a
// ~140ms switch) — the new track's own startup was always fast (<1ms).
// Smaller values trade some margin against SD-read hiccups (less
// buffered ahead to absorb a slow read) for much faster response to a
// skip/track-change. `I2S_RING_WORDS` (the real-time DMA ring, not a
// lookahead buffer) is untouched — that's underrun margin, not latency.
const AUDIO_BUFFER_FRAMES: usize = 256;
const I2S_RING_WORDS: usize = 512;

#[repr(C, align(8192))]
struct I2sRing([u32; I2S_RING_WORDS]);

static mut I2S_RING: I2sRing = I2sRing([0; I2S_RING_WORDS]);

struct AudioChunk {
    frames: usize,
    data: [u32; AUDIO_BUFFER_FRAMES],
}

impl AudioChunk {
    const fn end() -> Self {
        Self {
            frames: 0,
            data: [0; AUDIO_BUFFER_FRAMES],
        }
    }
}

static AUDIO_QUEUE: Channel<CriticalSectionRawMutex, AudioChunk, 1> = Channel::new();

/// Initialize SD and mount FAT filesystem without blocking core 0.
#[embassy_executor::task]
pub async fn audio_task(
    handle: &'static TaskHandle,
    spi: Option<SdBus>,
    cs: Option<Output<'static>>,
) {
    Timer::after_secs(3).await;
    let (Some(spi), Some(cs)) = (spi, cs) else {
        return serve_file_op_errors_forever(handle).await;
    };

    defmt::info!("Audio BFF task started");
    let Ok((card, _size)) = init_sd_card(spi, cs).await else {
        return serve_file_op_errors_forever(handle).await;
    };

    let storage = block_device_adapters::BufStream::<_, 512>::new(card);
    let mbr = match embedded_partitions::mbr::Mbr::new(storage).await {
        Ok(mbr) => mbr,
        Err(error) => {
            match error {
                embedded_partitions::mbr::Error::InvalidBootSignature { found } => {
                    defmt::error!(
                        "Audio BFF MBR signature invalid: {:02x} {:02x}",
                        found[0],
                        found[1]
                    );
                }
                embedded_partitions::mbr::Error::DiskTooSmall => {
                    defmt::error!("Audio BFF MBR disk too small");
                }
                embedded_partitions::mbr::Error::Io(block_device_adapters::BufStreamError::Io(
                    error,
                )) => {
                    log_sd_error(error);
                }
                _ => defmt::error!("Audio BFF MBR parse failed"),
            }
            return serve_file_op_errors_forever(handle).await;
        }
    };
    let Some((partition_index, _)) = mbr.iter_used().find(|(_, partition)| partition.is_fat())
    else {
        defmt::error!("Audio BFF no FAT partition found");
        return serve_file_op_errors_forever(handle).await;
    };
    let storage = match mbr.into_partition(partition_index).await {
        Ok(storage) => storage,
        Err(_) => {
            defmt::error!("Audio BFF FAT partition open failed");
            return serve_file_op_errors_forever(handle).await;
        }
    };
    let filesystem =
        match embedded_fatfs::FileSystem::new(storage, embedded_fatfs::FsOptions::new()).await {
            Ok(filesystem) => filesystem,
            Err(error) => {
                let _ = error;
                defmt::error!("Audio BFF FAT mount failed");
                return serve_file_op_errors_forever(handle).await;
            }
        };

    let fs: &'static FatFs = FILESYSTEM.init(filesystem);

    // `file_op_loop` and `playback_driver_loop` start immediately — USB and
    // the on-device Music page's directory listing must be servable right
    // away, not only once STARTUP.WAV finishes (playback_driver_loop plays
    // it as its own first "track", below).
    embassy_futures::join::join(file_op_loop(fs, handle), playback_driver_loop(fs, handle)).await;
}

async fn file_op_loop(fs: &'static FatFs, handle: &'static TaskHandle) {
    use embassy_futures::select::{Either, select};
    loop {
        match select(FILE_OP_QUEUE.receive(), MUSIC_LIST_QUEUE.receive()).await {
            Either::First(request) => {
                let reply = {
                    let _guard = SD_ACCESS.lock().await;
                    handle_file_op(fs, request).await
                };
                FILE_OP_REPLY.signal(reply);
            }
            Either::Second(()) => {
                let reply = {
                    let _guard = SD_ACCESS.lock().await;
                    handle_list(fs, b"MUSIC", 0).await
                };
                MUSIC_LIST_REPLY.signal(reply);
            }
        }
        handle.update_stats();
    }
}

/// Drives the music player: waits for a `PlaybackCommand`, opens/streams
/// tracks, and reacts to the next command once the current one settles —
/// merged into one function (rather than a separate per-command dispatcher
/// plus a separate `run_track`/`handle_play` layer) specifically to keep
/// the async call chain shallow. Every level of `async fn` nesting adds a
/// real stack frame during the synchronous portion of a poll (until the
/// next `.await` suspends it), on top of `stream_wav`'s own ~12KB of local
/// buffers, on the one stack this whole executor shares with every ISR —
/// fewer levels here is a real, if hard to measure precisely without
/// on-device tooling, margin improvement.
///
/// A command found mid-stream (via `stream_wav`'s `try_take()` checkpoint)
/// is `PlayOutcome::Interrupted` with the command already consumed — it's
/// dispatched immediately in the next loop iteration rather than going back
/// to `PLAYBACK_CONTROL.wait()`, so nothing is ever lost or read twice.
async fn playback_driver_loop(fs: &'static FatFs, handle: &'static TaskHandle) {
    let mut shuffle = false;

    // Play STARTUP.WAV as this loop's own first "track," through the exact
    // same path/interrupt machinery as any user-selected one — the only
    // place that ever drives `stream_wav`, so a user selecting a real song
    // while STARTUP.WAV is still playing cleanly interrupts it via the
    // normal `PLAYBACK_CONTROL` checkpoint instead of two independent
    // streams racing to feed `AUDIO_QUEUE` at once.
    let mut startup_path = [0u8; FILE_PATH_MAX_LEN];
    let startup_name = b"STARTUP.WAV";
    startup_path[..startup_name.len()].copy_from_slice(startup_name);
    let mut command = PlaybackCommand::Play {
        path: startup_path,
        path_len: startup_name.len(),
        shuffle: false,
    };

    loop {
        let (mut path_buf, mut path_len) = match command {
            PlaybackCommand::Stop => {
                NOW_PLAYING.signal(NowPlaying::stopped(shuffle));
                command = PLAYBACK_CONTROL.wait().await;
                continue;
            }
            PlaybackCommand::SetShuffle(s) => {
                shuffle = s;
                NOW_PLAYING.signal(NowPlaying::stopped(shuffle));
                command = PLAYBACK_CONTROL.wait().await;
                continue;
            }
            PlaybackCommand::ShuffleNext => {
                shuffle = true;
                match pick_random_music_track(fs).await {
                    Some(picked) => picked,
                    None => {
                        NOW_PLAYING.signal(NowPlaying::stopped(shuffle));
                        command = PLAYBACK_CONTROL.wait().await;
                        continue;
                    }
                }
            }
            PlaybackCommand::Play {
                path,
                path_len,
                shuffle: s,
            } => {
                shuffle = s;
                (path, path_len)
            }
        };

        // Plays `path_buf[..path_len]`, and — while `shuffle` stays true —
        // every track after it that ends naturally, until something
        // interrupts the stream or playback genuinely stops.
        command = loop {
            let Ok(path_str) = core::str::from_utf8(&path_buf[..path_len]) else {
                NOW_PLAYING.signal(NowPlaying::stopped(shuffle));
                break PLAYBACK_CONTROL.wait().await;
            };
            // `path_buf` is the full "MUSIC/name.wav" path; `NowPlaying`
            // holds just the bare name so it can be name-matched against
            // `UiRenderer`'s track list (which never sees the "MUSIC/"
            // prefix at all).
            let bare_name = match path_buf[..path_len].iter().rposition(|&b| b == b'/') {
                Some(slash) => &path_buf[slash + 1..path_len],
                None => &path_buf[..path_len],
            };
            NOW_PLAYING.signal(NowPlaying::playing(bare_name, shuffle));

            // TEMP timing instrumentation for track-switch latency. Remove
            // once we've identified the dominant cost and (if warranted)
            // trimmed it.
            let switch_start = Instant::now();
            defmt::info!(
                "Audio BFF file open starting at {}us (absolute)",
                switch_start.as_micros()
            );
            let open_result = {
                let _guard = SD_ACCESS.lock().await;
                fs.root_dir().open_file(path_str).await
            };
            defmt::info!(
                "Audio BFF file open took {}us",
                switch_start.elapsed().as_micros()
            );
            let outcome = match open_result {
                Ok(mut file) => {
                    defmt::info!("Audio BFF file found");
                    let outcome = stream_wav(&mut file, &mut shuffle, handle, switch_start).await;
                    match &outcome {
                        PlayOutcome::Done => defmt::info!("Audio BFF WAV playback complete"),
                        PlayOutcome::Failed => defmt::warn!("Audio BFF WAV playback failed"),
                        PlayOutcome::Interrupted(_) => {
                            defmt::info!("Audio BFF WAV playback interrupted")
                        }
                    }
                    outcome
                }
                Err(error) => {
                    let _ = error;
                    defmt::warn!("Audio BFF file missing");
                    // TEMP diagnostic (no probe available): flash the LED
                    // purple so this is visible without defmt. Remove once
                    // playback reliability is confirmed.
                    crate::tasks::neopixel::LED_COLOR
                        .signal(crate::driver::smart_led::LedColor::Purple);
                    crate::tasks::neopixel::LED_BRIGHTNESS.signal(128);
                    PlayOutcome::Failed
                }
            };
            // Always exactly one end-of-stream sentinel per track, however
            // it stopped — audio_playback_task relies on this and needs no
            // awareness of why a track ended.
            AUDIO_QUEUE.send(AudioChunk::end()).await;

            match outcome {
                PlayOutcome::Done if shuffle => match pick_random_music_track(fs).await {
                    Some((next_path, next_len)) => {
                        path_buf = next_path;
                        path_len = next_len;
                    }
                    None => {
                        NOW_PLAYING.signal(NowPlaying::stopped(shuffle));
                        break PLAYBACK_CONTROL.wait().await;
                    }
                },
                PlayOutcome::Done | PlayOutcome::Failed => {
                    NOW_PLAYING.signal(NowPlaying::stopped(shuffle));
                    break PLAYBACK_CONTROL.wait().await;
                }
                PlayOutcome::Interrupted(next_command) => break next_command,
            }
        };
    }
}
fn path_buf(s: &str) -> ([u8; FILE_PATH_MAX_LEN], usize) {
    let mut buf = [0u8; FILE_PATH_MAX_LEN];
    let len = s.len().min(FILE_PATH_MAX_LEN);
    buf[..len].copy_from_slice(&s.as_bytes()[..len]);
    (buf, len)
}

/// Lists `/MUSIC` in a single pass and picks one `.wav`/`.WAV` file
/// uniformly at random via reservoir sampling — no need to know the file
/// count upfront, no unbounded buffer to hold every name.
async fn pick_random_music_track(fs: &'static FatFs) -> Option<([u8; FILE_PATH_MAX_LEN], usize)> {
    let _guard = SD_ACCESS.lock().await;
    let dir = fs.root_dir().open_dir("MUSIC").await.ok()?;
    let mut iter = dir.iter();
    let mut rng = XorShift64::new(Instant::now().as_micros());
    let mut count: usize = 0;
    let mut chosen: Option<([u8; FILE_NAME_MAX_LEN], usize)> = None;

    while let Some(entry) = iter.next().await {
        let Ok(entry) = entry else { continue };
        if entry.is_dir() {
            continue;
        }
        let mut name = [0u8; FILE_NAME_MAX_LEN];
        let name_len = entry_name_into(&entry, &mut name);
        if name_len < 4 || !name[name_len - 4..name_len].eq_ignore_ascii_case(b".wav") {
            continue;
        }
        count += 1;
        if rng.bounded(count) == 0 {
            chosen = Some((name, name_len));
        }
    }

    let (name, name_len) = chosen?;
    let mut path = [0u8; FILE_PATH_MAX_LEN];
    let prefix = b"MUSIC/";
    path[..prefix.len()].copy_from_slice(prefix);
    path[prefix.len()..prefix.len() + name_len].copy_from_slice(&name[..name_len]);
    Some((path, prefix.len() + name_len))
}

/// Reached when the SD card never mounted (missing hardware or a real
/// failure logged above). Any USB file request or Music-list request must
/// still get an `Err` reply — otherwise, once the protocol is wired up,
/// `dispatch_request`/`display_task` would `await` a `Signal` nobody will
/// ever post to and hang forever.
async fn serve_file_op_errors_forever(handle: &'static TaskHandle) {
    use embassy_futures::select::{Either, select};
    loop {
        match select(FILE_OP_QUEUE.receive(), MUSIC_LIST_QUEUE.receive()).await {
            Either::First(_) => FILE_OP_REPLY.signal(FileOpReply::Err(ErrorCode::StorageFailed)),
            Either::Second(_) => {
                MUSIC_LIST_REPLY.signal(FileOpReply::Err(ErrorCode::StorageFailed))
            }
        }
        handle.update_stats();
        Timer::after_secs(1).await;
    }
}

/// Same fallback as `audio_task`'s own SD-mount-failure path, spawned
/// standalone by boot modes (mass storage) that never spawn `audio_task` at
/// all — the SD card's FAT layer isn't mounted in those modes, so any
/// FileList/Delete/Mkdir/Rename that arrives over the CDC channel must fail
/// fast instead of hanging `dispatch_request` (and with it the whole USB
/// task, including any request that would otherwise follow) on a reply
/// nobody will ever send.
#[embassy_executor::task]
pub async fn file_op_stub_task(handle: &'static TaskHandle) {
    serve_file_op_errors_forever(handle).await;
}

/// Why `handle_play`/`stream_wav` stopped: the file finished or failed
/// normally, or a new `PlaybackCommand` interrupted it mid-stream (found via
/// `stream_wav`'s `PLAYBACK_CONTROL.try_take()` checkpoint) — carried along
/// so the caller can dispatch it immediately instead of losing it.
enum PlayOutcome {
    Done,
    Failed,
    Interrupted(PlaybackCommand),
}

async fn handle_file_op(fs: &'static FatFs, req: FileOpRequest) -> FileOpReply {
    match req {
        FileOpRequest::List {
            path,
            path_len,
            start_index,
        } => handle_list(fs, &path[..path_len], start_index).await,
        FileOpRequest::Delete { path, path_len } => handle_delete(fs, &path[..path_len]).await,
        FileOpRequest::Mkdir { path, path_len } => handle_mkdir(fs, &path[..path_len]).await,
        FileOpRequest::Rename {
            old_path,
            old_path_len,
            new_path,
            new_path_len,
        } => handle_rename(fs, &old_path[..old_path_len], &new_path[..new_path_len]).await,
    }
}

async fn handle_mkdir(fs: &'static FatFs, path: &[u8]) -> FileOpReply {
    let Ok(path_str) = core::str::from_utf8(path) else {
        return FileOpReply::Err(ErrorCode::PathTooLong);
    };
    match fs.root_dir().create_dir(path_str).await {
        Ok(_) => FileOpReply::Ok,
        Err(embedded_fatfs::Error::NotEnoughSpace) => FileOpReply::Err(ErrorCode::DiskFull),
        Err(embedded_fatfs::Error::InvalidFileNameLength)
        | Err(embedded_fatfs::Error::UnsupportedFileNameCharacter) => {
            FileOpReply::Err(ErrorCode::PathTooLong)
        }
        Err(_) => FileOpReply::Err(ErrorCode::StorageFailed),
    }
}

async fn handle_list(fs: &'static FatFs, path: &[u8], start_index: u16) -> FileOpReply {
    let Ok(path) = core::str::from_utf8(path) else {
        return FileOpReply::Err(ErrorCode::PathTooLong);
    };
    let dir = if path.is_empty() {
        fs.root_dir()
    } else {
        match fs.root_dir().open_dir(path).await {
            Ok(dir) => dir,
            Err(embedded_fatfs::Error::NotFound) => {
                return FileOpReply::Err(ErrorCode::FileNotFound);
            }
            Err(_) => return FileOpReply::Err(ErrorCode::StorageFailed),
        }
    };

    let mut iter = dir.iter();
    let mut index: u16 = 0;
    let mut entries: heapless::Vec<FileEntryData, FILE_LIST_PAGE_MAX> = heapless::Vec::new();
    let mut has_more = false;

    while let Some(entry) = iter.next().await {
        let Ok(entry) = entry else {
            return FileOpReply::Err(ErrorCode::StorageFailed);
        };
        // "." and "..": same skip `Dir::is_empty` applies internally.
        let short_name = entry.short_file_name_as_bytes();
        if short_name == b"." || short_name == b".." {
            continue;
        }
        if index < start_index {
            index += 1;
            continue;
        }
        if entries.len() == FILE_LIST_PAGE_MAX {
            has_more = true;
            break;
        }

        let mut name = [0u8; FILE_NAME_MAX_LEN];
        let name_len = entry_name_into(&entry, &mut name);
        let _ = entries.push(FileEntryData {
            index,
            is_dir: entry.is_dir(),
            size: entry.len() as u32,
            name,
            name_len,
        });
        index += 1;
    }

    FileOpReply::List {
        entries,
        has_more,
        next_start_index: index,
    }
}

/// Builds a UTF-8 name from a directory entry's long file name (UCS-2),
/// falling back to the short 8.3 name when no LFN is present — both
/// alloc-free, since this crate is built `features = ["lfn"]` without
/// `alloc`, so the convenient `DirEntry::file_name() -> String` helper is
/// unavailable here.
fn entry_name_into<IO, TP, OCC>(
    entry: &embedded_fatfs::DirEntry<'_, IO, TP, OCC>,
    out: &mut [u8; FILE_NAME_MAX_LEN],
) -> usize
where
    IO: embedded_fatfs::ReadWriteSeek,
    OCC: embedded_fatfs::OemCpConverter,
{
    if let Some(ucs2) = entry.long_file_name_as_ucs2_units() {
        let mut len = 0;
        for ch in char::decode_utf16(ucs2.iter().copied()) {
            let ch = ch.unwrap_or('\u{FFFD}');
            let mut ch_buf = [0u8; 4];
            let s = ch.encode_utf8(&mut ch_buf);
            if len + s.len() > out.len() {
                break;
            }
            out[len..len + s.len()].copy_from_slice(s.as_bytes());
            len += s.len();
        }
        return len;
    }
    let short = entry.short_file_name_as_bytes();
    let len = short.len().min(out.len());
    out[..len].copy_from_slice(&short[..len]);
    len
}

async fn handle_delete(fs: &'static FatFs, path: &[u8]) -> FileOpReply {
    let Ok(path_str) = core::str::from_utf8(path) else {
        return FileOpReply::Err(ErrorCode::PathTooLong);
    };
    match fs.root_dir().remove(path_str).await {
        Ok(()) => FileOpReply::Ok,
        Err(embedded_fatfs::Error::NotFound) => FileOpReply::Err(ErrorCode::FileNotFound),
        Err(embedded_fatfs::Error::DirectoryIsNotEmpty) => {
            FileOpReply::Err(ErrorCode::DirectoryNotEmpty)
        }
        Err(_) => FileOpReply::Err(ErrorCode::StorageFailed),
    }
}

/// The other rename hazard, renaming the file currently open for
/// *playback*, is guarded separately in `stream_wav`'s interleave check
/// (this function has no access to `playing_path`, and doesn't need it:
/// requests reaching this function via the idle loop can't be racing a
/// playback that isn't running).
async fn handle_rename(fs: &'static FatFs, old_path: &[u8], new_path: &[u8]) -> FileOpReply {
    let (Ok(old_path_str), Ok(new_path_str)) = (
        core::str::from_utf8(old_path),
        core::str::from_utf8(new_path),
    ) else {
        return FileOpReply::Err(ErrorCode::PathTooLong);
    };
    let root = fs.root_dir();
    match root.rename(old_path_str, &root, new_path_str).await {
        Ok(()) => FileOpReply::Ok,
        Err(embedded_fatfs::Error::NotFound) => FileOpReply::Err(ErrorCode::FileNotFound),
        Err(embedded_fatfs::Error::AlreadyExists) => FileOpReply::Err(ErrorCode::AlreadyExists),
        Err(embedded_fatfs::Error::InvalidFileNameLength)
        | Err(embedded_fatfs::Error::UnsupportedFileNameCharacter) => {
            FileOpReply::Err(ErrorCode::PathTooLong)
        }
        Err(_) => FileOpReply::Err(ErrorCode::StorageFailed),
    }
}

#[embassy_executor::task]
pub async fn audio_playback_task(
    handle: &'static TaskHandle,
    mut i2s: Option<PioI2sRing<'static, PIO1, 0>>,
) {
    let Some(mut i2s) = i2s.take() else {
        loop {
            handle.update_stats();
            Timer::after_secs(1).await;
        }
    };

    let ring_base = unsafe { core::ptr::addr_of!(I2S_RING.0) as usize };

    // One `periodic_task!` run per WAV stream — its `break` (on the
    // end-of-stream sentinel) only exits that one loop, so this outer loop
    // resets state and goes back to waiting for the next stream instead of
    // falling off the end of the task after the first track. Without it,
    // `audio_playback_task` would permanently stop consuming `AUDIO_QUEUE`
    // after one WAV, and every later `AUDIO_QUEUE.send()` elsewhere would
    // block forever the moment the (3-deep) queue fills up.
    // How long the producer (`playback_driver_loop`) may go quiet, once a
    // stream is already under way, before this task gives up on it rather
    // than letting the DMA free-wheel. The DMA has no idea the producer
    // stalled — it just keeps consuming from the ring on the I2S clock
    // regardless. If nothing refills `write_position` for long enough, the
    // DMA's own `read_position` eventually laps it, and the `used`/`free`
    // math below (which assumes read is always chasing write, never
    // ahead of it) misreads the ring as nearly full — permanently
    // refusing new data even once the producer recovers, since nothing
    // ever resets that misread state on its own. Bounded stalls (a chunk
    // taking a bit longer than usual, e.g. contending for the SD card
    // with a directory listing) are normal and expected; this is only for
    // a producer that's stopped entirely.
    const STALL_TICKS_LIMIT: u32 = 500;

    loop {
        let mut started = false;
        let mut write_position = 0usize;
        let mut pending: Option<AudioChunk> = None;
        let mut pending_offset = 0usize;
        let mut stall_ticks = 0u32;

        // `start()` fires once only half the ring is freshly written (a
        // buffering safety margin, see below) — the other half still
        // holds whatever the *previous* track left there. Steady playback
        // keeps the writer ahead of the DMA reader, but if a read stalls
        // even briefly right at the start of a new track (SD contention,
        // a slow read), the reader can catch up into that still-stale
        // half before this track has overwritten it, playing leftover
        // bytes from an earlier track as noise. Zeroing the whole ring
        // once per track, before filling it, means anywhere the reader
        // might race ahead of the writer is silence instead of garbage.
        // DMA is stopped here (previous iteration's `i2s.stop()`, or this
        // is the very first track), so this is safe against concurrent access.
        unsafe {
            core::ptr::write_bytes(
                core::ptr::addr_of_mut!(I2S_RING.0) as *mut u32,
                0,
                I2S_RING_WORDS,
            );
        }

        periodic_task!(handle = handle, interval_us = 1000, {
            if pending.is_none() {
                pending = AUDIO_QUEUE.try_receive().ok();
                pending_offset = 0;
                if pending.is_some() {
                    stall_ticks = 0;
                } else if started {
                    stall_ticks += 1;
                    if stall_ticks >= STALL_TICKS_LIMIT {
                        defmt::warn!("Audio I2S producer stalled, resetting ring");
                        // TEMP diagnostic (no probe available): flash the
                        // LED orange so this is visible without defmt.
                        // Remove once playback reliability is confirmed.
                        crate::tasks::neopixel::LED_COLOR
                            .signal(crate::driver::smart_led::LedColor::Orange);
                        crate::tasks::neopixel::LED_BRIGHTNESS.signal(128);
                        break;
                    }
                }
            }

            if let Some(chunk) = pending.as_ref() {
                if chunk.frames == 0 {
                    // TEMP timing instrumentation for track-switch latency.
                    defmt::info!(
                        "Audio BFF end sentinel reached at {}us (absolute)",
                        Instant::now().as_micros()
                    );
                    // Drain the tail before stopping — but the DMA's live
                    // read position keeps advancing continuously (ENDLESS
                    // mode) while this polls at a coarse 1ms interval
                    // (~88 words per poll at 44.1kHz stereo). Waiting for
                    // it to land on the *exact* `write_position` word can
                    // step right over that one value forever — the ring
                    // just keeps wrapping and replaying its last real
                    // content for however long it takes to get lucky,
                    // which is exactly the "last fraction of a second
                    // loops for a few seconds" glitch. "Close enough"
                    // (within one poll's worth of words) plus a hard cap
                    // is robust to that; `i2s.stop()` aborts unconditionally
                    // right after regardless of exactly where the DMA is.
                    if started {
                        const DRAIN_MARGIN: usize = 256;
                        const DRAIN_TIMEOUT_TICKS: u32 = 200;
                        let mut drain_ticks = 0u32;
                        loop {
                            let read_position = i2s.read_position(ring_base, I2S_RING_WORDS);
                            let remaining =
                                write_position.wrapping_sub(read_position) & (I2S_RING_WORDS - 1);
                            if remaining <= DRAIN_MARGIN {
                                break;
                            }
                            drain_ticks += 1;
                            if drain_ticks >= DRAIN_TIMEOUT_TICKS {
                                defmt::warn!("Audio I2S drain wait timed out, stopping anyway");
                                break;
                            }
                            handle.update_stats();
                            Timer::after_millis(1).await;
                        }
                        Timer::after_millis(2).await;
                    }
                    break;
                }
                // Before `start()`, the DMA channel is idle and its
                // read_addr register still holds whatever stale value was
                // left over from the *previous* track's abort — not
                // meaningful against this track's fresh `write_position`
                // baseline of 0. Treat unstarted as "nothing read yet"
                // instead of trusting that stale register, or the
                // wrapping-sub math below can misread the ring as full
                // before a single byte is written, so `write_position`
                // never reaches the half-ring mark that would call
                // `start()` at all — silently wedging playback with no
                // stall ever detected (`started` never flips true).
                let read_position = if started {
                    i2s.read_position(ring_base, I2S_RING_WORDS)
                } else {
                    0
                };
                let used = write_position.wrapping_sub(read_position) & (I2S_RING_WORDS - 1);
                let free = I2S_RING_WORDS - used - 1;
                let remaining = chunk.frames - pending_offset;
                if free > 0 && (free >= remaining || free >= 256) {
                    let count = core::cmp::min(free, remaining);
                    unsafe {
                        let ring = core::slice::from_raw_parts_mut(
                            core::ptr::addr_of_mut!(I2S_RING.0) as *mut u32,
                            I2S_RING_WORDS,
                        );
                        for index in 0..count {
                            ring[(write_position + index) & (I2S_RING_WORDS - 1)] =
                                chunk.data[pending_offset + index];
                        }
                    }
                    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
                    write_position = (write_position + count) & (I2S_RING_WORDS - 1);
                    pending_offset += count;
                    if !started && write_position >= I2S_RING_WORDS / 2 {
                        unsafe {
                            i2s.start(
                                core::ptr::addr_of!(I2S_RING.0) as *const u32,
                                I2S_RING_WORDS,
                            );
                        }
                        started = true;
                        // TEMP timing instrumentation for track-switch
                        // latency.
                        defmt::info!(
                            "Audio BFF i2s started at {}us (absolute)",
                            Instant::now().as_micros()
                        );
                    }
                }
                if pending_offset == chunk.frames {
                    pending = None;
                }
            }
        });

        if started {
            i2s.stop();
            // TEMP timing instrumentation for track-switch latency.
            defmt::info!(
                "Audio BFF old track stopped at {}us (absolute)",
                Instant::now().as_micros()
            );
        }
    }
}

async fn stream_wav<IO, TP, OCC>(
    file: &mut embedded_fatfs::File<'_, IO, TP, OCC>,
    shuffle: &mut bool,
    handle: &'static TaskHandle,
    switch_start: Instant,
) -> PlayOutcome
where
    IO: embedded_fatfs::ReadWriteSeek,
    TP: embedded_fatfs::TimeProvider,
    OCC: embedded_fatfs::OemCpConverter,
{
    // Held through header parsing (several sequential reads/seeks that
    // together make up one logical "open and validate this file" step),
    // then dropped before the per-chunk loop below, which re-acquires it
    // around just the one SD read each iteration — see `SD_ACCESS`'s doc
    // comment for why this can never be skipped while `file` is touched.
    let mut guard = Some(SD_ACCESS.lock().await);

    let mut riff = [0u8; 12];
    let read_len = match file.read(&mut riff).await {
        Ok(read_len) => read_len,
        Err(_) => {
            defmt::error!("Audio BFF WAV header read failed");
            return PlayOutcome::Failed;
        }
    };
    if read_len != riff.len() {
        defmt::error!("Audio BFF WAV header short: {} bytes", read_len);
        return PlayOutcome::Failed;
    }
    if &riff[0..4] != b"RIFF" || &riff[8..12] != b"WAVE" {
        defmt::error!("Audio BFF WAV header is not RIFF/WAVE");
        return PlayOutcome::Failed;
    }

    let mut format = 0;
    let mut channels = 0;
    let mut sample_rate = 0;
    let mut bits = 0;
    let mut data_remaining = loop {
        let mut chunk = [0u8; 8];
        if file.read(&mut chunk).await.ok() != Some(chunk.len()) {
            defmt::error!("Audio BFF WAV chunk header read failed");
            return PlayOutcome::Failed;
        }
        let chunk_size = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as u64;
        if &chunk[0..4] == b"fmt " {
            if chunk_size < 16 {
                defmt::error!("Audio BFF WAV fmt chunk too short");
                return PlayOutcome::Failed;
            }
            let mut fmt = [0u8; 16];
            if file.read(&mut fmt).await.ok() != Some(fmt.len()) {
                defmt::error!("Audio BFF WAV fmt chunk read failed");
                return PlayOutcome::Failed;
            }
            format = u16::from_le_bytes([fmt[0], fmt[1]]);
            channels = u16::from_le_bytes([fmt[2], fmt[3]]);
            sample_rate = u32::from_le_bytes([fmt[4], fmt[5], fmt[6], fmt[7]]);
            bits = u16::from_le_bytes([fmt[14], fmt[15]]);
            if chunk_size > 16
                && file
                    .seek(SeekFrom::Current((chunk_size - 16) as i64))
                    .await
                    .is_err()
            {
                defmt::error!("Audio BFF WAV fmt chunk skip failed");
                return PlayOutcome::Failed;
            }
        } else if &chunk[0..4] == b"data" {
            break chunk_size;
        } else if file
            .seek(SeekFrom::Current(chunk_size as i64))
            .await
            .is_err()
        {
            defmt::error!("Audio BFF WAV chunk skip failed");
            return PlayOutcome::Failed;
        }
        if chunk_size & 1 != 0 && file.seek(SeekFrom::Current(1)).await.is_err() {
            defmt::error!("Audio BFF WAV padding skip failed");
            return PlayOutcome::Failed;
        }
    };
    if format == 0 {
        defmt::error!("Audio BFF WAV fmt chunk missing");
        return PlayOutcome::Failed;
    }
    if format != 1 || !(channels == 1 || channels == 2) || sample_rate != 44_100 || bits != 16 {
        defmt::error!(
            "Audio BFF WAV format rejected: fmt={} channels={} rate={} bits={}",
            format,
            channels,
            sample_rate,
            bits
        );
        return PlayOutcome::Failed;
    }

    // Header parsing is done — release the lock between chunks instead of
    // holding it for the whole track, so a Music-list request or USB file
    // op only ever waits for the current chunk's read, not the full song.
    drop(guard.take());
    // TEMP timing instrumentation — remove alongside the other switch_start
    // logging once the dominant cost is identified.
    defmt::info!(
        "Audio BFF header parsed, {}us since switch start",
        switch_start.elapsed().as_micros()
    );

    let mut input = [0u8; 4096];
    let bytes_per_frame = channels as usize * 2;
    loop {
        let mut chunk = AudioChunk {
            frames: 0,
            data: [0; AUDIO_BUFFER_FRAMES],
        };
        chunk.frames = {
            let _guard = SD_ACCESS.lock().await;
            match fill_audio_buffer(
                file,
                &mut input,
                &mut chunk.data,
                bytes_per_frame,
                get_cached_global_settings().volume,
                &mut data_remaining,
            )
            .await
            {
                Ok(frames) => frames,
                Err(()) => return PlayOutcome::Failed,
            }
        };
        if chunk.frames == 0 {
            return PlayOutcome::Done;
        }

        // Non-blocking checkpoint, never a cancellation: the SD read above
        // always runs to completion first. `SetShuffle` is absorbed here
        // (mutate the flag, keep streaming this chunk); anything else hands
        // control back to the caller with the command already consumed.
        loop {
            match PLAYBACK_CONTROL.try_take() {
                None => break,
                Some(PlaybackCommand::SetShuffle(s)) => *shuffle = s,
                Some(other) => {
                    defmt::info!(
                        "Audio BFF interrupt noticed at {}us (absolute)",
                        Instant::now().as_micros()
                    );
                    return PlayOutcome::Interrupted(other);
                }
            }
        }

        AUDIO_QUEUE.send(chunk).await;
        handle.update_stats();
    }
}

async fn fill_audio_buffer<IO, TP, OCC>(
    file: &mut embedded_fatfs::File<'_, IO, TP, OCC>,
    input: &mut [u8; 4096],
    output: &mut [u32; AUDIO_BUFFER_FRAMES],
    bytes_per_frame: usize,
    volume: u8,
    data_remaining: &mut u64,
) -> Result<usize, ()>
where
    IO: embedded_fatfs::ReadWriteSeek,
    TP: embedded_fatfs::TimeProvider,
    OCC: embedded_fatfs::OemCpConverter,
{
    if *data_remaining == 0 {
        return Ok(0);
    }
    let read_size = core::cmp::min(
        core::cmp::min(input.len(), output.len() * bytes_per_frame),
        *data_remaining as usize,
    );
    let bytes = file.read(&mut input[..read_size]).await.map_err(|_| ())?;
    if bytes == 0 || bytes % bytes_per_frame != 0 {
        defmt::error!("Audio BFF WAV data has incomplete frame");
        return Err(());
    }
    *data_remaining -= bytes as u64;
    let frames = bytes / bytes_per_frame;
    for (frame, sample) in output.iter_mut().enumerate().take(frames) {
        let offset = frame * bytes_per_frame;
        let left = scale_sample(
            u16::from_le_bytes([input[offset], input[offset + 1]]),
            volume,
        );
        let right = if bytes_per_frame == 4 {
            scale_sample(
                u16::from_le_bytes([input[offset + 2], input[offset + 3]]),
                volume,
            )
        } else {
            left
        };
        *sample = (u32::from(left) << 16) | u32::from(right);
    }
    Ok(frames)
}

fn scale_sample(sample: u16, volume: u8) -> u16 {
    let sample = i16::from_le_bytes(sample.to_le_bytes()) as i32;
    (sample * volume.min(100) as i32 / 100) as i16 as u16
}
