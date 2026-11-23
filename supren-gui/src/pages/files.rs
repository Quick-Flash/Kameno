/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The radio's SD card: browse, rename, delete, new folders and uploads.

use std::path::PathBuf;

use zgui::prelude::*;
use zgui::reactive::RenderEffect;
use zgui_ui::prelude::*;

use crate::device::Status;
use crate::files::drive::{self, Update as JobUpdate};
use crate::files::{self, FileEntry};
use crate::icons;
use crate::state::AppState;
use crate::work::off_thread;

/// One upload, as shown in the Transfers panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Transfer {
    pub id: u64,
    pub title: String,
    pub detail: String,
    /// 0.0–1.0, or `None` while the amount is unknown.
    pub progress: Option<f32>,
    pub state: TransferState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferState {
    Queued,
    Running,
    Done,
    Failed,
}

/// Files page state, kept while the app runs.
#[derive(Clone, Copy)]
pub struct FilesState {
    pub dir: RwSignal<String>,
    pub entries: RwSignal<Vec<FileEntry>>,
    /// The folder has more entries than are shown.
    pub truncated: RwSignal<bool>,
    pub loading: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    pub transfers: RwSignal<Vec<Transfer>>,
    next_transfer: StoredValue<u64>,
    /// Hands uploads to the worker thread, once started.
    uploader: StoredValue<Option<std::sync::mpsc::Sender<drive::Job>>>,
}

impl FilesState {
    pub fn new() -> Self {
        Self {
            dir: RwSignal::new(String::new()),
            entries: RwSignal::new(Vec::new()),
            truncated: RwSignal::new(false),
            loading: RwSignal::new(false),
            error: RwSignal::new(None),
            transfers: RwSignal::new(Vec::new()),
            next_transfer: StoredValue::new(1),
            uploader: StoredValue::new(None),
        }
    }

