/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// A save file name: the ROM's name with `.sav` for its extension
/// (`Pokemon Crystal.sav`).
#[derive(Clone, Copy)]
pub struct SaveName {
    buf: [u8; UPLOAD_NAME_MAX],
    len: usize,
}

impl SaveName {
    /// From a ROM file name. Characters a FAT long name cannot hold become `_`.
    pub fn for_rom(rom: &[u8]) -> Option<Self> {
        Self::with_suffix(rom, b".sav")
    }

    /// From a ROM file name; GBA and SNES names include `.gba` or `.sfc` to avoid collisions.
    pub fn for_game(rom: &[u8], system: GameSystem) -> Option<Self> {
        match system {
            GameSystem::Gba | GameSystem::Snes => {
                let stem = rom
                    .iter()
                    .rposition(|&c| c == b'.')
                    .map_or(rom, |dot| rom.get(..dot).unwrap_or(rom));
                Self::from_stem(stem, if system == GameSystem::Gba { b".gba.sav" } else { b".sfc.sav" })
            }
            // Saved numbers (`cartdata`) of `name.p8.png` go to `name.p8.sav`.
            GameSystem::Pico8 => {
                let png = rom.len().checked_sub(4).and_then(|i| rom.get(i..)).is_some_and(|e| e.eq_ignore_ascii_case(b".png"));
                Self::from_stem(if png { rom.get(..rom.len() - 4).unwrap_or(rom) } else { rom }, b".sav")
            }
            GameSystem::Nes | GameSystem::GameBoy => Self::for_rom(rom),
            GameSystem::Ps1 => Self::with_suffix(rom, b".ps1.sav"),
        }
    }

    fn with_suffix(rom: &[u8], suffix: &[u8]) -> Option<Self> {
        let stem = rom
            .iter()
            .rposition(|&c| c == b'.')
            .map_or(rom, |dot| rom.get(..dot).unwrap_or(rom));
        Self::from_stem(stem, suffix)
    }

    fn from_stem(stem: &[u8], suffix: &[u8]) -> Option<Self> {
        if stem.is_empty() {
            return None;
        }
        let mut out = SaveName { buf: [0; UPLOAD_NAME_MAX], len: 0 };
        let room = UPLOAD_NAME_MAX - suffix.len();
        for (d, &c) in out.buf.iter_mut().zip(stem.iter().take(room)) {
            let ok = c.is_ascii_alphanumeric() || b" .-_()[]!&',+".contains(&c);
            *d = if ok { c } else { b'_' };
            out.len += 1;
        }
        out.buf.get_mut(out.len..out.len + suffix.len())?.copy_from_slice(suffix);
        out.len += suffix.len();
        Some(out)
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.buf.get(..self.len).unwrap_or(&[])).unwrap_or("save.sav")
    }

    /// The RTC clock-offset sidecar for a GBA save (`name.gba.rtc`).
    pub fn rtc_sidecar(&self) -> Option<Self> {
        self.gba_sidecar(b".gba.rtc")
    }

    /// The list of code a GBA game has used (`name.gba.jit`).
    pub fn code_sidecar(&self) -> Option<Self> {
        self.gba_sidecar(b".gba.jit")
    }

    fn gba_sidecar(&self, suffix: &[u8; 8]) -> Option<Self> {
        let mut sidecar = *self;
        let suffix_start = self.as_str().strip_suffix(".gba.sav")?.len();
        sidecar.buf.get_mut(suffix_start..self.len)?.copy_from_slice(suffix);
        Some(sidecar)
    }
}
/// Fill `buf` from the save `name`; false if there is none of exactly that
/// size (a new game starts with blank save RAM).
pub async fn load_save(name: &SaveName, buf: &mut [u8]) -> bool {
    save_request(name, buf.as_mut_ptr(), buf.len(), false).await
}

/// Write `data` as the save `name`, replacing it.
pub async fn store_save(name: &SaveName, data: &[u8]) -> bool {
    save_request(name, data.as_ptr().cast_mut(), data.len(), true).await
}

/// Start writing a save and return without waiting for the card (a write
/// takes about a second, too long to stall a game). `data` must stay
/// untouched until [`save_finished`] reports the result.
pub async fn store_save_start(name: &SaveName, data: &[u8]) -> bool {
    if !READY.load(Ordering::Acquire) {
        return false;
    }
    REQUESTS.send(Request::Save { name: *name, buf: SaveBuf { ptr: data.as_ptr().cast_mut(), len: data.len() }, write: true }).await;
    true
}

/// The result of the save from [`store_save_start`], once the card is done.
pub fn save_finished() -> Option<bool> {
    SAVE_DONE.try_receive().ok()
}

async fn save_request(name: &SaveName, ptr: *mut u8, len: usize, write: bool) -> bool {
    if !READY.load(Ordering::Acquire) {
        return false;
    }
    let _guard = CLIENT.lock().await;
    REQUESTS.send(Request::Save { name: *name, buf: SaveBuf { ptr, len }, write }).await;
    SAVE_DONE.receive().await
}

pub(super) async fn read_save(fs: &'static FatFs, name: &str, data: &mut [u8]) -> bool {
    let Ok(dir) = fs.root_dir().open_dir("ROMS").await else { return false };
    if is_recoverable_save(name) {
        if read_exact_save(&dir, name, data).await {
            return true;
        }
        let Some((_, backup)) = recovery_names(name) else { return false };
        return read_exact_save(&dir, backup.as_str(), data).await;
    }
    read_exact_save(&dir, name, data).await
}

