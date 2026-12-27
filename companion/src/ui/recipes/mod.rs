/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Recipes: what the frame has, with their pictures and tags; one opens to
//! read it and add photos of the meal. New ones come from a link, pasted
//! text or photos of all sides of a card or a page, or are typed.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use zgui::prelude::*;
use zgui::reactive::RenderEffect;
use zgui::vocab::{Key, NamedKey};
use zgui_ui::prelude::*;

use super::library::title;
use super::outbox::{self, OutboxProps};
use super::parts::*;
use super::platform::{self, Picked};
use super::{State, icons, in_background};
use crate::core::draft::{self, Draft};
use crate::core::link::Link;
use crate::core::recipe::{self, Recipe};
use crate::core::sort::{self, Choice, Unsure};
use crate::core::{FileKind, Frame, http, photo, scan, web};

mod browser;
mod editor;
mod import;
mod pictures;
mod transfer;

pub use browser::RecipesPageProps;
pub use import::{AddRecipeSheetProps, import};
pub use pictures::PictureSheetProps;
pub use transfer::refresh;

use browser::{RecipePageProps, all_tags};
use editor::EditPageProps;
use import::{READ, SidesPageProps};
use pictures::{MealsProps, PictureProps, RecipeCardProps, FETCH, keep, kept_file, made, photos, send_picture};
use transfer::{delete, save_recipe};

const FOLDER: &str = "RECIPES";
/// Longest side of a scan's preview, px: enough to read it by.
const SCAN_SIDE: u32 = 1400;

/// A picture not sent yet, made for the frame's screen.
#[derive(Clone)]
pub struct Waiting {
    file: String,
    jpeg: Arc<Vec<u8>>,
}

/// A photo of one side of a recipe: itself, and a smaller one to show.
#[derive(Clone)]
struct Side {
    photo: Arc<Picked>,
    file: String,
    ratio: f32,
}

#[derive(Clone, Copy)]
pub struct Recipes {
    /// The recipe files; `None` until listed.
    files: RwSignal<Option<Vec<String>>>,
    /// What they say, once read.
    read: RwSignal<HashMap<String, Recipe>>,
    /// The pictures in the folder (`<recipe>.jpg`, `<recipe>_2.jpg`).
    pictures: RwSignal<Vec<String>>,
    /// Changes when a picture arrives here.
    kept: RwSignal<u64>,
    tag: RwSignal<String>,
    search: RwSignal<Option<String>, LocalStorage>,
    /// The one opened.
    open: RwSignal<Option<String>>,
    /// The sheets: ways to add one, and to take a photo of the meal.
    pub(super) adding: RwSignal<bool, LocalStorage>,
    pasting: RwSignal<bool, LocalStorage>,
    pasted: RwSignal<String, LocalStorage>,
    picturing: RwSignal<bool, LocalStorage>,
    /// The recipe being written: its file on the frame ("" for a new one).
    editing: RwSignal<Option<String>>,
    /// Changes when the editor is to show another recipe.
    fields: RwSignal<Recipe>,
    /// Pictures to send once the recipe is saved.
    waiting: RwSignal<Vec<Waiting>>,
    /// The photos it is read from; whether they are still being taken, and
    /// what is read off them at the moment.
    sides: RwSignal<Vec<Side>>,
    taking: RwSignal<bool>,
    reading: RwSignal<Option<String>>,
    scan_progress: RwSignal<(String, Option<f64>)>,
    /// Lines of it that may be misread.
    doubts: RwSignal<Vec<Unsure>>,
}

impl Recipes {
    pub(super) fn new() -> Self {
        Recipes {
            files: RwSignal::new(None),
            read: RwSignal::new(HashMap::new()),
            pictures: RwSignal::new(Vec::new()),
            kept: RwSignal::new(0),
            tag: RwSignal::new(String::new()),
            search: RwSignal::new_local(None),
            open: RwSignal::new(None),
            adding: RwSignal::new_local(false),
            pasting: RwSignal::new_local(false),
            pasted: RwSignal::new_local(String::new()),
            picturing: RwSignal::new_local(false),
            editing: RwSignal::new(None),
            fields: RwSignal::new(Recipe::default()),
            waiting: RwSignal::new(Vec::new()),
            sides: RwSignal::new(Vec::new()),
            taking: RwSignal::new(false),
            reading: RwSignal::new(None),
            scan_progress: RwSignal::new((String::new(), None)),
            doubts: RwSignal::new(Vec::new()),
        }
    }

    pub fn forget_frame(self) {
        FETCH.fetch_add(1, Ordering::Relaxed);
        self.files.set(None);
        self.read.set(HashMap::new());
        self.pictures.set(Vec::new());
        self.open.set(None);
        // One not saved yet belongs to no frame.
        if self.editing.get_untracked().is_some_and(|file| !file.is_empty()) {
            self.editing.set(None);
        }
    }

    pub fn deep(self) -> bool {
        self.open.get().is_some() || self.editing.get().is_some() || self.taking.get()
    }

    /// One page back, if there is one.
    pub fn back(self) -> bool {
        if self.taking.get_untracked() {
            self.stop_reading();
        } else if self.editing.get_untracked().is_some() {
            self.editing.set(None);
        } else if self.open.get_untracked().is_some() {
            self.open.set(None);
        } else {
            return false;
        }
        true
    }

    /// Open the editor on `r`, the frame's file `name` ("" for a new one).
    fn edit(self, name: String, r: Recipe, waiting: Vec<Waiting>) {
        self.drop_sides();
        self.waiting.set(waiting);
        self.fields.set(r);
        self.editing.set(Some(name));
    }

    fn drop_sides(self) {
        self.taking.set(false);
        self.doubts.set(Vec::new());
        for side in self.sides.get_untracked() {
            let _ = std::fs::remove_file(side.file);
        }
        self.sides.set(Vec::new());
    }

    /// Leave the photos of a recipe, or only stop reading them.
    fn stop_reading(self) {
        if self.reading.get_untracked().is_some() {
            READ.fetch_add(1, Ordering::Relaxed);
            self.scan_progress.set(("Stopping...".into(), None));
        } else {
            self.drop_sides();
        }
    }

    /// The pictures of `file`, in order.
    fn pictures_of(self, file: &str) -> Vec<String> {
        self.pictures.with(|all| all.iter().filter(|p| recipe::picture_of(file, p)).cloned().collect())
    }
}

/// The pages of one recipe, over whatever tab is open: the one opened, the
/// editor, and the photos to read one from.
#[component]
pub fn RecipePages() -> impl IntoView {
    let m = State::current().recipes;
    view! {
        if move || m.open.get().is_some() { RecipePage() }
        if move || m.editing.get().is_some() { EditPage() }
        if move || m.taking.get() { SidesPage() }
    }
}
