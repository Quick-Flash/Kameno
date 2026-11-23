# supren-gui

Desktop app for the Supren radio: live dashboard, settings, SD card files,
defmt logs, and firmware builds. Built on [zgui](https://github.com/Quick-Flash/zgui)
(fork of zortax/zgui) with `zgui-ui` components and `zgui-terminal`.

```sh
cargo xtask run-gui-debug      # or run-gui-release
```

## Pages

| Page | What it does |
|---|---|
| Dashboard | Uptime, display fps, load per core with scheduler share, a 5-minute CPU chart, task table, memory use from the last build, recent log lines |
| Settings | Every setting the radio reports, with a typed control. Edits are drafts until **Apply to radio**. Profiles, the active profile, calibration |
| Files | Browse the SD card, new folder, rename, delete. Drop files on any page (an overlay shows while dragging), or use **Upload**: MP3s convert to WAV and copy through USB drive mode on their own. Uploads queue and share one drive-mode session |
| Logs | defmt logs decoded with the newest firmware ELF in `target/`. Level and module filters, search, follow, pause, save |
| Build | Firmware build and flash, the repository checks, each job in a real terminal with stage tracking and a warnings/errors list |

**Ctrl K** opens a palette with every page, action and setting. Keys **1–5** switch pages.

## Architecture

- `device/`: one thread owns the serial port. It finds the radio (or the
  BOOTSEL drive), does the handshake, streams logs, polls telemetry and task
  stats, and runs page requests one at a time on the same connection. Pages
  call `Device::request` from `blocking`; nothing else opens the port.
- `state.rs`: app-wide signals the service feeds through `ui().post`.
- `settings/`, `files/`, `jobs/`: the data and protocol work for each page,
  without UI. `settings::model` and `jobs::output` have unit tests.
- `pages/`: one module per page; `shell.rs` is the sidebar, header and keys;
  `palette.rs` is Ctrl K.
- `theme.rs`: colours, the app style sheet, and the `zgui-ui` token overrides.

Uploads use USB drive mode because the serial protocol has no file write. On
Linux the card is found by its SCSI identity (`Supren` / `SD Card`) and
mounted with `udisksctl`.

## Snapshots

`examples/snapshot.rs` renders the app offscreen (headless platform, real wgpu
renderer) and saves a PNG. No window opens.

```sh
cargo run -p supren-gui --profile gui-debug --example snapshot -- <page> <out.png> [seconds] [sample|radio] [xtask-command]
SNAP_INPUT='ctrl+k,type:vol,enter,click:1260;188' cargo run ... -- dashboard out.png 5 sample
SNAP_INPUT='drag:600;300;/path/a.wav|/path/b.mp3,drop:600;300;/path/a.wav|/path/b.mp3' cargo run ... -- files out.png 4 sample
```

`sample` feeds sample telemetry, logs, files and the firmware's real settings
descriptors, so every page can be checked without a radio.

## Working on the zgui fork

The workspace pins zgui by git rev, currently the head of the fork's
`enlumi/pr-stack` branch (it carries file drop, which `main` lacks), and redirects `zgui-terminal`'s upstream
zgui to the same rev (`[patch."https://github.com/zortax/zgui"]` in the
workspace `Cargo.toml`). Bump both revs together. To build against a local
checkout, point both sources at it with `path` patches in your own
`~/.cargo/config.toml` (`[patch."https://github.com/Quick-Flash/zgui"]` for
`zgui`, `zgui-ui`, `zgui-ui-tokens`, and the zortax section for `zgui`,
`zgui-css`, `zgui-interned`), so only one copy is built.
