/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Two-ink fluid background: each stick drags a nozzle that flings its own
//! colored ink into a coarse stable-fluids grid (advect, project, vorticity
//! confinement). Inks swirl and blend by ratio where they meet. The grid is
//! upscaled per strip with bilinear interpolation and ordered dithering.

use crate::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH};
use supren_no_panic::no_panic;
use supren_render::PixelRow;

/// Grid cell size in screen pixels. Must divide both display dimensions.
pub const CELL: usize = 10;
const GW: usize = DISPLAY_WIDTH as usize / CELL;
const GH: usize = DISPLAY_HEIGHT as usize / CELL;
const N: usize = GW * GH;
const CELL_F: f32 = CELL as f32;

// Tunables are in screen pixels / seconds so they look the same at any CELL.
const NOZZLE_R_PX: f32 = 22.0;
/// Nozzle speeds below this count as idle.
const MIN_FLING_PX: f32 = 20.0;
/// Nozzle speed that gives full ink rate; faster moves are clamped.
const MAX_FLING_PX: f32 = 1000.0;
/// Fluid velocity per unit of nozzle velocity.
const FLING_GAIN: f32 = 6.5;
const JET_GRIP: f32 = 0.6;
const DYE_RATE: f32 = 14.0;
const IDLE_DYE_RATE: f32 = 1.0;
const IDLE_SPEED_PX: f32 = 30.0;
const DYE_FADE: f32 = 0.15;
const VEL_FADE: f32 = 0.05;
const VORTICITY: f32 = 6.0;
/// Ink spread in cells²/s; blends the two inks where they touch.
const DYE_DIFFUSE: f32 = 3.0;
const PRESSURE_ITERS: usize = 8;

// Colors as 0..1 RGB. Background stays dark so white menu text reads.
const BG: [f32; 3] = [0.02, 0.02, 0.06];
/// Fire (stick 1) and ice (stick 2).
const INK: [[f32; 3]; 2] = [[0.05, 1.0, 0.1], [0.04, 0.18, 1.0]];
/// Share of an even fire/ice mix added to the flash hue, so a flash whose
/// inks have fully burned away still has a color (the even-mix magenta).
const FUSE_BIAS: f32 = 0.05;
/// How far the flash is lifted toward white, so edges stand apart from both inks.
const FUSE_WHITE: f32 = 0.3;
/// Flash amount at which it reaches half strength.
const FUSE_K: f32 = 0.15;
/// Fraction of the fire/ice overlap burned per second.
const BURN_RATE: f32 = 5.0;
/// Flash produced per unit of ink burned.
const FLASH_GAIN: f32 = 8.0;
/// Flash fades much faster than ink so it reads as a flare.
const FLASH_FADE: f32 = 2.5;
const MAX_BRIGHT: f32 = 1.0;
const SATURATION_K: f32 = 0.3;