    /// Lists the whole of the current folder.
    fn load(&self, app: AppState) {
        let this = *self;
        let dir = self.dir.get_untracked();
        let device = app.device();
        self.loading.set(true);
        let listed = dir.clone();
        off_thread(
            move || files::list_all(&device, &listed),
            move |listing| {
                // The user may have moved on while this ran.
                if this.dir.get_untracked() != dir {
                    return;
                }
                this.loading.set(false);
                match listing {
                    Ok((mut entries, truncated)) => {
                        entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.cmp(&b.name)));
                        this.error.set(None);
                        this.truncated.set(truncated);
                        this.entries.set(entries);
                    }
                    Err(message) => this.error.set(Some(message)),
                }
            },
        );
    }

    fn open(&self, app: AppState, dir: String) {
        self.dir.set(dir);
        self.entries.set(Vec::new());
        self.load(app);
    }

    /// Runs one change on the radio, then lists the folder again.
    fn change(
        &self,
        app: AppState,
        toasts: Option<zgui_ui::toast::ToastQueue>,
        work: impl FnOnce(&crate::device::Device) -> Result<(), String> + Send + 'static,
    ) {
        let this = *self;
        let device = app.device();
        off_thread(
            move || work(&device),
            move |result| {
                if let Err(message) = result
                    && let Some(toasts) = toasts
                {
                    toasts.push(Toast::new(message).kind(ToastKind::Error));
                }
                this.load(app);
            },
        );
    }

    /// Picks files, converts MP3s, and uploads them into the current folder.
    /// Asks for files, then uploads them.
    fn pick_and_upload(&self, app: AppState) {
        let this = *self;
        spawn_local(async move {
            let picked = blocking(|| {
                rfd::FileDialog::new()
                    .add_filter("Audio", &["wav", "mp3"])
                    .add_filter("All files", &["*"])
                    .pick_files()
            })
            .await;
            if let Some(paths) = picked.filter(|p| !p.is_empty()) {
                this.upload(app, paths);
            }
        });
    }

    /// Whether an upload is queued or running.
    fn uploading(&self) -> bool {
        self.transfers.with(|t| {
            t.iter()
                .any(|t| matches!(t.state, TransferState::Queued | TransferState::Running))
        })
    }

    /// Queues `paths` (files only; folders are skipped) for the current folder.
    /// Uploads share one USB drive mode session, so more can be added at any time.
    pub fn upload(&self, app: AppState, paths: Vec<PathBuf>) {
        let paths: Vec<PathBuf> = paths.into_iter().filter(|p| p.is_file()).collect();
        if paths.is_empty() {
            return;
        }
        let id = self.next_transfer.get_value();
        self.next_transfer.set_value(id + 1);
        let title = match paths.len() {
            1 => paths[0]
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            n => format!("{n} files"),
        };
        self.transfers.update(|list| {
            list.insert(
                0,
                Transfer {
                    id,
                    title,
                    detail: "Queued".into(),
                    progress: None,
                    state: TransferState::Queued,
                },
            );
        });
        let job = drive::Job {
            id,
            dir: self.dir.get_untracked(),
            paths,
        };
        let job = match self.uploader.get_value() {
            Some(tx) => match tx.send(job) {
                Ok(()) => return,
                Err(failed) => failed.0,
            },
            None => job,
        };
        // First upload, or the worker stopped: start it.
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(job);
        self.uploader.set_value(Some(tx));
        let this = *self;
        let device = app.device();
        let ui = ui();
        std::thread::spawn(move || {
            drive::worker(device, rx, move |id, update| {
                ui.post(move || this.report(app, id, update));
            });
        });
    }

    fn report(&self, app: AppState, id: u64, update: JobUpdate) {
        let finished = matches!(update, JobUpdate::Done(_) | JobUpdate::Failed(_));
        self.transfers.update(|list| {
            let Some(t) = list.iter_mut().find(|t| t.id == id) else {
                return;
            };
            match update {
                JobUpdate::Progress { detail, progress } => {
                    t.detail = detail;
                    t.progress = progress;
                    t.state = TransferState::Running;
                }
                JobUpdate::Done(count) => {
                    t.detail = match count {
                        1 => "Uploaded".into(),
                        n => format!("Uploaded {n} files"),
                    };
                    t.progress = Some(1.0);
                    t.state = TransferState::Done;
                }
                JobUpdate::Failed(message) => {
                    t.detail = message;
                    t.state = TransferState::Failed;
                }
            }
        });
        if finished && !self.uploading() {
            self.load(app);
        }
    }
}

#[component]
pub fn Files() -> impl IntoView {
    let app = expect_context::<AppState>();
    let state = expect_context::<FilesState>();
    let connected = move || matches!(app.status.get(), Status::Connected { .. });

    // List the folder whenever the radio (re)connects.
    let loader = RenderEffect::new(move |_| {
        if connected() {
            state.load(app);
        }
    });
    on_cleanup_local(move || drop(loader));

    view! {
        scroll(class = "page") {
            row(class = "content files") {
                column(class = "files__main") {
                    Toolbar()
                    if move || matches!(app.status.get(), Status::Connected { .. }) {
                        Listing()
                        DropZone()
                    } else {
                        column(class = "card empty") {
                            text(class = "empty__title") {"Connect the radio to browse its SD card"}
                        }
                    }
                }
                Transfers()
            }
        }
    }
}

