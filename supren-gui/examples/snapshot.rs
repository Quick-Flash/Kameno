/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Renders the app offscreen and saves one frame as a PNG.
//!
//! No window opens: the headless platform runs the real frame loop and the
//! wgpu renderer draws into a texture. The device service runs for real, so a
//! connected radio shows its live data.
//!
//! ```text
//! cargo run -p supren-gui --profile gui-debug --example snapshot -- dashboard out.png 4
//! ```
//! Arguments: page (dashboard, settings, files, logs, build), output path,
//! seconds to run before the capture, `sample` to feed sample data instead
//! of looking for a radio (or `radio`), and an `xtask` command to run.
//!
//! `SNAP_INPUT` scripts input halfway through, comma separated:
//! `ctrl+k`, `type:text`, `enter`, `click:x;y`, `drag:x;y;path|path` (enter),
//! `leave`, `drop:x;y;path|path`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use zgui::geom::{DevicePx, Size};
use zgui::platform::{Surface, SurfaceEvent};
use zgui::prelude::*;
use zgui::render::{RenderTarget, Renderer};
use zgui::runtime::AppError;
use zgui_platform_headless::Harness;
use zgui_render_wgpu::renderer::readback::Pixels;
use zgui_render_wgpu::renderer::shared::SharedGraphics;
use zgui_render_wgpu::{WgpuRenderer, wgpu};

/// Draws through a wgpu renderer and keeps the last presented frame.
struct Grab {
    inner: WgpuRenderer,
    last: Rc<RefCell<Option<Pixels>>>,
}

impl Renderer for Grab {
    fn capabilities(&self) -> zgui::render::RenderCapabilities {
        self.inner.capabilities()
    }
    fn configure(&mut self, target: RenderTarget) {
        self.inner.configure(target);
    }
    fn target(&self) -> Option<RenderTarget> {
        self.inner.target()
    }
    fn draw(
        &mut self,
        scene: &zgui::scene::Scene,
        damage: &zgui::bits::DamageSet,
    ) -> zgui::render::FrameOutcome {
        let outcome = self.inner.draw(scene, damage);
        if let Some(pixels) = self.inner.read_presented() {
            *self.last.borrow_mut() = Some(pixels);
        }
        outcome
    }
    fn register_external(
        &mut self,
        texture: zgui::render::ExternalTexture,
    ) -> zgui::render::TextureHandle {
        self.inner.register_external(texture)
    }
    fn release_external(&mut self, handle: zgui::render::TextureHandle) {
        self.inner.release_external(handle);
    }
    fn memory(&self) -> zgui::render::MemoryReport {
        self.inner.memory()
    }
    fn vector_status(&self) -> zgui::render::VectorStatus {
        self.inner.vector_status()
    }
    fn shifts_composed_pixels(&self) -> bool {
        self.inner.shifts_composed_pixels()
    }
    fn composed_survives_configure(&self) -> bool {
        self.inner.composed_survives_configure()
    }
    fn shift_composed(&mut self, shift: zgui::render::ScrollShift) {
        self.inner.shift_composed(shift);
    }
    fn texture_sink(&mut self) -> &mut dyn zgui::atlas::TextureSink {
        self.inner.texture_sink()
    }
}

