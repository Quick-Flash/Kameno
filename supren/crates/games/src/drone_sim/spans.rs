/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Adapted from Jet's TriangleSpans.hpp (MIT, Copyright (c) 2026 CubeCoders
//! Limited). Original notice retained in LICENSE-Jet.txt.
//! Four subpixels per pixel; sample centers at (4*x+2, 4*y+2).
use core::num::NonZeroU32;
use supren_no_panic::no_panic;

/// Exact rational edge position in pixel coordinates. Floor plus remainder
/// prevents drift; rounding both bounds upward gives [left, right) coverage.
struct ScanEdge {
    floor: i32,
    step: i32,
    remainder: u32,
    step_remainder: u32,
    divisor: NonZeroU32,
}
impl ScanEdge {
    /// Vertices ordered with strictly increasing screen Y, within clipped viewport.
    #[inline(always)]
    #[no_panic]
    fn new(a: [i16; 2], b: [i16; 2], sample_y: i32) -> Self {
        let dx = b[0] as i32 - a[0] as i32;
        let dy = b[1] as i32 - a[1] as i32;
        // SAFETY: TriangleSpans sorts vertices and selects only nonhorizontal
        // segments. dy is 1..=1280, so 4*dy is nonzero and fits u32.
        let divisor = unsafe { NonZeroU32::new_unchecked((dy as u32) * 4) };
        // (intersection_x - pixel_center_offset) / subpixels_per_pixel.
        // Viewport x<=960,y<=1280 bounds numerator well inside i32.
        let numerator = (a[0] as i32 - 2) * dy + dx * (sample_y - a[1] as i32);
        let (floor, remainder) = floor_div_rem(numerator, divisor);
        let (step, step_remainder) = floor_div_rem(dx * 4, divisor);
        Self {
            floor,
            step,
            remainder,
            step_remainder,
            divisor,
        }
    }

    #[inline(always)]
    #[no_panic]
    fn ceil(&self) -> i32 {
        self.floor + i32::from(self.remainder != 0)
    }

    #[inline(always)]
    #[no_panic]
    fn advance(&mut self) {
        let sum = self.remainder + self.step_remainder;
        let carry = sum >= self.divisor.get();
        self.floor += self.step + i32::from(carry);
        self.remainder = if carry { sum - self.divisor.get() } else { sum };
    }
}

/// Positive divisor avoids both zero division and signed MIN / -1 traps.
/// Numerators come from viewport-bounded products, never i32::MIN.
#[inline(always)]
#[no_panic]
fn floor_div_rem(numerator: i32, divisor: NonZeroU32) -> (i32, u32) {
    let magnitude = numerator.unsigned_abs();
    let quotient = (magnitude / divisor) as i32;
    let remainder = magnitude % divisor;
    if numerator < 0 {
        if remainder == 0 {
            (-quotient, 0)
        } else {
            (-quotient - 1, divisor.get() - remainder)
        }
    } else {
        (quotient, remainder)
    }
}

/// Exact scan edges for a convex polygon of three or four vertices.
///
/// Generalises Jet's long/short edge pair to two chains walked down from the
/// top vertex: with positive `edge(a, b, c)` winding in screen space (Y
/// down), the forward chain bounds the right side and the backward chain the
/// left. Each chain advances to its next edge when the row passes a vertex.
pub(super) struct PolygonSpans {
    left: ScanEdge,
    right: ScanEdge,
    vertices: [[i16; 2]; 4],
    count: usize,
    left_end: usize,
    right_end: usize,
    left_end_y: i32,
    right_end_y: i32,
}
impl PolygonSpans {
    /// # Safety
    /// First `count` (3 or 4) vertices must lie in x=0..=960,y=0..=1280 and
    /// form a strictly convex polygon with positive winding. First row center
    /// must lie within [top_y, bottom_y). Then each chain has an edge spanning
    /// the row with positive height, as `ScanEdge` requires.
    #[inline(always)]
    #[no_panic]
    pub(super) unsafe fn new(vertices: [[i16; 2]; 4], count: usize, sample_y: i32) -> Self {
        let count = count.clamp(3, 4);
        let mut top = 0;
        for index in 1..count {
            if vertices[index & 3][1] < vertices[top & 3][1] {
                top = index;
            }
        }
        let mut spans = Self {
            // Placeholders; `next_edge` installs the real edges below.
            left: ScanEdge::new([0, 0], [0, 1], 0),
            right: ScanEdge::new([0, 0], [0, 1], 0),
            vertices,
            count,
            left_end: top,
            right_end: top,
            left_end_y: i32::MIN,
            right_end_y: i32::MIN,
        };
        spans.bounds(sample_y);
        spans
    }

    /// Finds the chain edge whose Y range holds `sample_y`, starting at
    /// `end`. Returns the new edge and its lower vertex, or `None` when the
    /// chain has no such edge (only if the safety contract was broken).
    #[inline(always)]
    #[no_panic]
    fn next_edge(&self, mut end: usize, forward: bool, sample_y: i32) -> Option<(ScanEdge, usize)> {
        for _ in 0..self.count {
            let next = if forward {
                if end + 1 >= self.count { 0 } else { end + 1 }
            } else if end == 0 {
                self.count - 1
            } else {
                end - 1
            };
            let (a, b) = (self.vertices[end & 3], self.vertices[next & 3]);
            if b[1] as i32 > sample_y {
                // a[1] <= sample_y < b[1]: positive height.
                return Some((ScanEdge::new(a, b, sample_y), next));
            }
            end = next;
        }
        None
    }

    /// Exact top-left span, clipped to framebuffer width. No edge test inside.
    #[inline(always)]
    #[no_panic]
    pub(super) fn bounds(&mut self, sample_y: i32) -> (usize, usize) {
        if sample_y >= self.left_end_y {
            match self.next_edge(self.left_end, false, sample_y) {
                Some((edge, end)) => {
                    self.left = edge;
                    self.left_end = end;
                    self.left_end_y = self.vertices[end & 3][1] as i32;
                }
                None => self.left_end_y = i32::MAX,
            }
        }
        if sample_y >= self.right_end_y {
            match self.next_edge(self.right_end, true, sample_y) {
                Some((edge, end)) => {
                    self.right = edge;
                    self.right_end = end;
                    self.right_end_y = self.vertices[end & 3][1] as i32;
                }
                None => self.right_end_y = i32::MAX,
            }
        }
        (
            self.left.ceil().clamp(0, 240) as usize,
            self.right.ceil().clamp(0, 240) as usize,
        )
    }

    #[inline(always)]
    #[no_panic]
    pub(super) fn advance(&mut self) {
        self.left.advance();
        self.right.advance();
    }
}
