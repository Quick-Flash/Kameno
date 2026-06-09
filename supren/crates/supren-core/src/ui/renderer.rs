/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use core::mem;

use embassy_time::Instant;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::primitives::Rectangle;
use matrix_gui::prelude::*;
use task_runtime::cpu_monitor::CpuStats;

use crate::io::{ButtonAction, UIControls};
use crate::ui::calibration::{CalibrationResult, CalibrationWizard};
use crate::ui::display::{DISPLAY_HEIGHT, DisplayData};
use crate::ui::menu::{MenuAction, MenuState, MenuSystem, handle_ui_controls};
use crate::ui::pages::{about, calibration as page_cal, main_menu, nav_menu, settings, startup};

fn extend_dirty_rows(dirty: &mut Option<(i32, i32)>, rect: Rectangle) {
    let y0 = rect.top_left.y;
    let y1 = y0 + rect.size.height as i32;
    *dirty = Some(match *dirty {
        Some((lo, hi)) => (lo.min(y0), hi.max(y1)),
        None => (y0, y1),
    });
}

pub struct UiRenderer<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize> {
    menu_system: MenuSystem,
    calib_wizard: Option<CalibrationWizard>,
    menu_focus: FocusState<8>,
    last_status: Option<(u16, ButtonAction)>,
    buffer_page_kind: [Option<mem::Discriminant<MenuState>>; 2],
    // Per-buffer flag: set when focus moves on the Menu page so both buffers
    // get their rows transmitted once before going idle again.
    focus_force: [bool; 2],
    pending_calib_result: Option<CalibrationResult>,
    startup_instant: Instant,

