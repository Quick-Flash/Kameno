/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// An upload in progress: send its data with [`Upload::write`], then
/// [`Upload::finish`].
pub struct Upload {
    _guard: embassy_sync::mutex::MutexGuard<'static, CriticalSectionRawMutex, ()>,
    /// Buffer being filled and its fill level.
    buf: usize,
    len: usize,
    /// It starts once it is stored.
    is_game: bool,
}

/// Start writing `/PHOTOS/<name>` (the folder by the name's kind), inside
/// `folder` there. `None` if no card is being served.
pub async fn upload(folder: Folder, name: &str) -> Option<Upload> {
    start_upload(folder, false, name).await
}

/// Start writing a recipe's picture, `/RECIPES/<name>` (a JPEG).
pub async fn upload_recipe_picture(name: &str) -> Option<Upload> {
    start_upload(Folder::TOP, true, name).await
}

async fn start_upload(folder: Folder, recipe: bool, name: &str) -> Option<Upload> {
    if !READY.load(Ordering::Acquire) || BUFFERS.load(Ordering::Acquire).is_null() {
        return None;
    }
    let guard = UPLOADER.lock().await;
    if !FREE_INIT.swap(true, Ordering::AcqRel) {
        for i in 0..BUFFERS_N {
            let _ = FREE.try_send(i);
        }
    }
    let mut name_buf = [0u8; UPLOAD_NAME_MAX];
    let n = name.len().min(UPLOAD_NAME_MAX);
    name_buf.get_mut(..n)?.copy_from_slice(name.as_bytes().get(..n)?);
    {
        let _one = CLIENT.lock().await;
        with_timeout(Duration::from_secs(3), REQUESTS.send(Request::Upload { name: name_buf, name_len: n, folder, recipe })).await.ok()?;
    }
    // Every buffer returns to FREE after each upload, so one is available.
    let buf = FREE.receive().await;
    let is_game = !recipe && Kind::of(name.as_bytes()).and_then(Kind::game).is_some();
    Some(Upload { _guard: guard, buf, len: 0, is_game })
}

impl Upload {
    /// Append `bytes` to the file.
    pub async fn write(&mut self, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            // SAFETY: we own `self.buf` (taken from FREE).
            let dst = unsafe { buffer(self.buf) };
            let n = (CHUNK - self.len).min(bytes.len());
            if let (Some(d), Some(s)) = (dst.get_mut(self.len..self.len + n), bytes.get(..n)) {
                d.copy_from_slice(s);
            }
            self.len += n;
            bytes = bytes.get(n..).unwrap_or(&[]);
            if self.len == CHUNK {
                CHUNKS.send(Chunk { buf: self.buf, len: CHUNK, last: false }).await;
                self.buf = FREE.receive().await;
                self.len = 0;
            }
        }
    }

    /// Room left in the current buffer: reading straight into it saves a copy.
    pub fn spare(&mut self) -> &mut [u8] {
        // SAFETY: we own `self.buf`.
        unsafe { buffer(self.buf) }.get_mut(self.len..).unwrap_or(&mut [])
    }

    /// Mark `n` bytes of [`Upload::spare`] as written.
    pub async fn commit(&mut self, n: usize) {
        self.len = (self.len + n).min(CHUNK);
        if self.len == CHUNK {
            CHUNKS.send(Chunk { buf: self.buf, len: CHUNK, last: false }).await;
            self.buf = FREE.receive().await;
            self.len = 0;
        }
    }

    /// Finish the file; true if it was stored.
    pub async fn finish(self) -> bool {
        if self.is_game {
            // It may not fit beside the running game. The card's task saves that one, so not after the last piece.
            crate::games::stop().await;
        }
        CHUNKS.send(Chunk { buf: self.buf, len: self.len, last: true }).await;
        UPLOAD_RESULT.receive().await
    }

    /// Abandon the file (connection lost): the owner deletes it.
    pub async fn abort(self) {
        CHUNKS.send(Chunk { buf: self.buf, len: ABORT, last: true }).await;
        let _ = UPLOAD_RESULT.receive().await;
    }
}

/// The one name a firmware file is staged under, whatever it was sent as.
fn stored_name(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Firmware => Some(crate::update::IMAGE),
        Kind::Radio => Some(crate::update::RADIO_IMAGE),
        _ => None,
    }
}

/// A file being uploaded: the owner writes it piece by piece, between its
/// other work.
pub struct Writing {
    name: [u8; UPLOAD_NAME_MAX],
    name_len: usize,
    folder: Folder,
    kind: Kind,
    recipe: bool,
    dir: Option<FatDir>,
    file: Option<FatFile>,
    image: Option<app_image::Verifier>,
    /// Where it goes: nothing else may touch it meanwhile.
    path: Option<Path>,
    size: u32,
    ok: bool,
}

