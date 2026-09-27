/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Two-ink fluid background: each stick drags a nozzle that flings its own
//! colored ink into a coarse stable-fluids grid (advect, project, vorticity
//! confinement). Inks swirl and blend by ratio where they meet. The grid is
//! upscaled per strip with bilinear interpolation and ordered dithering.

use crate::ui::display::{DISPLAY_HEIGHT, DISPLAY_WIDTH};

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
const FLING_GAIN: f32 = 5.0;
const JET_GRIP: f32 = 0.6;
const DYE_RATE: f32 = 14.0;
const IDLE_DYE_RATE: f32 = 1.0;
const IDLE_SPEED_PX: f32 = 30.0;
const DYE_FADE: f32 = 0.15;
const VEL_FADE: f32 = 0.05;
const VORTICITY: f32 = 6.0;
/// Ink spread in cells²/s; blends the two inks where they touch.
const DYE_DIFFUSE: f32 = 3.0;
const PRESSURE_ITERS: usize = 16;

// Colors as 0..1 RGB. Background stays dark so white menu text reads.
const BG: [f32; 3] = [0.02, 0.02, 0.06];
/// Fire (stick 1) and ice (stick 2).
const INK: [[f32; 3]; 2] = [[1.0, 0.08, 0.04], [0.04, 0.18, 1.0]];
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
const SATURATION_K: f32 = 0.2;