#[component]
fn Toolbar() -> impl IntoView {
    let app = expect_context::<AppState>();
    let state = expect_context::<FilesState>();
    let toasts = use_toaster();
    let new_folder = RwSignal::new_local(false);
    let folder_name = RwSignal::new_local(String::new());
    let crumbs_of = |dir: &str| {
        let mut out = vec![("SD".to_string(), String::new())];
        let mut path = String::new();
        for part in dir.split('/').filter(|p| !p.is_empty()) {
            path = files::join(&path, part);
            out.push((part.to_string(), path.clone()));
        }
        out
    };
    let create = move || {
        let name = folder_name.get_untracked().trim().to_string();
        if name.is_empty() {
            return;
        }
        let path = files::join(&state.dir.get_untracked(), &name);
        state.change(app, toasts, move |device| files::mkdir(device, &path));
        new_folder.set(false);
        folder_name.set(String::new());
    };
    let create_click = create;

    view! {
        row(class = "files__bar") {
            row(class = "crumbs", a11y:role = Role::Navigation, a11y:label = "Path") {
                for crumb in move || crumbs_of(&state.dir.get()), key = |c: &(String, String)| c.1.clone() {
                    Crumb(label = crumb.0.clone(), path = crumb.1.clone())
                }
            }
            spacer()
            Dialog(open = new_folder) {
                DialogTrigger(variant = ButtonVariant::Outline) {"New folder"}
                DialogContent {
                    DialogHeader {
                        DialogTitle {"New folder"}
                        DialogDescription {{move || format!("Creates a folder in /{}", state.dir.get())}}
                    }
                    Form(on_submit = UnsyncCallback::new(move |()| create())) {
                        Input(value = folder_name, placeholder = "Folder name", label = "Folder name")
                    }
                    DialogFooter {
                        DialogClose(variant = ButtonVariant::Outline) {"Cancel"}
                        Button(on:click = move |_| create_click()) {"Create"}
                    }
                }
            }
            Button(
                disabled = Signal::derive_local(move || !matches!(app.status.get(), Status::Connected { .. })),
                on:click = move |_| state.pick_and_upload(app)
            ) {
                vector(class = "btn-icon", prop:svg = icons::UPLOAD)
                text {"Upload…"}
            }
        }
        if move || state.error.get().is_some() {
            Alert(variant = AlertVariant::Destructive) {
                AlertTitle {"Cannot read the SD card"}
                AlertDescription {{move || state.error.get().unwrap_or_default()}}
            }
        }
    }
}

#[component]
fn Crumb(label: String, path: String) -> impl IntoView {
    let app = expect_context::<AppState>();
    let state = expect_context::<FilesState>();
    let root = path.is_empty();
    let path = StoredValue::new(path);
    let current = move || state.dir.with(|d| path.with_value(|p| d == p));
    view! {
        if move || !root {
            text(class = "muted") {"/"}
        }
        control(
            class = "crumb",
            class:crumb-on = current,
            a11y:role = Role::Link,
            on:click = move |_| state.open(app, path.get_value())
        ) {{label}}
    }
}

#[component]
fn Listing() -> impl IntoView {
    let state = expect_context::<FilesState>();
    view! {
        column(class = "card files__table") {
            row(class = "tr tr-head file-head") {
                text(style:flex = "1 1 0") {"Name"}
                text(class = "td-num", style:flex = "0 0 100px") {"Size"}
                text(style:flex = "0 0 120px") {"Type"}
                box(style:flex = "0 0 76px")
            }
            for entry in move || state.entries.get(), key = |e: &FileEntry| (e.name.clone(), e.is_dir, e.size) {
                FileRow(entry = entry)
            }
            if move || state.entries.with(Vec::is_empty) && !state.loading.get() && state.error.get().is_none() {
                text(class = "muted", style:padding = "16px 14px") {"This folder is empty."}
            }
            if move || state.loading.get() {
                row(style:padding = "12px 14px", style:gap = "8px", style:align-items = "center") {
                    Spinner(label = "Loading")
                    text(class = "muted") {"Reading the folder…"}
                }
            }
            if move || state.truncated.get() && !state.loading.get() {
                text(class = "muted small", style:padding = "10px 14px") {
                    {format!("Showing the first {} entries of this folder.", files::FOLDER_LIMIT)}
                }
            }
        }
    }
}