fn page(name: &str) -> supren_gui::Page {
    use supren_gui::Page;
    match name {
        "settings" => Page::Settings,
        "files" => Page::Files,
        "logs" => Page::Logs,
        "build" => Page::Build,
        _ => Page::Dashboard,
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let page = page(&args.next().unwrap_or_default());
    let out = args.next().unwrap_or_else(|| "snapshot.png".into());
    let seconds: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(4);
    let start: supren_gui::Start = if args.next().as_deref() == Some("sample") {
        sample::start
    } else {
        |events| supren_gui::device::Device::spawn(events)
    };
    let run: Option<&'static str> = args.next().map(|c| &*Box::leak(c.into_boxed_str()));

    let last = Rc::new(RefCell::new(None));
    let graphics = SharedGraphics::new();
    let grabbed = last.clone();
    let factory = Box::new(
        move |_surface: &Arc<dyn Surface>,
              target: RenderTarget|
              -> Result<Box<dyn Renderer>, AppError> {
            let mut inner = graphics
                .renderer_offscreen(target, wgpu::TextureFormat::Rgba8UnormSrgb, false)
                .map_err(AppError::GpuUnavailable)?;
            zgui_render_vector_vello::attach(&mut inner, target.size);
            Ok(Box::new(Grab {
                inner,
                last: grabbed.clone(),
            }))
        },
    );

    let runtime = app()
        .with_title("Supren")
        .with_size(supren_gui::WIDTH, supren_gui::HEIGHT)
        .with_stylesheet(supren_gui::SHEET)
        .with_renderer(factory)
        .into_handler(move || supren_gui::root_with(page, start, run))
        .expect("the runtime starts")
        .into_runtime();

    let mut harness = Harness::new(runtime);
    harness.deliver_to_first(SurfaceEvent::Resized(Size::new(
        DevicePx(supren_gui::WIDTH),
        DevicePx(supren_gui::HEIGHT),
    )));
    // Real time passes so the device thread can connect and stream; the
    // harness clock follows it so timers and animations run.
    let step = Duration::from_millis(50);
    let script = std::env::var("SNAP_INPUT").unwrap_or_default();
    let steps = seconds * 20;
    for i in 0..steps {
        if i == steps / 2 {
            for action in script.split(',').filter(|a| !a.is_empty()) {
                input(&mut harness, action);
                for _ in 0..4 {
                    std::thread::sleep(step);
                    harness.advance(step);
                    harness.pump();
                }
            }
        }
        std::thread::sleep(step);
        harness.advance(step);
        harness.pump();
    }

    let pixels = last.borrow_mut().take().expect("a frame was drawn");
    save(&pixels, &out);
    println!("saved {out}");
}

fn input(harness: &mut Harness<zgui::runtime::Runtime>, action: &str) {
    use zgui::geom::Point;
    use zgui::vocab::{
        KeyEvent, KeyState, Modifiers, NamedKey, PhysicalKey, PointerAction, PointerEvent,
        Timestamp,
    };
    let key = |harness: &mut Harness<_>, event: KeyEvent, modifiers: Modifiers| {
        for state in [KeyState::Pressed, KeyState::Released] {
            harness.deliver_to_first(SurfaceEvent::Key {
                state,
                event: event.clone(),
                modifiers,
                timestamp: Timestamp::ORIGIN,
            });
        }
    };
    if let Some(text) = action.strip_prefix("type:") {
        for c in text.chars() {
            key(
                harness,
                KeyEvent::character(c.to_string().as_str()),
                Modifiers::NONE,
            );
        }
    } else if let Some(at) = action.strip_prefix("click:") {
        let (x, y) = at.split_once(';').expect("click:x;y");
        let at = Point::new(
            zgui::geom::CssPx(x.parse().expect("x")),
            zgui::geom::CssPx(y.parse().expect("y")),
        );
        for action in [
            PointerAction::Moved,
            PointerAction::Pressed,
            PointerAction::Released,
        ] {
            harness.deliver_to_first(SurfaceEvent::Pointer {
                action,
                event: PointerEvent::mouse(at),
                modifiers: Modifiers::NONE,
                timestamp: Timestamp::ORIGIN,
            });
        }
    } else if let Some(at) = action.strip_prefix("dblclick:") {
        let (x, y) = at.split_once(';').expect("dblclick:x;y");
        let at = Point::new(
            zgui::geom::CssPx(x.parse().expect("x")),
            zgui::geom::CssPx(y.parse().expect("y")),
        );
        for ms in [0_u64, 120] {
            let time = Timestamp::ORIGIN + std::time::Duration::from_millis(ms);
            for action in [
                PointerAction::Moved,
                PointerAction::Pressed,
                PointerAction::Released,
            ] {
                harness.deliver_to_first(SurfaceEvent::Pointer {
                    action,
                    event: PointerEvent::mouse(at),
                    modifiers: Modifiers::NONE,
                    timestamp: time,
                });
            }
        }
    } else if action == "leave" {
        harness.deliver_to_first(SurfaceEvent::Drag(zgui::platform::DragEvent::Left));
    } else if let Some((verb, spec)) = action
        .strip_prefix("drop:")
        .map(|s| ("drop", s))
        .or_else(|| action.strip_prefix("drag:").map(|s| ("drag", s)))
    {
        let mut parts = spec.splitn(3, ';');
        let mut number = || {
            parts
                .next()
                .and_then(|n| n.parse().ok())
                .expect("drop:x;y;paths")
        };
        let position = Point::new(zgui::geom::CssPx(number()), zgui::geom::CssPx(number()));
        let paths = parts
            .next()
            .unwrap_or_default()
            .split('|')
            .map(std::path::PathBuf::from)
            .collect();
        let event = if verb == "drop" {
            zgui::platform::DragEvent::Dropped { paths, position }
        } else {
            zgui::platform::DragEvent::Entered { paths, position }
        };
        harness.deliver_to_first(SurfaceEvent::Drag(event));
    } else if action == "enter" {
        key(
            harness,
            KeyEvent::named(NamedKey::Enter, PhysicalKey::Unidentified(0)),
            Modifiers::NONE,
        );
    } else if let Some(c) = action.strip_prefix("ctrl+") {
        key(harness, KeyEvent::character(c), Modifiers::CONTROL);
    }
}

fn save(pixels: &Pixels, path: &str) {
    let width = supren_gui::WIDTH as u32;
    let height = (pixels.bytes().len() / 4) as u32 / width;
    let mut bytes = pixels.bytes().to_vec();
    if pixels.is_bgra() {
        for px in bytes.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
    }
    let file = std::fs::File::create(path).expect("output file");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("png header");
    writer.write_image_data(&bytes).expect("png data");
}

/// Plausible data for checking layouts without a radio.
mod sample {
    use supren_gui::device::{Device, Event, Frame, Level, LogLine, Status, TaskStat, Telemetry};
    use supren_protocol::messages::HelloInfo;
    use supren_protocol::messages::MessageType;

    pub fn start(events: Box<dyn Fn(Event) + Send>) -> Device {
        std::thread::spawn(move || {
            events(Event::Status(Status::Connected {
                port: "/dev/ttyACM1".into(),
                info: HelloInfo {
                    protocol_version: 1,
                    device_id: 0x5355_5052,
                    fw_version: 0x0001_0000,
                    schema_hash: 0x9c41_7e02,
                },
            }));
            for i in 0..240_u32 {
                let wave = |phase: f32| ((i as f32 + phase) / 9.0).sin();
                let busy = if (120..140).contains(&i) { 6.0 } else { 0.0 };
                events(Event::Telemetry(Telemetry {
                    uptime_ms: 8_040_000 + i * 500,
                    frame_count: 390_000 + i * 24,
                    load: [10.4 + wave(0.0) + busy, 9.6 + wave(3.0) + busy * 0.5],
                    scheduler: [2.3 + wave(1.0) * 0.2, 1.9 + wave(2.0) * 0.2],
                }));
            }
            let tasks = |runs: u32| {
                [
                    ("display", 0, 4.1, 60, 2100),
                    ("audio", 1, 2.0, 172, 310),
                    ("adc", 1, 1.5, 1000, 20),
                    ("mcp23017", 0, 0.9, 500, 50),
                    ("usb_serial", 0, 0.5, 41, 120),
                    ("cyw43", 0, 0.1, 3, 180),
                    ("rm2_bluetooth", 0, 0.04, 1, 40),
                ]
                .into_iter()
                .map(|(name, core, cpu_pct, rate, poll)| TaskStat {
                    name: name.into(),
                    core,
                    cpu_pct,
                    run_count: rate * runs,
                    missed_deadlines: 0,
                    max_poll_ticks: poll,
                })
                .collect()
            };
            events(Event::Tasks(tasks(100)));
            std::thread::sleep(std::time::Duration::from_secs(1));
            events(Event::Tasks(tasks(101)));
            let lines = [
                (
                    Level::Info,
                    "supren::tasks::storage",
                    "cache loaded, active profile 0",
                ),
                (
                    Level::Info,
                    "supren::tasks::sd_card",
                    "mounted FAT32, 29.7 GB",
                ),
                (
                    Level::Info,
                    "supren::tasks::rm2",
                    "RM2: chip detected after 1 probe(s), loading WiFi/BT firmware",
                ),
                (Level::Warn, "cyw43", "BDC event, incomplete header"),
                (
                    Level::Info,
                    "supren::tasks::rm2",
                    "RM2: firmware loaded, starting BLE advertising",
                ),
                (
                    Level::Info,
                    "supren::tasks::rm2",
                    "RM2: BLE advertising as Supren-Radio",
                ),
                (
                    Level::Error,
                    "supren::tasks::sd_service",
                    "read 0x0004_1a00: CRC mismatch, retrying",
                ),
                (
                    Level::Info,
                    "supren::tasks::sd_service",
                    "retry ok after 1 attempt",
                ),
            ];
            events(Event::Logs(
                lines
                    .into_iter()
                    .enumerate()
                    .map(|(id, (level, module, message))| LogLine {
                        id: id as u64,
                        level,
                        time: format!("{:.6}", id as f32 * 1.7),
                        module: module.into(),
                        message: message.into(),
                    })
                    .collect(),
            ));
        });
        Device::from_fn(answer)
    }

    /// Answers settings requests from the firmware's own descriptors and defaults.
    fn answer(msg_type: MessageType, _payload: &[u8]) -> Result<Vec<Frame>, String> {
        use supren_protocol::codec::*;
        let frame = |msg_type: MessageType, payload: &[u8]| Frame {
            msg_type: msg_type as u8,
            payload: payload.to_vec(),
        };
        let mut buf = [0_u8; 512];
        let descriptors = supren_core::all_setting_descriptors();
        let default = |id: u16| {
            let mut value = [0_u8; 64];
            let n = supren_core::dispatch_get_default(id)?.to_bytes(&mut value);
            Some(value[..n].to_vec())
        };
        let values = |ids: &mut dyn Iterator<Item = u16>| {
            let mut frames = Vec::new();
            for id in ids {
                if let Some(value) = default(id) {
                    let mut chunk = [0_u8; VALUE_CHUNK_MAX_SIZE];
                    let n = encode_value_chunk(&[(id, &value)], &mut chunk);
                    frames.push(frame(MessageType::ValueChunk, &chunk[..n]));
                }
            }
            frames
        };
        let done = |count: u16| {
            let mut buf = [0_u8; 16];
            let n = encode_get_all_done(count, &mut buf);
            Frame {
                msg_type: MessageType::GetAllDone as u8,
                payload: buf[..n].to_vec(),
            }
        };
        Ok(match msg_type {
            MessageType::GetSchemaReq => {
                let mut frames: Vec<Frame> = supren_core::ENTITY_GROUP_NAMES
                    .iter()
                    .map(|(name, group)| {
                        let n = encode_group_info(*group, name, &mut buf);
                        frame(MessageType::GroupInfo, &buf[..n])
                    })
                    .collect();
                for d in descriptors {
                    let n = encode_entity_info(d, &mut buf);
                    frames.push(frame(MessageType::EntityInfo, &buf[..n]));
                }
                frames.push(frame(MessageType::SchemaDone, &[]));
                frames
            }
            MessageType::GetAllSettingsReq => {
                let mut frames = values(&mut descriptors.iter().map(|d| d.id));
                frames.push(done(descriptors.len() as u16));
                frames
            }
            MessageType::GetAllInstancesReq => {
                let profile_group = supren_core::ENTITY_GROUP_NAMES
                    .iter()
                    .find(|(name, _)| *name == "profiles")
                    .map_or(1, |(_, g)| *g);
                let mut frames = Vec::new();
                for instance in 0..3 {
                    let n = encode_instance_context(profile_group, instance, &mut buf);
                    frames.push(frame(MessageType::InstanceContext, &buf[..n]));
                    frames.extend(values(
                        &mut descriptors
                            .iter()
                            .filter(|d| d.entity_group == profile_group)
                            .map(|d| d.id),
                    ));
                }
                frames.push(done(0));
                frames
            }
            MessageType::FileListReq => {
                let entries: [(&str, bool, u32); 8] = [
                    ("countdown", true, 0),
                    ("armed.wav", false, 99_328),
                    ("disarmed.wav", false, 104_448),
                    ("final_lap.wav", false, 226_304),
                    ("lap_beep.wav", false, 38_912),
                    ("low_battery.wav", false, 167_936),
                    ("start_tone.wav", false, 421_888),
                    ("theme_loop.wav", false, 10_276_864),
                ];
                let mut frames: Vec<Frame> = entries
                    .iter()
                    .enumerate()
                    .map(|(i, (name, dir, size))| {
                        let n = encode_file_entry(i as u16, *dir, *size, name, &mut buf);
                        frame(MessageType::FileEntry, &buf[..n])
                    })
                    .collect();
                let n = encode_file_list_done(entries.len() as u16, false, 0, &mut buf);
                frames.push(frame(MessageType::FileListDone, &buf[..n]));
                frames
            }
            _ => return Err("not answered by the sample".into()),
        })
    }
}