const BAYER4: [i32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

// Simulation temporaries are dead before update_colors; cached colors remain
// live only until next step. Both views consist entirely of initialized 32-bit
// scalar bits with identical size/alignment and no invalid bit patterns.
union InkScratch {
    tmp: [[f32; N]; 3],
    rgb: [[i32; 3]; N],
}

pub struct Ink {
    u: [f32; N],
    v: [f32; N],
    /// Fire, ice, and the white-hot flash where they burn each other off.
    dye: [[f32; N]; 3],
    p: [f32; N],
    /// Simulation work arrays / 16.16 cached RGB444 channel values.
    scratch: InkScratch,
    prev_nozzles: [Option<(f32, f32)>; 2],
}

#[inline]
#[no_panic]
fn idx(i: usize, j: usize) -> usize {
    j * GW + i
}

/// Bilinear sample position (clamped to cell centers), computed once and
/// reused for every field sampled at the same point.
#[derive(Clone, Copy)]
struct Sample {
    k: usize,
    fx: f32,
    fy: f32,
}

impl Sample {
    #[inline(always)]
    #[no_panic]
    fn at(x: f32, y: f32) -> Self {
        let x = x.clamp(0.0, (GW - 1) as f32);
        let y = y.clamp(0.0, (GH - 1) as f32);
        let i0 = (x as usize).min(GW - 2);
        let j0 = (y as usize).min(GH - 2);
        Self {
            k: idx(i0, j0),
            fx: x - i0 as f32,
            fy: y - j0 as f32,
        }
    }

    #[inline(always)]
    #[no_panic]
    fn of(self, f: &[f32; N]) -> f32 {
        let k = self.k;
        let a = f[k] + (f[k + 1] - f[k]) * self.fx;
        let b = f[k + GW] + (f[k + GW + 1] - f[k + GW]) * self.fx;
        a + (b - a) * self.fy
    }
}

/// Reads `f[k]` without a bounds check.
///
/// # Safety
/// `k < N`. Every index `for_each_cell` hands to its callback satisfies this.
#[inline(always)]
#[no_panic]
unsafe fn get(f: &[f32; N], k: usize) -> f32 {
    unsafe { *f.get_unchecked(k) }
}

/// Mutable reference to `f[k]` without a bounds check.
///
/// # Safety
/// `k < N`, as for [`get`].
#[inline(always)]
#[no_panic]
unsafe fn get_mut(f: &mut [f32; N], k: usize) -> &mut f32 {
    unsafe { f.get_unchecked_mut(k) }
}

/// Calls `f(k, left, right, down, up)` for every cell, where neighbors past
/// an edge clamp to the cell itself. Interior cells skip the clamping. All
/// five indices are always below `N`.
#[inline(always)]
#[no_panic]
fn for_each_cell(mut f: impl FnMut(usize, usize, usize, usize, usize)) {
    for j in 0..GH {
        let row = j * GW;
        let down = if j == 0 { 0 } else { GW };
        let up = if j == GH - 1 { 0 } else { GW };
        f(row, row, row + 1, row - down, row + up);
        for k in row + 1..row + GW - 1 {
            f(k, k - 1, k + 1, k - down, k + up);
        }
        let k = row + GW - 1;
        f(k, k - 1, k, k - down, k + up);
    }
}

impl Ink {
    /// Initialize final shared storage without constructing whole stack value.
    /// Caller owns aligned, writable storage containing no live Ink.
    #[no_panic]
    pub(crate) unsafe fn init_in_place(destination: *mut Self) {
        unsafe {
            core::ptr::addr_of_mut!((*destination).u).write_bytes(0, 1);
            core::ptr::addr_of_mut!((*destination).v).write_bytes(0, 1);
            core::ptr::addr_of_mut!((*destination).dye).write_bytes(0, 1);
            core::ptr::addr_of_mut!((*destination).p).write_bytes(0, 1);
            core::ptr::addr_of_mut!((*destination).scratch).write_bytes(0, 1);
            core::ptr::addr_of_mut!((*destination).prev_nozzles).write([None; 2]);
        }
    }

    #[no_panic]
    pub const fn new() -> Self {
        Self {
            u: [0.0; N],
            v: [0.0; N],
            dye: [[0.0; N]; 3],
            p: [0.0; N],
            scratch: InkScratch { rgb: [[0; 3]; N] },
            prev_nozzles: [None; 2],
        }
    }

    /// Clears all ink and motion in place (no 30 KB stack temporary), so the
    /// next render shows an empty background.
    #[no_panic]
    pub fn reset(&mut self) {
        self.u.fill(0.0);
        self.v.fill(0.0);
        self.p.fill(0.0);
        for dye in &mut self.dye {
            dye.fill(0.0);
        }
        self.prev_nozzles = [None; 2];
        self.update_colors();
    }

    /// Advances the simulation. `nozzles` are the two ink sources in screen
    /// pixels; ink is flung the way each nozzle moved since the last step.
    // Runs every frame: RAM keeps it off the shared XIP cache.
    #[inline(never)]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    #[no_panic]
    pub fn step(&mut self, dt: f32, nozzles: [(f32, f32); 2]) {
        for (ink, &nozzle) in nozzles.iter().enumerate() {
            let prev = self.prev_nozzles[ink].unwrap_or(nozzle);
            self.inject(ink, dt, prev, nozzle);
            self.prev_nozzles[ink] = Some(nozzle);
        }
        self.confine_vorticity(dt);
        self.advect_velocity(dt);
        self.project();
        self.advect_dye(dt);

        let dye_keep = 1.0 - DYE_FADE * dt;
        let flash_keep = 1.0 - FLASH_FADE * dt;
        let vel_keep = 1.0 - VEL_FADE * dt;
        for k in 0..N {
            self.u[k] *= vel_keep;
            self.v[k] *= vel_keep;
            self.dye[0][k] *= dye_keep;
            self.dye[1][k] *= dye_keep;
            // Fire and ice consume each other into a flash.
            let burn = self.dye[0][k].min(self.dye[1][k]).max(0.0) * (BURN_RATE * dt).min(1.0);
            self.dye[0][k] -= burn;
            self.dye[1][k] -= burn;
            self.dye[2][k] = (self.dye[2][k] + burn * FLASH_GAIN) * flash_keep;
        }
        self.update_colors();
    }

    /// Stamps ink and momentum along the nozzle's path this step, one stamp
    /// per cell travelled so fast flicks leave a continuous streak.
    // Runs every frame: RAM keeps it off the shared XIP cache.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    #[no_panic]
    fn inject(&mut self, ink: usize, dt: f32, from: (f32, f32), to: (f32, f32)) {
        let Some(dye) = self.dye.get_mut(ink) else {
            return;
        };
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let dist = supren_math::sqrt(dx * dx + dy * dy);
        let speed = dist / dt;
        let (tx, ty, strength) = if speed > MIN_FLING_PX {
            let scale = speed.min(MAX_FLING_PX) * FLING_GAIN / speed / CELL_F;
            let strength = (speed / MAX_FLING_PX).min(1.0);
            (dx / dt * scale, dy / dt * scale, strength)
        } else {
            // Idle: a slow upward trickle so the nozzles stay visible.
            (0.0, -IDLE_SPEED_PX / CELL_F, 0.0)
        };
        let stamps = ((dist / CELL_F) as usize + 1).min(16);
        let rate = (IDLE_DYE_RATE + DYE_RATE * strength) * dt / stamps as f32;
        let r = NOZZLE_R_PX / CELL_F;

        for s in 1..=stamps {
            let t = s as f32 / stamps as f32;
            let cx = (from.0 + dx * t) / CELL_F - 0.5;
            let cy = (from.1 + dy * t) / CELL_F - 0.5;
            let i0 = ((cx - r).max(0.0)) as usize;
            let j0 = ((cy - r).max(0.0)) as usize;
            let i1 = ((cx + r + 1.0).max(0.0) as usize).min(GW);
            let j1 = ((cy + r + 1.0).max(0.0) as usize).min(GH);
            // Validate stamp rows/columns once, then walk matching fields.
            // Pixel iteration needs no flattened-index bounds checks.
            let (Some(u_rows), Some(v_rows), Some(dye_rows)) = (
                self.u.as_chunks_mut::<GW>().0.get_mut(j0..j1),
                self.v.as_chunks_mut::<GW>().0.get_mut(j0..j1),
                dye.as_chunks_mut::<GW>().0.get_mut(j0..j1),
            ) else {
                continue;
            };
            for (row_offset, ((u_row, v_row), dye_row)) in
                u_rows.iter_mut().zip(v_rows).zip(dye_rows).enumerate()
            {
                let j = j0 + row_offset;
                let (Some(u_span), Some(v_span), Some(dye_span)) = (
                    u_row.get_mut(i0..i1),
                    v_row.get_mut(i0..i1),
                    dye_row.get_mut(i0..i1),
                ) else {
                    continue;
                };
                for (column_offset, ((u, v), dye)) in
                    u_span.iter_mut().zip(v_span).zip(dye_span).enumerate()
                {
                    let i = i0 + column_offset;
                    let ox = i as f32 - cx;
                    let oy = j as f32 - cy;
                    let w = 1.0 - (ox * ox + oy * oy) / (r * r);
                    if w <= 0.0 {
                        continue;
                    }
                    let grip = w * JET_GRIP;
                    *u += (tx - *u) * grip;
                    *v += (ty - *v) * grip;
                    *dye += rate * w;
                }
            }
        }
    }

    // Runs every frame: RAM keeps it off the shared XIP cache.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    #[no_panic]
    fn confine_vorticity(&mut self, dt: f32) {
        // SAFETY: f32 accepts every stored bit pattern. Write all curl cells
        // before reading them; previous cached RGB values are now dead.
        let curl = unsafe { &mut self.scratch.tmp[0] };
        let (u, v) = (&self.u, &self.v);
        for_each_cell(|k, l, r, d, up| {
            // SAFETY: for_each_cell indices are below N.
            unsafe { *get_mut(curl, k) = 0.5 * (get(v, r) - get(v, l) - get(u, up) + get(u, d)) };
        });
        for j in 1..GH - 1 {
            for i in 1..GW - 1 {
                let gx = curl[idx(i + 1, j)].abs() - curl[idx(i - 1, j)].abs();
                let gy = curl[idx(i, j + 1)].abs() - curl[idx(i, j - 1)].abs();
                let len = supren_math::sqrt(gx * gx + gy * gy) + 1e-5;
                let w = curl[idx(i, j)];
                let k = idx(i, j);
                self.u[k] += VORTICITY * dt * (gy / len) * w;
                self.v[k] -= VORTICITY * dt * (gx / len) * w;
            }
        }
    }

    // Runs every frame: RAM keeps it off the shared XIP cache.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    #[no_panic]
    fn advect_velocity(&mut self, dt: f32) {
        // SAFETY: every f32 bit pattern is valid; overwrite both arrays before
        // reading. No color-cache reference overlaps this exclusive borrow.
        let [nu, nv, _] = unsafe { &mut self.scratch.tmp };
        for j in 0..GH {
            for i in 0..GW {
                let k = idx(i, j);
                let at = Sample::at(i as f32 - dt * self.u[k], j as f32 - dt * self.v[k]);
                nu[k] = at.of(&self.u);
                nv[k] = at.of(&self.v);
            }
        }
        self.u = *nu;
        self.v = *nv;
    }

    // Runs every frame: RAM keeps it off the shared XIP cache.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    #[no_panic]
    fn advect_dye(&mut self, dt: f32) {
        // SAFETY: initialized bits are valid f32 values. Fill all three arrays
        // before diffusion reads them; colors are regenerated after simulation.
        let tmp = unsafe { &mut self.scratch.tmp };
        // All three inks share each cell's back-traced sample position.
        for j in 0..GH {
            for i in 0..GW {
                let k = idx(i, j);
                let at = Sample::at(i as f32 - dt * self.u[k], j as f32 - dt * self.v[k]);
                for (ink, destination) in tmp.iter_mut().enumerate() {
                    destination[k] = at.of(&self.dye[ink]);
                }
            }
        }
        // One explicit diffusion pass (stable while DYE_DIFFUSE * dt < 0.25).
        let k_d = DYE_DIFFUSE * dt;
        for (dye, src) in self.dye.iter_mut().zip(tmp.iter()) {
            for_each_cell(|k, l, r, d, u| {
                // SAFETY: for_each_cell indices are below N.
                let c = unsafe { get(src, k) };
                // SAFETY: for_each_cell indices are below N.
                unsafe {
                    *get_mut(dye, k) =
                        c + k_d * (get(src, l) + get(src, r) + get(src, d) + get(src, u) - 4.0 * c);
                }
            });
        }
    }

    /// Makes velocity divergence-free (Jacobi pressure solve, closed walls).
    // Runs every frame: RAM keeps it off the shared XIP cache.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    #[no_panic]
    fn project(&mut self) {
        for i in 0..GW {
            self.v[idx(i, 0)] = 0.0;
            self.v[idx(i, GH - 1)] = 0.0;
        }
        for j in 0..GH {
            self.u[idx(0, j)] = 0.0;
            self.u[idx(GW - 1, j)] = 0.0;
        }

        // SAFETY: valid f32 bits throughout storage. Divergence and each
        // Jacobi destination are fully written before being read.
        let [div, next, _] = unsafe { &mut self.scratch.tmp };
        let (u, v) = (&self.u, &self.v);
        for_each_cell(|k, l, r, d, up| {
            // SAFETY: for_each_cell indices are below N.
            unsafe { *get_mut(div, k) = 0.5 * (get(u, r) - get(u, l) + get(v, up) - get(v, d)) };
        });

        // Warm-started from last frame's pressure. Passes ping-pong between
        // `p` and `next`; an even count leaves the result in `p`.
        const _: () = assert!(PRESSURE_ITERS.is_multiple_of(2));
        let jacobi = |src: &[f32; N], dst: &mut [f32; N]| {
            for_each_cell(|k, l, r, d, u| {
                // SAFETY: for_each_cell indices are below N.
                unsafe {
                    *get_mut(dst, k) = 0.25
                        * (get(src, l) + get(src, r) + get(src, d) + get(src, u) - get(div, k));
                }
            });
        };
        for _ in 0..PRESSURE_ITERS / 2 {
            jacobi(&self.p, next);
            jacobi(next, &mut self.p);
        }

        let p = &self.p;
        let (u, v) = (&mut self.u, &mut self.v);
        for_each_cell(|k, l, r, d, up| {
            // SAFETY: for_each_cell indices are below N.
            unsafe {
                *get_mut(u, k) -= 0.5 * (get(p, r) - get(p, l));
                *get_mut(v, k) -= 0.5 * (get(p, up) - get(p, d));
            }
        });
    }

    /// Maps ink amounts to a color per node. Inks blend by ratio (paint-like
    /// hue mix), total amount sets brightness with soft saturation, and
    /// the burn flash flares toward the inks' additive (light) mix so
    /// collisions stand out.
    // Runs every frame: RAM keeps it off the shared XIP cache.
    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    #[no_panic]
    fn update_colors(&mut self) {
        // SAFETY: i32 accepts every bit pattern. Simulation no longer needs
        // scratch; write all cached channels before render_rows can read them.
        let rgb = unsafe { &mut self.scratch.rgb };
        const SCALE: [f32; 3] = [15.0 * 65536.0; 3];
        const EMPTY: f32 = 1e-4;
        let bg: [i32; 3] = core::array::from_fn(|c| (BG[c] * SCALE[c]) as i32);
        for (k, color) in rgb.iter_mut().enumerate() {
            let a = self.dye[0][k].max(0.0);
            let b = self.dye[1][k].max(0.0);
            let flash = self.dye[2][k].max(0.0);
            let total = a + b;
            // Most of the screen holds no ink.
            if total + flash < EMPTY {
                *color = bg;
                continue;
            }
            let bright = MAX_BRIGHT * total / (total + SATURATION_K);
            let inv = if total > 1e-6 { 1.0 / total } else { 0.0 };
            let fuse = flash / (flash + FUSE_K);
            // Flash adds the inks' light like overlapping glows (red + blue =
            // magenta), tilted by whichever ink is local, at full brightness.
            let glow: [f32; 3] =
                core::array::from_fn(|c| (a + FUSE_BIAS) * INK[0][c] + (b + FUSE_BIAS) * INK[1][c]);
            let inv_glow = 1.0 / glow[0].max(glow[1]).max(glow[2]);
            for c in 0..3 {
                let hue = (a * INK[0][c] + b * INK[1][c]) * inv;
                let value = BG[c] + (hue - BG[c]) * bright;
                let edge = glow[c] * inv_glow;
                let edge = edge + (1.0 - edge) * FUSE_WHITE;
                let value = value + (edge - value) * fuse;
                // render_rows relies on this range to skip per-pixel clamps.
                color[c] = (value.clamp(0.0, 1.0) * SCALE[c]) as i32;
            }
        }
    }

    /// Fills screen rows `[window_y0, window_y0 + rows)` into a strip buffer
    /// of packed RGB444 whose row 0 is screen row `window_y0`.
    // Per-pixel hot loop: RAM keeps it off the shared XIP cache.
    #[inline(never)]
    #[cfg_attr(target_os = "none", unsafe(link_section = ".data.ramfunc"))]
    #[no_panic]
    pub fn render_rows(&self, pixel_rows: &mut [PixelRow], window_y0: i32, rows: i32) {
        // SAFETY: new initializes black RGB; reset/step regenerate all colors.
        // &self prevents simulation from overwriting scratch during rendering.
        let rgb = unsafe { &self.scratch.rgb };
        const HALF: usize = CELL / 2;
        let mut row = [[0i32; 3]; GW];
        for (local_y, line) in pixel_rows.iter_mut().take(rows as usize).enumerate() {
            let y = window_y0 as usize + local_y;
            // Vertical lerp between the two node rows around this pixel row.
            // Multiply before shifting so the result never undershoots.
            let gy = ((y as f32 + 0.5) / CELL_F - 0.5).clamp(0.0, (GH - 1) as f32);
            let j0 = (gy as usize).min(GH - 2);
            let fy = ((gy - j0 as f32) * 256.0) as i32;
            for (i, out) in row.iter_mut().enumerate() {
                let top = rgb[idx(i, j0)];
                let bot = rgb[idx(i, j0 + 1)];
                for c in 0..3 {
                    out[c] = top[c] + (((bot[c] - top[c]) * fy) >> 8);
                }
            }

            let b = (y & 3) * 4;
            let dither = [
                BAYER4[b] << 12,
                BAYER4[b + 1] << 12,
                BAYER4[b + 2] << 12,
                BAYER4[b + 3] << 12,
            ];

            // Flat half-cells at both edges; linear steps between node centers.
            fill_span(line, 0, HALF, row[0], [0; 3], &dither);
            for i in 0..GW - 1 {
                let step = core::array::from_fn(|c| (row[i + 1][c] - row[i][c]) / CELL as i32);
                fill_span(line, HALF + i * CELL, CELL, row[i], step, &dither);
            }
            fill_span(
                line,
                DISPLAY_WIDTH as usize - HALF,
                HALF,
                row[GW - 1],
                [0; 3],
                &dither,
            );
        }
    }
}

/// Writes one horizontal run of pixels starting at screen column `x0`.
/// Colors must stay within `[0, channel max]` (guaranteed by
/// `update_colors`); dither adds under one LSB, so no clamping is needed.
#[inline(always)]
#[no_panic]
fn fill_span(
    out: &mut PixelRow,
    x0: usize,
    len: usize,
    mut c: [i32; 3],
    step: [i32; 3],
    dither: &[i32; 4],
) {
    for n in 0..len {
        let d = dither[(x0 + n) & 3];
        let pixel =
            (((c[0] + d) >> 8) & 0xF00) | (((c[1] + d) >> 12) & 0xF0) | (((c[2] + d) >> 16) & 0xF);
        supren_render::raw_pixels::write_color_bytes(out, x0 + n, (pixel as u16).to_be_bytes());
        c = [c[0] + step[0], c[1] + step[1], c[2] + step[2]];
    }
}

impl Default for Ink {
    #[no_panic]
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    fn legacy_colors(ink: &Ink) -> [[i32; 3]; N] {
        if unsafe { &ink.scratch.rgb }
            .iter()
            .all(|color| *color == [0; 3])
        {
            return [[0; 3]; N];
        }
        let mut colors = [[0; 3]; N];
        let rgb = &mut colors;
        const SCALE: [f32; 3] = [31.0 * 65536.0, 63.0 * 65536.0, 31.0 * 65536.0];
        const EMPTY: f32 = 1e-4;
        let bg: [i32; 3] = core::array::from_fn(|c| (BG[c] * SCALE[c]) as i32);
        for (k, color) in rgb.iter_mut().enumerate() {
            let a = ink.dye[0][k].max(0.0);
            let b = ink.dye[1][k].max(0.0);
            let flash = ink.dye[2][k].max(0.0);
            let total = a + b;
            // Most of the screen holds no ink.
            if total + flash < EMPTY {
                *color = bg;
                continue;
            }
            let bright = MAX_BRIGHT * total / (total + SATURATION_K);
            let inv = if total > 1e-6 { 1.0 / total } else { 0.0 };
            let fuse = flash / (flash + FUSE_K);
            // Flash adds the inks' light like overlapping glows (red + blue =
            // magenta), tilted by whichever ink is local, at full brightness.
            let glow: [f32; 3] =
                core::array::from_fn(|c| (a + FUSE_BIAS) * INK[0][c] + (b + FUSE_BIAS) * INK[1][c]);
            let inv_glow = 1.0 / glow[0].max(glow[1]).max(glow[2]);
            for c in 0..3 {
                let hue = (a * INK[0][c] + b * INK[1][c]) * inv;
                let value = BG[c] + (hue - BG[c]) * bright;
                let edge = glow[c] * inv_glow;
                let edge = edge + (1.0 - edge) * FUSE_WHITE;
                let value = value + (edge - value) * fuse;
                // render_rows relies on this range to skip per-pixel clamps.
                color[c] = (value.clamp(0.0, 1.0) * SCALE[c]) as i32;
            }
        }
        colors
    }
    // Pre-migration RGB565 rasterizer retained as independent quantization oracle.
    fn render_reference(
        rgb: &[[i32; 3]],
        native: bool,
        pixel_rows: &mut [[[u8; 2]; DISPLAY_WIDTH as usize]],
        window_y0: i32,
        rows: i32,
    ) {
        // SAFETY: new initializes black RGB; reset/step regenerate all colors.
        // &self prevents simulation from overwriting scratch during rendering.
        const HALF: usize = CELL / 2;
        let mut row = [[0i32; 3]; GW];
        for (local_y, line) in pixel_rows.iter_mut().take(rows as usize).enumerate() {
            let y = window_y0 as usize + local_y;
            // Vertical lerp between the two node rows around this pixel row.
            // Multiply before shifting so the result never undershoots.
            let gy = ((y as f32 + 0.5) / CELL_F - 0.5).clamp(0.0, (GH - 1) as f32);
            let j0 = (gy as usize).min(GH - 2);
            let fy = ((gy - j0 as f32) * 256.0) as i32;
            for (i, out) in row.iter_mut().enumerate() {
                let top = rgb[idx(i, j0)];
                let bot = rgb[idx(i, j0 + 1)];
                for c in 0..3 {
                    out[c] = top[c] + (((bot[c] - top[c]) * fy) >> 8);
                }
            }

            let b = (y & 3) * 4;
            let dither = [
                BAYER4[b] << 12,
                BAYER4[b + 1] << 12,
                BAYER4[b + 2] << 12,
                BAYER4[b + 3] << 12,
            ];

            // Flat half-cells at both edges; linear steps between node centers.
            let (left, rest) = line.split_at_mut(HALF);
            fill_reference_span(native, left, 0, row[0], [0; 3], &dither);
            let (middle, right) = rest.split_at_mut((GW - 1) * CELL);
            for (i, span) in middle.as_chunks_mut::<CELL>().0.iter_mut().enumerate() {
                let step = core::array::from_fn(|c| (row[i + 1][c] - row[i][c]) / CELL as i32);
                fill_reference_span(native, span, HALF + i * CELL, row[i], step, &dither);
            }
            fill_reference_span(
                native,
                right,
                DISPLAY_WIDTH as usize - HALF,
                row[GW - 1],
                [0; 3],
                &dither,
            );
        }
    }
    fn fill_reference_span(
        native: bool,
        out: &mut [[u8; 2]],
        x0: usize,
        mut c: [i32; 3],
        step: [i32; 3],
        dither: &[i32; 4],
    ) {
        for (n, px) in out.iter_mut().enumerate() {
            let d = dither[(x0 + n) & 3];
            let pixel = if native {
                (((c[0] + d) >> 16) << 8) | (((c[1] + d) >> 16) << 4) | ((c[2] + d) >> 16)
            } else {
                (((c[0] + d) >> 5) & 0xF800) | (((c[1] + d) >> 11) & 0x07E0) | ((c[2] + d) >> 16)
            };
            *px = (pixel as u16).to_be_bytes();
            c = [c[0] + step[0], c[1] + step[1], c[2] + step[2]];
        }
    }

    use super::*;

    fn hash_simulation_and_pixels(ink: &Ink) -> u64 {
        let mut hash = 0xcbf29ce484222325u64;
        let mut feed = |bytes: &[u8]| {
            for &byte in bytes {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
            }
        };
        for field in [
            &ink.u,
            &ink.v,
            &ink.p,
            &ink.dye[0],
            &ink.dye[1],
            &ink.dye[2],
        ] {
            for value in field {
                feed(&value.to_bits().to_le_bytes());
            }
        }
        const ROWS: usize = 16;
        let mut pixels = [[[0; 2]; DISPLAY_WIDTH as usize]; ROWS];
        let mut packed = [[[0; 3]; DISPLAY_WIDTH as usize / 2]; ROWS];
        let legacy = legacy_colors(ink);
        let mut native_pixels = pixels;
        for y in (0..DISPLAY_HEIGHT).step_by(ROWS) {
            render_reference(&legacy, false, &mut pixels, y as i32, ROWS as i32);
            render_reference(
                unsafe { &ink.scratch.rgb },
                true,
                &mut native_pixels,
                y as i32,
                ROWS as i32,
            );
            ink.render_rows(&mut packed, y as i32, ROWS as i32);
            for (expected_row, actual_row) in native_pixels.iter().zip(&packed) {
                for (pair, actual) in expected_row.as_chunks::<2>().0.iter().zip(actual_row) {
                    let [[a, b], [c, d]] = *pair;
                    let expected = [(a & 15) << 4 | b >> 4, (b & 15) << 4 | (c & 15), d];
                    assert_eq!(*actual, expected, "RGB444 quantization at row {y}");
                }
            }
            feed(pixels.as_flattened().as_flattened());
        }
        hash
    }

    #[test]
    fn in_place_initialization_overwrites_recycled_storage() {
        let mut storage = core::mem::MaybeUninit::<Ink>::uninit();
        unsafe {
            storage
                .as_mut_ptr()
                .cast::<u8>()
                .write_bytes(0xa5, core::mem::size_of::<Ink>());
            Ink::init_in_place(storage.as_mut_ptr());
        }
        let ink = unsafe { storage.assume_init_mut() };
        let mut baseline = Ink::new();
        assert_eq!(
            hash_simulation_and_pixels(ink),
            hash_simulation_and_pixels(&baseline)
        );
        ink.reset();
        baseline.reset();
        for _ in 0..8 {
            ink.step(0.016, [(40.0, 80.0), (200.0, 240.0)]);
            baseline.step(0.016, [(40.0, 80.0), (200.0, 240.0)]);
            assert_eq!(
                hash_simulation_and_pixels(ink),
                hash_simulation_and_pixels(&baseline)
            );
        }
    }

    #[test]
    fn simulation_and_pixels_match_separate_scratch_baseline() {
        let mut ink = Ink::new();
        let mut hashes = [0; 8];
        hashes[0] = hash_simulation_and_pixels(&ink);
        ink.reset();
        hashes[1] = hash_simulation_and_pixels(&ink);
        let mut checkpoint = 2;
        for frame in 0..64 {
            if frame == 32 {
                ink.reset();
            }
            let nozzles = [
                (
                    (frame * 13 % 300) as f32 - 30.0,
                    (frame * 7 % 380) as f32 - 30.0,
                ),
                (
                    240.0 - (frame * 11 % 300) as f32,
                    320.0 - (frame * 9 % 380) as f32,
                ),
            ];
            ink.step([0.005, 0.016, 0.027][frame % 3], nozzles);
            if [0, 16, 31, 32, 48, 63].contains(&frame) {
                hashes[checkpoint] = hash_simulation_and_pixels(&ink);
                checkpoint += 1;
            }
        }
        // Captured from pre-overlay implementation: simulation f32 bits and
        // all 240x320 RGB565 pixels, including cold/reset and mixed time steps.
        assert_eq!(
            hashes,
            [
                9321244264401117989,
                7426557578225721125,
                16293198167455816237,
                4937101649370291018,
                11027084439820120103,
                13370546904853383199,
                5912616917011876867,
                16693469923821787833
            ]
        );
    }
}