#[component]
fn FileRow(entry: FileEntry) -> impl IntoView {
    let app = expect_context::<AppState>();
    let state = expect_context::<FilesState>();
    let path = StoredValue::new(files::join(&state.dir.get_untracked(), &entry.name));
    let toasts = StoredValue::new_local(use_toaster());
    let renaming = RwSignal::new_local(false);
    let new_name = RwSignal::new_local(entry.name.clone());
    let deleting = RwSignal::new_local(false);
    let is_dir = entry.is_dir;

    let rename = move || {
        let name = new_name.get_untracked().trim().to_string();
        renaming.set(false);
        if name.is_empty() {
            return;
        }
        let to = files::join(&state.dir.get_untracked(), &name);
        let from = path.get_value();
        state.change(app, toasts.get_value(), move |device| {
            files::rename(device, &from, &to)
        });
    };
    let delete = move || {
        let path = path.get_value();
        state.change(app, toasts.get_value(), move |device| {
            files::delete(device, &path)
        });
    };
    let (icon, kind) = if entry.is_dir {
        (icons::FOLDER, "Folder".to_string())
    } else {
        let ext = entry
            .name
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_uppercase())
            .unwrap_or_default();
        (
            if ext == "WAV" || ext == "MP3" {
                icons::AUDIO
            } else {
                icons::FILE
            },
            if ext.is_empty() { "File".into() } else { ext },
        )
    };
    let name = entry.name.clone();
    let delete_title = StoredValue::new(format!("Delete {}?", entry.name));

    view! {
        row(class = "tr file-row", on:double_click = move |_| if is_dir { state.open(app, path.get_value()) }) {
            row(style:flex = "1 1 0", style:gap = "10px", style:align-items = "center", style:min-width = "0") {
                vector(class = "file-icon", class:file-icon-dir = entry.is_dir, prop:svg = icon)
                text(class = "file-name") {{name}}
            }
            text(class = "td-num", style:flex = "0 0 100px") {{if entry.is_dir { String::new() } else { format_size(entry.size) }}}
            text(class = "muted", style:flex = "0 0 120px") {{kind}}
            row(style:flex = "0 0 76px", style:justify-content = "flex-end", style:gap = "4px") {
                Dialog(open = renaming) {
                    DialogTrigger(variant = ButtonVariant::Ghost, size = ButtonSize::IconSm, a11y:label = "Rename") {
                        vector(class = "btn-icon", prop:svg = icons::PENCIL)
                    }
                    DialogContent {
                        DialogHeader {
                            DialogTitle {"Rename"}
                        }
                        Form(on_submit = UnsyncCallback::new(move |()| rename())) {
                            Input(value = new_name, label = "New name")
                        }
                        DialogFooter {
                            DialogClose(variant = ButtonVariant::Outline) {"Cancel"}
                            Button(on:click = move |_| rename()) {"Rename"}
                        }
                    }
                }
                AlertDialog(open = deleting) {
                    AlertDialogTrigger(variant = ButtonVariant::Ghost, size = ButtonSize::IconSm, a11y:label = "Delete") {
                        vector(class = "btn-icon", prop:svg = icons::TRASH)
                    }
                    AlertDialogContent(size = AlertDialogSize::Sm) {
                        AlertDialogHeader {
                            AlertDialogTitle {{delete_title.get_value()}}
                            AlertDialogDescription {"It is removed from the radio's SD card. This cannot be undone."}
                        }
                        AlertDialogFooter {
                            AlertDialogCancel {"Keep it"}
                            AlertDialogAction(variant = ButtonVariant::Destructive, on:click = move |_| delete()) {"Delete"}
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn DropZone() -> impl IntoView {
    let state = expect_context::<FilesState>();
    let target = move || {
        let dir = state.dir.get();
        if dir.is_empty() {
            "/".to_string()
        } else {
            format!("/{dir}")
        }
    };
    view! {
        row(class = "dropzone") {
            vector(class = "dropzone__icon", prop:svg = icons::UPLOAD)
            column(style:gap = "2px") {
                text(style:font-weight = "500") {{move || {
                    if state.uploading() {
                        format!("Drop more files to add them to the upload into {}", target())
                    } else {
                        format!("Drop files anywhere to upload to {}", target())
                    }
                }}}
                text(class = "muted small") {"MP3 files convert to 44.1 kHz WAV, sector-aligned, before upload."}
            }
        }
    }
}

#[component]
fn Transfers() -> impl IntoView {
    let state = expect_context::<FilesState>();
    let app = expect_context::<AppState>();
    let toasts = use_toaster();
    let drive_mode = move || {
        let device = app.device();
        off_thread(
            move || files::set_drive_mode(&device, true),
            move |result| {
                if let (Err(e), Some(toasts)) = (result, toasts) {
                    toasts.push(Toast::new(e).kind(ToastKind::Error));
                }
            },
        );
    };
    let leave = move || {
        let device = app.device();
        off_thread(move || drive::switch_back(&device), |_| {});
    };
    view! {
        column(class = "card transfers") {
            row(class = "card__head") {
                text(class = "caption") {"TRANSFERS"}
                spacer()
                if move || state.transfers.with(|t| t.iter().any(|t| matches!(t.state, TransferState::Done | TransferState::Failed))) {
                    Button(
                        variant = ButtonVariant::Ghost,
                        size = ButtonSize::Xs,
                        on:click = move |_| state.transfers.update(|t| t.retain(|t| matches!(t.state, TransferState::Queued | TransferState::Running)))
                    ) {"Clear done"}
                }
            }
            for transfer in move || state.transfers.get(), key = |t: &Transfer| t.id {
                TransferRow(id = transfer.id)
            }
            if move || state.transfers.with(Vec::is_empty) {
                text(class = "muted small") {"Uploads appear here. MP3 files are converted to 44.1 kHz WAV, sector-aligned, before they are copied."}
            }
            column(class = "transfers__drive") {
                text(class = "caption") {"USB DRIVE MODE"}
                text(class = "muted small") {"Mounts the SD card on this computer for large copies. The radio pauses its tasks until it leaves drive mode. Uploads switch in and out on their own."}
                row(style:gap = "8px") {
                    Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, on:click = move |_| drive_mode()) {"Enter"}
                    Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, on:click = move |_| leave()) {"Leave"}
                }
            }
        }
    }
}

#[component]
fn TransferRow(id: u64) -> impl IntoView {
    let state = expect_context::<FilesState>();
    let transfer = Memo::new(move |_| {
        state
            .transfers
            .with(|t| t.iter().find(|t| t.id == id).cloned())
    });
    let field =
        move |f: fn(&Transfer) -> String| move || transfer.get().map(|t| f(&t)).unwrap_or_default();
    let color = move || {
        transfer.get().map(|t| match t.state {
            TransferState::Queued => "#8a93a3".to_string(),
            TransferState::Running => "#6aa8ff".to_string(),
            TransferState::Done => "#3fd69a".to_string(),
            TransferState::Failed => "#ff7a7a".to_string(),
        })
    };
    let width = move || {
        transfer
            .get()
            .map(|t| format!("{:.0}%", t.progress.unwrap_or(0.15) * 100.0))
    };
    view! {
        column(class = "transfer") {
            row(style:align-items = "center", style:gap = "8px") {
                text(class = "file-name", style:font-weight = "500") {{field(|t| t.title.clone())}}
                spacer()
                text(class = "mono small", style:color = color) {{field(|t| match t.state {
                    TransferState::Queued => "queued".into(),
                    TransferState::Running => t.progress.map_or("…".into(), |p| format!("{:.0}%", p * 100.0)),
                    TransferState::Done => "done".into(),
                    TransferState::Failed => "failed".into(),
                })}}
            }
            text(class = "muted small") {{field(|t| t.detail.clone())}}
            box(class = "bar") {
                box(class = "bar__fill", style:width = width, style:background-color = color)
            }
        }
    }
}

fn format_size(bytes: u32) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.0} KB", f64::from(bytes) / 1024.0),
        _ => format!("{:.1} MB", f64::from(bytes) / 1_048_576.0),
    }
}