const BAYER4: [i32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

pub struct Ink {
    u: [f32; N],
    v: [f32; N],
    /// Fire, ice, and the white-hot flash where they burn each other off.
    dye: [[f32; N]; 3],
    p: [f32; N],
    tmp: [[f32; N]; 2],
    /// Per-node output color, 16.16 fixed point in RGB565 channel units.
    rgb: [[i32; 3]; N],
    prev_nozzles: [Option<(f32, f32)>; 2],
}

#[inline]
fn idx(i: usize, j: usize) -> usize {
    j * GW + i
}

/// Bilinear sample at grid coords, clamped to cell centers.
fn sample(f: &[f32; N], x: f32, y: f32) -> f32 {
    let x = x.clamp(0.0, (GW - 1) as f32);
    let y = y.clamp(0.0, (GH - 1) as f32);
    let i0 = (x as usize).min(GW - 2);
    let j0 = (y as usize).min(GH - 2);
    let fx = x - i0 as f32;
    let fy = y - j0 as f32;
    let a = f[idx(i0, j0)] + (f[idx(i0 + 1, j0)] - f[idx(i0, j0)]) * fx;
    let b = f[idx(i0, j0 + 1)] + (f[idx(i0 + 1, j0 + 1)] - f[idx(i0, j0 + 1)]) * fx;
    a + (b - a) * fy
}

impl Ink {
    pub const fn new() -> Self {
        Self {
            u: [0.0; N],
            v: [0.0; N],
            dye: [[0.0; N]; 3],
            p: [0.0; N],
            tmp: [[0.0; N]; 2],
            rgb: [[0; 3]; N],
            prev_nozzles: [None; 2],
        }
    }

    /// Clears all ink and motion in place (no 30 KB stack temporary).
    pub fn reset(&mut self) {
        self.u.fill(0.0);
        self.v.fill(0.0);
        self.p.fill(0.0);
        for dye in &mut self.dye {
            dye.fill(0.0);
        }
        self.prev_nozzles = [None; 2];
    }

    /// Advances the simulation. `nozzles` are the two ink sources in screen
    /// pixels; ink is flung the way each nozzle moved since the last step.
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
    fn inject(&mut self, ink: usize, dt: f32, from: (f32, f32), to: (f32, f32)) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let dist = libm::sqrtf(dx * dx + dy * dy);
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
            for j in j0..j1 {
                for i in i0..i1 {
                    let ox = i as f32 - cx;
                    let oy = j as f32 - cy;
                    let w = 1.0 - (ox * ox + oy * oy) / (r * r);
                    if w <= 0.0 {
                        continue;
                    }
                    let k = idx(i, j);
                    let grip = w * JET_GRIP;
                    self.u[k] += (tx - self.u[k]) * grip;
                    self.v[k] += (ty - self.v[k]) * grip;
                    self.dye[ink][k] += rate * w;
                }
            }
        }
    }

    fn confine_vorticity(&mut self, dt: f32) {
        let curl = &mut self.tmp[0];
        for j in 0..GH {
            for i in 0..GW {
                let (il, ir) = (i.saturating_sub(1), (i + 1).min(GW - 1));
                let (jd, ju) = (j.saturating_sub(1), (j + 1).min(GH - 1));
                curl[idx(i, j)] = 0.5
                    * (self.v[idx(ir, j)] - self.v[idx(il, j)] - self.u[idx(i, ju)]
                        + self.u[idx(i, jd)]);
            }
        }
        for j in 1..GH - 1 {
            for i in 1..GW - 1 {
                let gx = curl[idx(i + 1, j)].abs() - curl[idx(i - 1, j)].abs();
                let gy = curl[idx(i, j + 1)].abs() - curl[idx(i, j - 1)].abs();
                let len = libm::sqrtf(gx * gx + gy * gy) + 1e-5;
                let w = curl[idx(i, j)];
                let k = idx(i, j);
                self.u[k] += VORTICITY * dt * (gy / len) * w;
                self.v[k] -= VORTICITY * dt * (gx / len) * w;
            }
        }
    }

    fn advect_velocity(&mut self, dt: f32) {
        let [nu, nv] = &mut self.tmp;
        for j in 0..GH {
            for i in 0..GW {
                let k = idx(i, j);
                let x = i as f32 - dt * self.u[k];
                let y = j as f32 - dt * self.v[k];
                nu[k] = sample(&self.u, x, y);
                nv[k] = sample(&self.v, x, y);
            }
        }
        self.u = *nu;
        self.v = *nv;
    }

    fn advect_dye(&mut self, dt: f32) {
        for ink in 0..3 {
            let out = &mut self.tmp[0];
            for j in 0..GH {
                for i in 0..GW {
                    let k = idx(i, j);
                    out[k] = sample(
                        &self.dye[ink],
                        i as f32 - dt * self.u[k],
                        j as f32 - dt * self.v[k],
                    );
                }
            }
            // One explicit diffusion pass (stable while DYE_DIFFUSE * dt < 0.25).
            let src = &self.tmp[0];
            let k_d = DYE_DIFFUSE * dt;
            for j in 0..GH {
                for i in 0..GW {
                    let (il, ir) = (i.saturating_sub(1), (i + 1).min(GW - 1));
                    let (jd, ju) = (j.saturating_sub(1), (j + 1).min(GH - 1));
                    let c = src[idx(i, j)];
                    self.dye[ink][idx(i, j)] = c + k_d
                        * (src[idx(il, j)] + src[idx(ir, j)] + src[idx(i, jd)] + src[idx(i, ju)]
                            - 4.0 * c);
                }
            }
        }
    }

    /// Makes velocity divergence-free (Jacobi pressure solve, closed walls).
    fn project(&mut self) {
        for i in 0..GW {
            self.v[idx(i, 0)] = 0.0;
            self.v[idx(i, GH - 1)] = 0.0;
        }
        for j in 0..GH {
            self.u[idx(0, j)] = 0.0;
            self.u[idx(GW - 1, j)] = 0.0;
        }

        let [div, next] = &mut self.tmp;
        for j in 0..GH {
            for i in 0..GW {
                let (il, ir) = (i.saturating_sub(1), (i + 1).min(GW - 1));
                let (jd, ju) = (j.saturating_sub(1), (j + 1).min(GH - 1));
                div[idx(i, j)] = 0.5
                    * (self.u[idx(ir, j)] - self.u[idx(il, j)] + self.v[idx(i, ju)]
                        - self.v[idx(i, jd)]);
            }
        }

        // Warm-started from last frame's pressure.
        for _ in 0..PRESSURE_ITERS {
            for j in 0..GH {
                for i in 0..GW {
                    let (il, ir) = (i.saturating_sub(1), (i + 1).min(GW - 1));
                    let (jd, ju) = (j.saturating_sub(1), (j + 1).min(GH - 1));
                    next[idx(i, j)] = 0.25
                        * (self.p[idx(il, j)]
                            + self.p[idx(ir, j)]
                            + self.p[idx(i, jd)]
                            + self.p[idx(i, ju)]
                            - div[idx(i, j)]);
                }
            }
            self.p = *next;
        }

        for j in 0..GH {
            for i in 0..GW {
                let (il, ir) = (i.saturating_sub(1), (i + 1).min(GW - 1));
                let (jd, ju) = (j.saturating_sub(1), (j + 1).min(GH - 1));
                let k = idx(i, j);
                self.u[k] -= 0.5 * (self.p[idx(ir, j)] - self.p[idx(il, j)]);
                self.v[k] -= 0.5 * (self.p[idx(i, ju)] - self.p[idx(i, jd)]);
            }
        }
    }

    /// Maps ink amounts to a color per node. Inks blend by ratio (paint-like
    /// hue mix), total amount sets brightness with soft saturation, and
    /// the burn flash flares toward the inks' additive (light) mix so
    /// collisions stand out.
    fn update_colors(&mut self) {
        const SCALE: [f32; 3] = [31.0 * 65536.0, 63.0 * 65536.0, 31.0 * 65536.0];
        for k in 0..N {
            let a = self.dye[0][k].max(0.0);
            let b = self.dye[1][k].max(0.0);
            let total = a + b;
            let bright = MAX_BRIGHT * total / (total + SATURATION_K);
            let inv = if total > 1e-6 { 1.0 / total } else { 0.0 };
            let flash = self.dye[2][k].max(0.0);
            let fuse = flash / (flash + FUSE_K);
            // Flash adds the inks' light like overlapping glows (red + blue =
            // magenta), tilted by whichever ink is local, at full brightness.
            let glow: [f32; 3] = core::array::from_fn(|c| {
                (a + FUSE_BIAS) * INK[0][c] + (b + FUSE_BIAS) * INK[1][c]
            });
            let glow_max = glow[0].max(glow[1]).max(glow[2]);
            for c in 0..3 {
                let hue = (a * INK[0][c] + b * INK[1][c]) * inv;
                let value = BG[c] + (hue - BG[c]) * bright;
                let edge = glow[c] / glow_max;
                let edge = edge + (1.0 - edge) * FUSE_WHITE;
                let value = value + (edge - value) * fuse;
                self.rgb[k][c] = (value * SCALE[c]) as i32;
            }
        }
    }

    /// Fills screen rows `[window_y0, window_y0 + rows)` into a strip buffer
    /// of big-endian RGB565 whose row 0 is screen row `window_y0`.
    pub fn render_rows(&self, buf: &mut [u8], stride: usize, window_y0: i32, rows: i32) {
        const HALF: usize = CELL / 2;
        let mut row = [[0i32; 3]; GW];
        for local_y in 0..rows as usize {
            let y = window_y0 as usize + local_y;
            // Vertical lerp between the two node rows around this pixel row.
            let gy = ((y as f32 + 0.5) / CELL_F - 0.5).clamp(0.0, (GH - 1) as f32);
            let j0 = (gy as usize).min(GH - 2);
            let fy = ((gy - j0 as f32) * 256.0) as i32;
            for (i, out) in row.iter_mut().enumerate() {
                let top = self.rgb[idx(i, j0)];
                let bot = self.rgb[idx(i, j0 + 1)];
                for c in 0..3 {
                    out[c] = top[c] + (((bot[c] - top[c]) >> 8) * fy);
                }
            }

            let bayer = &BAYER4[(y & 3) * 4..(y & 3) * 4 + 4];
            let line = &mut buf[local_y * stride..local_y * stride + DISPLAY_WIDTH as usize * 2];
            let mut px = line.chunks_exact_mut(2).enumerate();
            let mut put = |color: [i32; 3]| {
                if let Some((x, out)) = px.next() {
                    let d = bayer[x & 3] << 12;
                    let r = ((color[0] + d) >> 16).clamp(0, 31) as u16;
                    let g = ((color[1] + d) >> 16).clamp(0, 63) as u16;
                    let b = ((color[2] + d) >> 16).clamp(0, 31) as u16;
                    out.copy_from_slice(&((r << 11) | (g << 5) | b).to_be_bytes());
                }
            };

            // Edge half-cells hold flat; between node centers step linearly.
            for _ in 0..HALF {
                put(row[0]);
            }
            for i in 0..GW - 1 {
                let mut c = row[i];
                let step = [
                    (row[i + 1][0] - c[0]) / CELL as i32,
                    (row[i + 1][1] - c[1]) / CELL as i32,
                    (row[i + 1][2] - c[2]) / CELL as i32,
                ];
                for _ in 0..CELL {
                    put(c);
                    c = [c[0] + step[0], c[1] + step[1], c[2] + step[2]];
                }
            }
            for _ in 0..HALF {
                put(row[GW - 1]);
            }
        }
    }
}

impl Default for Ink {
    fn default() -> Self {
        Self::new()
    }
}
