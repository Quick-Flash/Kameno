/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The recipes screen's data: the `.txt` files in `/RECIPES`, their tags
//! and pictures, and the one being read (`frame_ui::screens::recipes`
//! draws them). One allocation in PSRAM, made on first use and kept; only
//! the render task uses it.

use frame_ui::screens::recipes::{Book, MAX_RECIPES, NAME_MAX, TEXT_MAX, picture_of};
use kameno_protocol::file_ops::FILE_PATH_MAX_LEN;

use crate::files::{FileOp, Kind, ListRequest, Path, RECIPES_DIR, ReadBlock};

/// Most pictures in `/RECIPES` counted.
const MAX_PICTURES: usize = 128;

pub struct Cook {
    pub book: Book,
    /// Each recipe's 8.3 name, which opens it whatever its long name holds.
    shorts: [[u8; 12]; MAX_RECIPES],
    short_lens: [u8; MAX_RECIPES],
    /// The pictures in `/RECIPES`, while listing.
    pictures: [[u8; NAME_MAX]; MAX_PICTURES],
    picture_lens: [u8; MAX_PICTURES],
    path: Path,
    block: ReadBlock,
}

/// All-zero is a valid `Cook` (arrays and integers; `Book` says so).
#[inline(never)]
pub fn new() -> &'static mut Cook {
    // SAFETY: as above.
    alloc::boxed::Box::leak(unsafe { alloc::boxed::Box::<Cook>::new_zeroed().assume_init() })
}

fn set_path(path: &mut Path, dir: &str, name: &[u8]) {
    path.len = 0;
    for part in [dir.as_bytes(), b"/", name] {
        let end = (path.len + part.len()).min(FILE_PATH_MAX_LEN);
        let n = end - path.len;
        path.bytes[path.len..end].copy_from_slice(&part[..n]);
        path.len = end;
    }
}

/// List `/RECIPES` again (on entering the screen), with each recipe's
/// tags (read from its file) and pictures.
pub async fn refresh(cook: &mut Cook) {
    let count = list(cook).await;
    let mut pictures = 0;
    for i in 0..count {
        let name = cook.book.name(i);
        let n = cook.pictures.iter().zip(cook.picture_lens).filter(|(p, len)| picture_of(name, p.get(..usize::from(*len)).unwrap_or(&[]))).count();
        cook.book.set_pictures(i, n);
        pictures += n;
        let short = cook.shorts.get(i).map_or(&[][..], |s| &s[..usize::from(cook.short_lens[i])]);
        set_path(&mut cook.path, RECIPES_DIR, short);
        if let Ok((_, len)) = crate::files::read_into(&cook.path, 0, &mut cook.block).await {
            cook.book.set_tags(i, cook.block.bytes().get(..len.min(TEXT_MAX)).unwrap_or(&[]));
        }
    }
    log::info!("recipes: {} listed, {} pictures", count, pictures);
}

/// The recipes and the pictures in `/RECIPES`; returns how many recipes.
async fn list(cook: &mut Cook) -> usize {
    let mut pictures = 0;
    cook.book.clear();
    cook.book.set_message("");
    let mut request = ListRequest { path: [0; FILE_PATH_MAX_LEN], path_len: RECIPES_DIR.len() + 1, start_index: 0 };
    request.path[..1].copy_from_slice(b"/");
    request.path[1..=RECIPES_DIR.len()].copy_from_slice(RECIPES_DIR.as_bytes());
    let mut count = 0;
    loop {
        let Some(reply) = crate::files::list(ListRequest { ..request }).await else {
            cook.book.set_message("No SD card, or it is busy. Try again in a moment.");
            return 0;
        };
        for e in reply.entries.iter().take(reply.count) {
            let name = e.name.get(..usize::from(e.name_len)).unwrap_or(&[]);
            if !e.is_dir && Kind::of(name) == Some(Kind::Photo) && pictures < MAX_PICTURES {
                let n = name.len().min(NAME_MAX);
                cook.pictures[pictures][..n].copy_from_slice(&name[..n]);
                cook.picture_lens[pictures] = n as u8;
                pictures += 1;
            }
            if e.is_dir || Kind::of(name) != Some(Kind::Recipe) || !cook.book.add(name) {
                continue;
            }
            let short = e.short.get(..usize::from(e.short_len)).unwrap_or(&[]);
            cook.shorts[count][..short.len()].copy_from_slice(short);
            cook.short_lens[count] = short.len() as u8;
            count += 1;
        }
        if !reply.has_more {
            cook.picture_lens[pictures..].fill(0);
            return count;
        }
        request.start_index = reply.next_start_index;
    }
}

/// Read recipe `i` and show it.
pub async fn load(cook: &mut Cook, i: usize) {
    let short = cook.shorts.get(i).map_or(&[][..], |s| &s[..usize::from(cook.short_lens[i])]);
    set_path(&mut cook.path, RECIPES_DIR, short);
    match crate::files::read_into(&cook.path, 0, &mut cook.block).await {
        Ok((_, len)) => {
            let len = len.min(TEXT_MAX);
            cook.book.text_buffer()[..len].copy_from_slice(&cook.block.bytes()[..len]);
            cook.book.open(i, len);
        }
        Err(_) => cook.book.set_message("Could not read that recipe."),
    }
}

/// Write the recipe just saved on the frame, and drop its old file when it
/// was renamed.
pub async fn save(cook: &mut Cook) {
    let (name, text) = cook.book.saved();
    let stored = match core::str::from_utf8(name).ok() {
        Some(name) => match crate::files::upload(crate::files::Folder::TOP, name).await {
            Some(mut file) => {
                file.write(text).await;
                file.finish().await
            }
            None => false,
        },
        None => false,
    };
    if !stored {
        cook.book.set_message("Could not save that recipe: is the SD card in?");
        return;
    }
    if let Some(old) = cook.book.replaced() {
        set_path(&mut cook.path, RECIPES_DIR, old);
        let _ = crate::files::op(FileOp::Delete(cook.path)).await;
        // Its pictures follow it, numbers kept: `Old_2.jpg` to `New_2.jpg`.
        let stem = |n: &[u8]| n.iter().rposition(|&c| c == b'.').unwrap_or(n.len());
        let (old_stem, new_stem) = (stem(old), stem(name));
        for (picture, len) in cook.pictures.iter().zip(cook.picture_lens) {
            let picture = picture.get(..usize::from(len)).unwrap_or(&[]);
            if !picture_of(old, picture) {
                continue;
            }
            let mut renamed = [0u8; NAME_MAX * 2];
            let tail = picture.get(old_stem..).unwrap_or(&[]);
            let n = new_stem + tail.len();
            let (Some(head), Some(rest)) = (renamed.get_mut(..new_stem), name.get(..new_stem)) else { continue };
            head.copy_from_slice(rest);
            renamed.get_mut(new_stem..n).unwrap_or(&mut []).copy_from_slice(tail);
            let mut to = cook.path;
            set_path(&mut cook.path, RECIPES_DIR, picture);
            set_path(&mut to, RECIPES_DIR, renamed.get(..n).unwrap_or(&[]));
            let _ = crate::files::op(FileOp::Rename(cook.path, to)).await;
        }
    }
    refresh(cook).await;
}

/// Delete the recipe being cooked.
pub async fn delete(cook: &mut Cook) {
    set_path(&mut cook.path, RECIPES_DIR, cook.book.cooking());
    if crate::files::op(FileOp::Delete(cook.path)).await.is_err() {
        cook.book.set_message("Could not delete that recipe.");
    }
    cook.book.forget();
    refresh(cook).await;
}