    mm_rs_a: [RenderState; main_menu::REGIONID_COUNT],
    mm_rs_b: [RenderState; main_menu::REGIONID_COUNT],
    cal_rs_a: [RenderState; page_cal::REGIONID_COUNT],
    cal_rs_b: [RenderState; page_cal::REGIONID_COUNT],
    set_rs_a: [RenderState; settings::REGIONID_COUNT],
    set_rs_b: [RenderState; settings::REGIONID_COUNT],
    abt_rs_a: [RenderState; about::REGIONID_COUNT],
    abt_rs_b: [RenderState; about::REGIONID_COUNT],
    mn_rs_a: [RenderState; nav_menu::REGIONID_COUNT],
    mn_rs_b: [RenderState; nav_menu::REGIONID_COUNT],
}

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize>
    UiRenderer<TASKS, CORES, N2, N3>
{
    pub fn new() -> Self {
        Self {
            menu_system: MenuSystem::new(),
            calib_wizard: None,
            menu_focus: FocusState::new(),
            last_status: None,
            buffer_page_kind: [None, None],
            focus_force: [false, false],
            pending_calib_result: None,
            startup_instant: Instant::now(),

            mm_rs_a: RenderState::new_array(),
            mm_rs_b: RenderState::new_array(),
            cal_rs_a: RenderState::new_array(),
            cal_rs_b: RenderState::new_array(),
            set_rs_a: RenderState::new_array(),
            set_rs_b: RenderState::new_array(),
            abt_rs_a: RenderState::new_array(),
            abt_rs_b: RenderState::new_array(),
            mn_rs_a: RenderState::new_array(),
            mn_rs_b: RenderState::new_array(),
        }
    }

    /// Process one frame of input. Call once per frame before `render`.
    pub fn handle_input(&mut self, controls: UIControls) {
        let prev_page = self.menu_system.current_page;
        match handle_ui_controls(&mut self.menu_system, controls) {
            MenuAction::FocusNext if self.menu_focus.focus_next() => {
                self.focus_force = [true, true];
            }
            MenuAction::FocusPrev if self.menu_focus.focus_prev() => {
                self.focus_force = [true, true];
            }
            MenuAction::FocusTrigger => {
                self.menu_focus.trigger_focus();
                self.focus_force = [true, true];
            }
            _ => {}
        }
        // Clear focus when entering the Menu page so highlight starts at item 0.
        if matches!(self.menu_system.current_page, MenuState::Menu)
            && !matches!(prev_page, MenuState::Menu)
        {
            self.menu_focus.clear_focus();
        }
    }

    /// Feed a raw IO sample to the calibration wizard if one is active.
    pub fn feed_raw_io(&mut self, sample: u32) {
        if let Some(ref mut w) = self.calib_wizard {
            w.update(sample);
        }
    }

    /// Drive menu transitions and calibration wizard lifecycle. Call once per frame.
    pub fn update(&mut self, startup_time_ms: u64) {
        self.menu_system.transition(startup_time_ms);

        match self.menu_system.current_page {
            MenuState::Calibration => {
                if self.calib_wizard.is_none() {
                    self.calib_wizard = Some(CalibrationWizard::new());
                }
            }
            _ => {
                self.calib_wizard = None;
            }
        }

        if let Some(result) = self.calib_wizard.as_ref().and_then(|w| w.final_result()) {
            self.pending_calib_result = Some(result);
            self.calib_wizard = None;
            self.menu_system.goto_main();
        }
    }

    /// Returns the calibration result if the wizard completed on this update,
    /// consuming it. The caller is responsible for persisting it to flash.
    pub fn take_calib_result(&mut self) -> Option<CalibrationResult> {
        self.pending_calib_result.take()
    }

    /// Render one frame into `fbuf`. Returns the dirty row band `(y0, y1)` that
    /// changed, or `None` if nothing was redrawn (static page, nothing dirty).
    /// `back_is_a` selects which ping-pong buffer is being rendered into, so
    /// per-buffer dirty state is tracked independently.
    #[allow(clippy::too_many_arguments)]
    pub fn render<D: DrawTarget<Color = Rgb565>>(
        &mut self,
        fbuf: &mut D,
        back_is_a: bool,
        data: &DisplayData<N2, N3>,
        cpu_stats: &CpuStats<TASKS, CORES>,
        cpu_stats_updated: bool,
        style: &Style<Rgb565>,
        canvas_color: Rgb565,
        animation_time_ms: u16,
    ) -> Option<(i32, i32)> {
        let back_idx = usize::from(!back_is_a);
        let current_page = self.menu_system.current_page;

        if let MenuState::Startup { .. } = current_page {
            fbuf.clear(canvas_color).ok();
            startup::render(
                fbuf,
                Instant::now().as_micros(),
                self.startup_instant.as_micros(),
                animation_time_ms,
            );
            self.buffer_page_kind[back_idx] = Some(mem::discriminant(&current_page));
            return Some((0, DISPLAY_HEIGHT));
        }

        let page_kind = mem::discriminant(&current_page);
        let needs_full_repaint = self.buffer_page_kind[back_idx] != Some(page_kind);

        // Pre-compute status change and mutate self.last_status before
        // constructing WidgetStates — both borrow different fields of self,
        // but finishing the mutation first keeps the borrow pattern simple.
        let status_changed = if let MenuState::MainMenu = current_page {
            let new_status = (data.target_fps, data.io_state.ui.left);
            if self.last_status != Some(new_status) {
                self.last_status = Some(new_status);
                true
            } else {
                false
            }
        } else {
            false
        };

        let mm_ws_a = WidgetStates::new(&self.mm_rs_a);
        let mm_ws_b = WidgetStates::new(&self.mm_rs_b);
        let cal_ws_a = WidgetStates::new(&self.cal_rs_a);
        let cal_ws_b = WidgetStates::new(&self.cal_rs_b);
        let set_ws_a = WidgetStates::new(&self.set_rs_a);
        let set_ws_b = WidgetStates::new(&self.set_rs_b);
        let abt_ws_a = WidgetStates::new(&self.abt_rs_a);
        let abt_ws_b = WidgetStates::new(&self.abt_rs_b);
        let mn_ws_a = WidgetStates::new(&self.mn_rs_a);
        let mn_ws_b = WidgetStates::new(&self.mn_rs_b);

        let back_page_ws: &WidgetStates = match current_page {
            MenuState::MainMenu => {
                if back_is_a {
                    &mm_ws_a
                } else {
                    &mm_ws_b
                }
            }
            MenuState::Calibration => {
                if back_is_a {
                    &cal_ws_a
                } else {
                    &cal_ws_b
                }
            }
            MenuState::Settings => {
                if back_is_a {
                    &set_ws_a
                } else {
                    &set_ws_b
                }
            }
            MenuState::About => {
                if back_is_a {
                    &abt_ws_a
                } else {
                    &abt_ws_b
                }
            }
            MenuState::Menu => {
                if back_is_a {
                    &mn_ws_a
                } else {
                    &mn_ws_b
                }
            }
            MenuState::Startup { .. } => unreachable!(),
        };

        let mut dirty_rows: Option<(i32, i32)> = None;

        if needs_full_repaint {
            fbuf.clear(canvas_color).ok();
            back_page_ws.force_redraw_all();
            dirty_rows = Some((0, DISPLAY_HEIGHT));
        } else {
            match current_page {
                MenuState::MainMenu => {
                    back_page_ws.force_redraw(main_menu::RegionId::Counter);
                    extend_dirty_rows(&mut dirty_rows, main_menu::COUNTER.rectangle());

                    if cpu_stats_updated {
                        mm_ws_a.force_redraw(main_menu::RegionId::Values);
                        mm_ws_b.force_redraw(main_menu::RegionId::Values);
                        extend_dirty_rows(&mut dirty_rows, main_menu::VALUES.rectangle());
                    }
                    if status_changed {
                        mm_ws_a.force_redraw(main_menu::RegionId::Status);
                        mm_ws_b.force_redraw(main_menu::RegionId::Status);
                        extend_dirty_rows(&mut dirty_rows, main_menu::STATUS.rectangle());
                    }
                }
                MenuState::Calibration => {
                    back_page_ws.force_redraw(page_cal::RegionId::Body);
                    extend_dirty_rows(&mut dirty_rows, page_cal::BODY.rectangle());
                }
                // Menu is mostly static — only transmit when focus moved.
                // Buttons handle their own focused/defocused redraws via
                // prevstate != next_state; we just need dirty_rows set so
                // SPI transmits the changed rows to the panel.
                MenuState::Menu if self.focus_force[back_idx] => {
                    self.focus_force[back_idx] = false;
                    dirty_rows = Some((0, DISPLAY_HEIGHT));
                }
                _ => {}
            }
        }

        {
            let mut ui = Ui::new_fullscreen(fbuf, back_page_ws, style);
            match current_page {
                MenuState::MainMenu => {
                    main_menu::render::<_, TASKS, CORES, N2, N3>(&mut ui, data, cpu_stats);
                }
                MenuState::Calibration => {
                    page_cal::render(&mut ui, self.calib_wizard.as_ref());
                }
                MenuState::Settings => settings::render(&mut ui),
                MenuState::About => about::render(&mut ui),
                MenuState::Menu => {
                    let from = self.menu_system.from_page();
                    if let Some(page) = nav_menu::render(&mut ui, &mut self.menu_focus, from) {
                        self.menu_system.goto_page(page);
                        self.menu_focus.clear_focus();
                    }
                }
                MenuState::Startup { .. } => unreachable!(),
            }
        }

        self.buffer_page_kind[back_idx] = Some(page_kind);

        dirty_rows
    }
}

impl<const TASKS: usize, const CORES: usize, const N2: usize, const N3: usize> Default
    for UiRenderer<TASKS, CORES, N2, N3>
{
    fn default() -> Self {
        Self::new()
    }
}