type SaveDir<'a> = embedded_fatfs::Dir<'a, crate::storage::card::FatStorage, embedded_fatfs::DefaultTimeProvider, embedded_fatfs::LossyOemCpConverter>;

async fn read_exact_save(dir: &SaveDir<'_>, name: &str, data: &mut [u8]) -> bool {
    use embedded_io_async::Read;
    let Ok(mut file) = dir.open_file(name).await else { return false };
    let mut pos = 0;
    while pos < data.len() {
        match file.read(data.get_mut(pos..).unwrap_or(&mut [])).await {
            Ok(0) | Err(_) => break,
            Ok(n) => pos += n,
        }
    }
    let mut probe = [0u8; 1];
    pos == data.len() && matches!(file.read(&mut probe).await, Ok(0))
}

pub(super) async fn write_save(fs: &'static FatFs, name: &str, data: &[u8]) -> bool {
    let Ok(dir) = fs.root_dir().open_dir("ROMS").await else { return false };
    if is_recoverable_save(name) {
        return write_staged_save(&dir, name, data).await;
    }
    write_plain_save(&dir, name, data).await
}

async fn write_plain_save(dir: &SaveDir<'_>, name: &str, data: &[u8]) -> bool {
    use embedded_io_async::Write;
    let Ok(mut file) = dir.create_file(name).await else { return false };
    file.truncate().await.is_ok() && file.write_all(data).await.is_ok() && file.flush().await.is_ok()
}

fn is_recoverable_save(name: &str) -> bool {
    name.ends_with(".gba.sav") || name.ends_with(".gba.rtc") || name.ends_with(".ps1.sav")
}

struct SiblingSaveName {
    bytes: [u8; UPLOAD_NAME_MAX],
    len: usize,
}

impl SiblingSaveName {
    fn as_str(&self) -> &str {
        core::str::from_utf8(self.bytes.get(..self.len).unwrap_or(&[])).unwrap_or("")
    }
}

fn sibling_save_name(name: &str, suffix: &[u8]) -> Option<SiblingSaveName> {
    let prefix = name.get(..name.rfind('.')?)?.as_bytes();
    let len = prefix.len().checked_add(suffix.len())?;
    let mut result = SiblingSaveName { bytes: [0; UPLOAD_NAME_MAX], len };
    result.bytes.get_mut(..prefix.len())?.copy_from_slice(prefix);
    result.bytes.get_mut(prefix.len()..len)?.copy_from_slice(suffix);
    Some(result)
}

async fn save_has_exact_len(dir: &SaveDir<'_>, name: &str, expected: usize) -> bool {
    use embedded_io_async::Read;
    let Ok(mut file) = dir.open_file(name).await else { return false };
    let mut total = 0usize;
    let mut scratch = [0u8; 128];
    loop {
        match file.read(&mut scratch).await {
            Ok(0) => return total == expected,
            Ok(n) => {
                total = total.saturating_add(n);
                if total > expected {
                    return false;
                }
            }
            Err(_) => return false,
        }
    }
}

async fn remove_save_if_present(dir: &SaveDir<'_>, name: &str) -> bool {
    if dir.open_file(name).await.is_ok() {
        dir.remove(name).await.is_ok()
    } else {
        true
    }
}

fn recovery_names(name: &str) -> Option<(SiblingSaveName, SiblingSaveName)> {
    let (temp_ext, backup_ext) = if name.ends_with(".gba.sav") || name.ends_with(".ps1.sav") {
        (b".tmp" as &[u8], b".bak" as &[u8])
    } else if name.ends_with(".gba.rtc") {
        (b".rtm" as &[u8], b".rbk" as &[u8])
    } else {
        return None;
    };
    Some((sibling_save_name(name, temp_ext)?, sibling_save_name(name, backup_ext)?))
}

async fn write_staged_save(dir: &SaveDir<'_>, name: &str, data: &[u8]) -> bool {
    let Some((temp, backup)) = recovery_names(name) else { return false };

    // Finish an earlier fully flushed stage before replacing it. This also
    // repairs the window after main -> backup if power failed before promotion.
    if save_has_exact_len(dir, temp.as_str(), data.len()).await
        && !promote_gba_stage(dir, name, temp.as_str(), backup.as_str(), data.len()).await
    {
        return false;
    }

    use embedded_io_async::Write;
    let staged = {
        let Ok(mut file) = dir.create_file(temp.as_str()).await else { return false };
        file.truncate().await.is_ok()
            && file.write_all(data).await.is_ok()
            && file.flush().await.is_ok()
    };
    staged && promote_gba_stage(dir, name, temp.as_str(), backup.as_str(), data.len()).await
}

async fn promote_gba_stage(dir: &SaveDir<'_>, name: &str, temp: &str, backup: &str, expected: usize) -> bool {
    if !save_has_exact_len(dir, temp, expected).await {
        return false;
    }
    let main_valid = save_has_exact_len(dir, name, expected).await;
    if main_valid {
        // The main file is verified before it can replace any existing backup.
        if !remove_save_if_present(dir, backup).await
            || dir.rename(name, dir, backup).await.is_err()
        {
            return false;
        }
    } else if !remove_save_if_present(dir, name).await {
        // A valid backup, if present, remains untouched when main is truncated.
        return false;
    }
    dir.rename(temp, dir, name).await.is_ok()
}
