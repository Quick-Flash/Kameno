/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Async SD-card access through the Audio BFF.

use embassy_rp::gpio::Output;
use embassy_rp::peripherals::{PIO0, PIO1};
use embassy_rp::pio_programs::spi::Spi as PioSpi;
use embassy_rp::spi::Async;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Delay, Timer};
use embedded_hal_bus::spi::ExclusiveDevice;
use embedded_io_async::{Read, Seek, SeekFrom};
use task_runtime::task_handle::TaskHandle;
use task_runtime::{event_task, periodic_task};

use crate::boards::get_cached_global_settings;
use crate::driver::pio_i2s::PioI2sRing;

pub type AudioSpi = PioSpi<'static, PIO0, 2, Async>;
type SdBus = AudioSpi;
type SdDevice = ExclusiveDevice<SdBus, Output<'static>, Delay>;
type SdCard = sdspi::SdSpi<SdDevice, Delay, aligned::A4>;

const AUDIO_BUFFER_FRAMES: usize = 2048;
const I2S_RING_WORDS: usize = 2048;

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

static AUDIO_QUEUE: Channel<CriticalSectionRawMutex, AudioChunk, 3> = Channel::new();

/// Initialize SD and mount FAT filesystem without blocking core 0.
#[embassy_executor::task]
pub async fn audio_task(
    handle: &'static TaskHandle,
    spi: Option<SdBus>,
    cs: Option<Output<'static>>,
) {
    Timer::after_secs(3).await;
    let (Some(mut spi), Some(mut cs)) = (spi, cs) else {
        loop {
            handle.update_stats();
            Timer::after_secs(1).await;
        }
    };

    defmt::info!("Audio BFF task started");
    defmt::info!("Audio BFF initializing SD");
    if sdspi::sd_init(&mut spi, &mut cs).await.is_err() {
        defmt::error!("Audio BFF SD startup clocks failed");
        return;
    }
    let device = match ExclusiveDevice::new(spi, cs, Delay) {
        Ok(device) => device,
        Err(_) => {
            defmt::error!("Audio BFF SD CS setup failed");
            return;
        }
    };
    let mut card = SdCard::new(device, Delay);
    defmt::info!("Audio BFF probing SD card");
    if let Err(error) = card.init().await {
        log_sd_error(error);
        return;
    }
    let size = match card.size().await {
        Ok(size) => size,
        Err(error) => {
            let _ = error;
            defmt::error!("Audio BFF SD size failed");
            return;
        }
    };
    defmt::info!("Audio BFF SD card ready: {} bytes", size);
    card.spi().bus_mut().set_frequency(18_000_000);
    defmt::info!("Audio BFF SD speed set to 18 MHz");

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
            return;
        }
    };
    let Some((partition_index, _)) = mbr.iter_used().find(|(_, partition)| partition.is_fat())
    else {
        defmt::error!("Audio BFF no FAT partition found");
        return;
    };
    let storage = match mbr.into_partition(partition_index).await {
        Ok(storage) => storage,
        Err(_) => {
            defmt::error!("Audio BFF FAT partition open failed");
            return;
        }
    };
    let filesystem =
        match embedded_fatfs::FileSystem::new(storage, embedded_fatfs::FsOptions::new()).await {
            Ok(filesystem) => filesystem,
            Err(error) => {
                let _ = error;
                defmt::error!("Audio BFF FAT mount failed");
                return;
            }
        };
    let root = filesystem.root_dir();
    match root.open_file("AUDIO.WAV").await {
        Ok(mut file) => {
            defmt::info!("Audio BFF AUDIO.WAV found");
            if stream_wav(&mut file, handle).await {
                defmt::info!("Audio BFF WAV playback complete");
            } else {
                defmt::warn!("Audio BFF WAV playback failed");
            }
        }
        Err(error) => {
            let _ = error;
            defmt::warn!("Audio BFF AUDIO.WAV missing");
        }
    }

    AUDIO_QUEUE.send(AudioChunk::end()).await;

    event_task!(handle = handle, {
        Timer::after_secs(1).await;
    });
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

    let mut started = false;
    let mut write_position = 0usize;
    let ring_base = unsafe { core::ptr::addr_of!(I2S_RING.0) as usize };
    let mut pending: Option<AudioChunk> = None;
    let mut pending_offset = 0usize;

    periodic_task!(handle = handle, interval_us = 1000, {
        if pending.is_none() {
            pending = AUDIO_QUEUE.try_receive().ok();
            pending_offset = 0;
        }

        if let Some(chunk) = pending.as_ref() {
            if chunk.frames == 0 {
                while started && i2s.read_position(ring_base, I2S_RING_WORDS) != write_position {
                    handle.update_stats();
                    Timer::after_millis(1).await;
                }
                if started {
                    Timer::after_millis(2).await;
                }
                break;
            }
            let read_position = i2s.read_position(ring_base, I2S_RING_WORDS);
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
                }
            }
            if pending_offset == chunk.frames {
                pending = None;
            }
        }
    });

    if started {
        i2s.stop();
    }

    event_task!(handle = handle, {
        Timer::after_secs(1).await;
    });
}