pub(super) async fn begin_upload(fs: &'static FatFs, name: [u8; UPLOAD_NAME_MAX], name_len: usize, folder: Folder, recipe: bool) -> Writing {
    let text = core::str::from_utf8(name.get(..name_len).unwrap_or(&[])).unwrap_or("");
    let kind = Kind::of(text.as_bytes()).unwrap_or(Kind::Photo);
    // Firmware is checked as it is written and always staged under one name.
    let image = match kind {
        Kind::Firmware => Some(app_image::Verifier::new(platform::ota::update_capacity())),
        Kind::Radio => Some(app_image::Verifier::new(crate::update::RADIO_MAX)),
        _ => None,
    };
    let text = stored_name(kind).unwrap_or(text);
    // Albums, playlists and the carts that a PICO-8 game loads: other
    // kinds go to their folder.
    let folder = if matches!(kind, Kind::Photo | Kind::Video | Kind::Music | Kind::Pico8) && !recipe { folder } else { Folder::TOP };
    // A recipe's picture goes next to the recipe.
    let recipe = recipe && kind == Kind::Photo;
    let top = match kind {
        _ if recipe => RECIPES_DIR,
        _ => kind.dir(),
    };
    let mut dir = match fs.root_dir().open_dir(top).await {
        Ok(d) => Some(d),
        Err(_) => fs.root_dir().create_dir(top).await.ok(),
    };
    if !folder.is_top() && let Some(parent) = dir.take() {
        dir = match parent.open_dir(folder.as_str()).await {
            Ok(d) => Some(d),
            Err(_) => parent.create_dir(folder.as_str()).await.ok(),
        };
    }
    let mut file = match dir.as_ref() {
        Some(dir) => dir.create_file(text).await.ok(),
        None => None,
    };
    if let Some(f) = file.as_mut() {
        // An existing file of that name is replaced.
        let _ = f.truncate().await;
    }
    let path = Path::join(&[top, folder.as_str(), text]);
    let ok = file.is_some();
    Writing { name, name_len, folder, kind, recipe, dir, file, image, path, size: 0, ok }
}

impl Writing {
    /// Whether `path` is the file being written: neither the old one nor
    /// yet the new one.
    pub(super) fn is_at(&self, path: &Path) -> bool {
        self.path.as_ref().and_then(Path::as_str).zip(path.as_str()).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
    }

    /// Write the next piece. The last one finishes the file.
    pub async fn write(&mut self, chunk: Chunk) -> Option<Served> {
        use embedded_io_async::Write;
        if chunk.len == ABORT {
            let _ = FREE.try_send(chunk.buf);
            return Some(self.finish(true).await);
        }
        // SAFETY: the uploader handed `chunk.buf` over and takes it back
        // only from FREE, after this write.
        let data = unsafe { buffer(chunk.buf) }.get(..chunk.len).unwrap_or(&[]);
        if let (true, Some(f)) = (self.ok, self.file.as_mut()) {
            self.ok = f.write_all(data).await.is_ok();
            self.size += chunk.len as u32;
        }
        if let Some(image) = self.image.as_mut() {
            image.update(data);
        }
        let _ = FREE.try_send(chunk.buf);
        if chunk.last { Some(self.finish(false).await) } else { None }
    }

    async fn finish(&mut self, aborted: bool) -> Served {
        use embedded_io_async::Write;
        let Self { name, name_len, folder, kind, recipe, size, .. } = *self;
        let (dir, image, mut ok) = (self.dir.take(), self.image.take(), self.ok);
        let text = stored_name(kind).unwrap_or_else(|| core::str::from_utf8(name.get(..name_len).unwrap_or(&[])).unwrap_or(""));
        if let Some(mut f) = self.file.take() {
            ok &= f.flush().await.is_ok();
        }
        if let (Some(image), false, true) = (image, aborted, ok) {
            let checked = if kind == Kind::Radio {
                image.finish_radio(&app_image::UPDATE_KEY)
            } else {
                image.finish(platform::ota::chip_revision(), &app_image::UPDATE_KEY)
            };
            match checked {
                // The rescue app installs only what this marker announces.
                Ok(_) if kind == Kind::Firmware => {
                    ok = match dir.as_ref() {
                        Some(dir) => dir.create_file(crate::update::PENDING).await.is_ok(),
                        None => false,
                    };
                }
                Ok(_) => {}
                Err(e) => {
                    log::warn!("update: rejected uploaded image: {:?}", e);
                    ok = false;
                }
            }
        }
        if (aborted || !ok) && let Some(dir) = dir.as_ref() {
            let _ = dir.remove(text).await;
        }
        let stored = ok && !aborted && size > 0;
        // What was read ahead may be of the old file.
        *READ_CACHE.lock().await = None;
        UPLOAD_RESULT.send(stored).await;
        if stored && !recipe { Served::Uploaded { name, name_len, folder, size, kind } } else { Served::Nothing }
    }
}
