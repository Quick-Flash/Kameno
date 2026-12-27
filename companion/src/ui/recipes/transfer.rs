/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// List the frame's recipes, then read them and their pictures.
pub fn refresh(s: State, frame: Frame) {
    let m = s.recipes;
    let run = FETCH.fetch_add(1, Ordering::Relaxed) + 1;
    let ui = ui();
    in_background(
        move || {
            let all: Vec<String> = Link::connect(frame.protocol())?.list(FOLDER)?.into_iter().map(|f| f.name).collect();
            let of = |kind| all.iter().filter(|n| FileKind::of(n) == Some(kind)).cloned().collect::<Vec<_>>();
            let (files, pictures) = (of(FileKind::Recipe), of(FileKind::Photo));
            let (names, wanted) = (files.clone(), pictures.clone());
            ui.post(move || {
                m.files.set(Some(files));
                m.pictures.set(pictures);
            });
            for name in names {
                if FETCH.load(Ordering::Relaxed) != run {
                    return Ok(());
                }
                if let Ok(text) = http::recipe(frame.http(), &name) {
                    ui.post(move || m.read.update(|read| { read.insert(name, Recipe::parse(&text)); }));
                }
            }
            for name in wanted.iter().filter(|n| !kept_file(n).exists()) {
                if FETCH.load(Ordering::Relaxed) != run {
                    return Ok(());
                }
                if let Ok(jpeg) = http::recipe_picture(frame.http(), name) {
                    keep(name, &jpeg);
                    ui.post(move || m.kept.update(|n| *n += 1));
                }
            }
            Ok(())
        },
        move |result: Result<(), String>| if let Err(e) = result { s.status.set(e) },
    );
}

/// Send the recipe in the editor; a renamed one replaces its old file.
pub(super) fn save_recipe(s: State, r: Recipe) {
    let m = s.recipes;
    let Some(old) = m.editing.get_untracked() else { return };
    if r.title.is_empty() {
        return s.status.set("Give it a title first.".into());
    }
    let Some(frame) = s.frame.get_untracked().filter(|_| s.online.get_untracked()) else {
        let waiting = m.waiting.get_untracked();
        s.sending.set(true);
        in_background(
            move || crate::core::pending::save(&outbox::root(), &r.file_name(), r.text().as_bytes(), waiting.iter().map(|p| p.jpeg.as_slice())),
            move |result| {
                s.sending.set(false);
                match result {
                    Ok(_) => {
                        m.editing.set(None);
                        m.drop_sides();
                        for picture in m.waiting.get_untracked() {
                            let _ = std::fs::remove_file(picture.file);
                        }
                        m.waiting.set(Vec::new());
                        s.status.set(format!("Saved on this {}.", platform::DEVICE));
                        outbox::reload(s);
                    }
                    Err(e) => s.status.set(e),
                }
            },
        );
        return;
    };
    // Not over another recipe.
    let taken: Vec<String> = m.files.get_untracked().unwrap_or_default().into_iter().map(|t| t.to_ascii_lowercase()).collect();
    let base = r.file_name();
    let stem = base.trim_end_matches(".txt").to_string();
    let name = (1..100)
        .map(|k| if k == 1 { base.clone() } else { format!("{stem}_{k}.txt") })
        .find(|n| n.eq_ignore_ascii_case(&old) || !taken.contains(&n.to_ascii_lowercase()))
        .unwrap_or(base);
    let pictures = m.pictures.get_untracked();
    let waiting = m.waiting.get_untracked();
    s.sending.set(true);
    s.status.set("Saving...".into());
    in_background(
        {
            let name = name.clone();
            move || {
                let reply = http::upload(frame.http(), "", &name, r.text().as_bytes(), |_| {})?;
                if !reply.ok() {
                    return Err(reply.body);
                }
                let mut taken = pictures.clone();
                if !old.is_empty() && !old.eq_ignore_ascii_case(&name) {
                    let mut link = Link::connect(frame.protocol())?;
                    link.delete(&format!("{FOLDER}/{old}"))?;
                    // Its pictures follow it.
                    for p in pictures.iter().filter(|p| recipe::picture_of(&old, p)) {
                        let new = recipe::renamed_picture(&old, &name, p);
                        link.rename(&format!("{FOLDER}/{p}"), &format!("{FOLDER}/{new}"))?;
                        let _ = std::fs::rename(kept_file(p), kept_file(&new));
                        taken.push(new);
                    }
                }
                let mut missed = 0;
                for picture in &waiting {
                    match send_picture(frame, &name, &taken, picture) {
                        Ok(sent) => taken.push(sent),
                        Err(_) => missed += 1,
                    }
                }
                Ok(missed)
            }
        },
        move |result: Result<usize, String>| {
            s.sending.set(false);
            match result {
                Ok(missed) => {
                    m.editing.set(None);
                    m.waiting.set(Vec::new());
                    m.open.set(Some(name.clone()));
                    s.status.set(match missed {
                        0 => format!("Saved {}.", title(&name)),
                        n => format!("Saved {}, but {n} of its photos did not arrive. Add them again.", title(&name)),
                    });
                }
                Err(e) => s.status.set(e),
            }
            refresh(s, frame);
        },
    );
}

/// Delete `files` in the recipes folder; `whole`: a recipe, so its page
/// closes.
pub(super) fn delete(s: State, files: Vec<String>, whole: bool) {
    let m = s.recipes;
    let Some(frame) = s.frame.get_untracked() else { return };
    s.sending.set(true);
    in_background(
        move || {
            let mut link = Link::connect(frame.protocol())?;
            for file in &files {
                link.delete(&format!("{FOLDER}/{file}"))?;
                let _ = std::fs::remove_file(kept_file(file));
            }
            Ok(())
        },
        move |result: Result<(), String>| {
            s.sending.set(false);
            match result {
                Ok(()) if whole => {
                    m.open.set(None);
                    s.status.set("Deleted the recipe.".into());
                }
                Ok(()) => {}
                Err(e) => s.status.set(e),
            }
            refresh(s, frame);
        },
    );
}