fn log_sd_error(error: sdspi::Error) {
    match error {
        sdspi::Error::ChipSelect => defmt::error!("Audio BFF SD error: chip select"),
        sdspi::Error::SpiError => defmt::error!("Audio BFF SD error: SPI"),
        sdspi::Error::Timeout => defmt::error!("Audio BFF SD error: timeout"),
        sdspi::Error::UnsupportedCard => defmt::error!("Audio BFF SD error: unsupported card"),
        sdspi::Error::Cmd58Error => defmt::error!("Audio BFF SD error: CMD58"),
        sdspi::Error::Cmd59Error => defmt::error!("Audio BFF SD error: CMD59"),
        sdspi::Error::RegisterError(value) => {
            defmt::error!("Audio BFF SD error: card register {}", value)
        }
        sdspi::Error::CrcMismatch(card, calculated) => {
            defmt::error!(
                "Audio BFF SD error: CRC card={} calculated={}",
                card,
                calculated
            )
        }
        sdspi::Error::NotInitialized => defmt::error!("Audio BFF SD error: not initialized"),
        sdspi::Error::WriteError => defmt::error!("Audio BFF SD error: write"),
        _ => defmt::error!("Audio BFF SD error: unknown"),
    }
}

async fn stream_wav<IO, TP, OCC>(
    file: &mut embedded_fatfs::File<'_, IO, TP, OCC>,
    handle: &'static TaskHandle,
) -> bool
where
    IO: embedded_fatfs::ReadWriteSeek,
    TP: embedded_fatfs::TimeProvider,
    OCC: embedded_fatfs::OemCpConverter,
{
    let mut riff = [0u8; 12];
    let read_len = match file.read(&mut riff).await {
        Ok(read_len) => read_len,
        Err(_) => {
            defmt::error!("Audio BFF WAV header read failed");
            return false;
        }
    };
    if read_len != riff.len() {
        defmt::error!("Audio BFF WAV header short: {} bytes", read_len);
        return false;
    }
    if &riff[0..4] != b"RIFF" || &riff[8..12] != b"WAVE" {
        defmt::error!("Audio BFF WAV header is not RIFF/WAVE");
        return false;
    }

    let mut format = 0;
    let mut channels = 0;
    let mut sample_rate = 0;
    let mut bits = 0;
    let mut data_remaining = loop {
        let mut chunk = [0u8; 8];
        if file.read(&mut chunk).await.ok() != Some(chunk.len()) {
            defmt::error!("Audio BFF WAV chunk header read failed");
            return false;
        }
        let chunk_size = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as u64;
        if &chunk[0..4] == b"fmt " {
            if chunk_size < 16 {
                defmt::error!("Audio BFF WAV fmt chunk too short");
                return false;
            }
            let mut fmt = [0u8; 16];
            if file.read(&mut fmt).await.ok() != Some(fmt.len()) {
                defmt::error!("Audio BFF WAV fmt chunk read failed");
                return false;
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
                return false;
            }
        } else if &chunk[0..4] == b"data" {
            break chunk_size;
        } else if file
            .seek(SeekFrom::Current(chunk_size as i64))
            .await
            .is_err()
        {
            defmt::error!("Audio BFF WAV chunk skip failed");
            return false;
        }
        if chunk_size & 1 != 0 && file.seek(SeekFrom::Current(1)).await.is_err() {
            defmt::error!("Audio BFF WAV padding skip failed");
            return false;
        }
    };
    if format == 0 {
        defmt::error!("Audio BFF WAV fmt chunk missing");
        return false;
    }
    if format != 1 || !(channels == 1 || channels == 2) || sample_rate != 44_100 || bits != 16 {
        defmt::error!(
            "Audio BFF WAV format rejected: fmt={} channels={} rate={} bits={}",
            format,
            channels,
            sample_rate,
            bits
        );
        return false;
    }

    let mut input = [0u8; 4096];
    let bytes_per_frame = channels as usize * 2;
    loop {
        let mut chunk = AudioChunk {
            frames: 0,
            data: [0; AUDIO_BUFFER_FRAMES],
        };
        chunk.frames = match fill_audio_buffer(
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
            Err(()) => return false,
        };
        if chunk.frames == 0 {
            return true;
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
