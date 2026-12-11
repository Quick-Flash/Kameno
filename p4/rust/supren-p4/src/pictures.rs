/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! RGB565 pictures shared by a game and the display: the game draws
//! into one that is not the newest, publishes it, and the display scales
//! the newest onto the panel. Neither side ever waits for the other.

use core::cell::RefCell;

use embassy_sync::blocking_mutex::{Mutex, raw::CriticalSectionRawMutex};
use platform::gfx::Image;

const MAX_PICTURES: usize = 4;

struct Slots {
    pictures: [Option<Image>; MAX_PICTURES],
    generations: [Option<u32>; MAX_PICTURES],
    picture_count: usize,
    requested_picture_count: usize,
    latest: Option<usize>,
    generation: u32,
    presented: Option<u32>,
    retain_pending: bool,
    pending_peak: u8,
}

pub struct Pictures(Mutex<CriticalSectionRawMutex, RefCell<Slots>>);

/// A picture taken to draw into; give it back with [`Pictures::publish`].
pub struct Drawing {
    index: usize,
    pub image: Image,
}

impl Pictures {
    pub const fn new() -> Self {
        Self(Mutex::new(RefCell::new(Slots {
            pictures: [None, None, None, None],
            generations: [None; MAX_PICTURES],
            picture_count: 3,
            requested_picture_count: 3,
            latest: None,
            generation: 0,
            presented: None,
            retain_pending: false,
            pending_peak: 0,
        })))
    }

    /// Keep completed but not yet presented frames available to the producer/display pair.
    /// Used by PICO-8, whose picture stream benefits from draining a short backlog in order.
    pub const fn new_retaining_pending() -> Self {
        Self(Mutex::new(RefCell::new(Slots {
            pictures: [None, None, None, None],
            generations: [None; MAX_PICTURES],
            picture_count: MAX_PICTURES,
            requested_picture_count: MAX_PICTURES,
            latest: None,
            generation: 0,
            presented: None,
            retain_pending: true,
            pending_peak: 0,
        })))
    }

    /// Make the configured pictures (kept between games of the same size) and
    /// forget the newest frame. False if memory ran out.
    pub fn allocate(&self, width: u32, height: u32) -> bool {
        let picture_count = self.0.lock(|slots| slots.borrow().requested_picture_count);
        let fits = self.0.lock(|slots| {
            slots.borrow().pictures[..picture_count].iter().all(|p| p.as_ref().is_some_and(|p| (p.width, p.height) == (width, height)))
        });
        if !fits {
            self.0.lock(|slots| slots.borrow_mut().pictures = [None, None, None, None]);
            let mut pictures = [None, None, None, None];
            let mut active_picture_count = picture_count;
            for (index, slot) in pictures[..picture_count].iter_mut().enumerate() {
                let Some(picture) = Image::blank(width, height) else {
                    // The extra PICO queue slot is an optimization, not a
                    // requirement for starting a cart. Retain the three-slot
                    // operation if PSRAM can provide only the original count.
                    if picture_count == MAX_PICTURES && index + 1 == MAX_PICTURES {
                        active_picture_count = MAX_PICTURES - 1;
                        break;
                    }
                    return false;
                };
                *slot = Some(picture);
            }
            self.0.lock(|slots| {
                let mut slots = slots.borrow_mut();
                slots.pictures = pictures;
                slots.picture_count = active_picture_count;
            });
        }
        self.0.lock(|slots| {
            let mut slots = slots.borrow_mut();
            slots.latest = None;
            slots.generations = [None; MAX_PICTURES];
            slots.pending_peak = 0;
            // A new cart/session establishes a fresh queue boundary. Generation
            // remains monotonic so a renderer already in flight can finish safely.
            if slots.retain_pending {
                slots.presented = Some(slots.generation);
            }
        });
        true
    }

    /// A picture that is not the newest frame, to draw the next one into.
    pub fn take_free(&self) -> Option<Drawing> {
        self.0.lock(|slots| {
            let mut slots = slots.borrow_mut();
            let latest = slots.latest;
            if slots.retain_pending {
                let available = core::array::from_fn(|index| {
                    index < slots.picture_count && slots.pictures[index].is_some()
                });
                let candidate = oldest_reusable_index(
                    &slots.generations,
                    available,
                    slots.picture_count,
                    latest,
                    slots.presented,
                    slots.generation,
                )?;
                return slots.pictures[candidate]
                    .take()
                    .map(|image| Drawing { index: candidate, image });
            }
            let picture_count = slots.picture_count;
            slots.pictures[..picture_count].iter_mut().enumerate().find_map(|(index, slot)| {
                (latest != Some(index)).then(|| slot.take()).flatten().map(|image| Drawing { index, image })
            })
        })
    }

    /// Make a drawn picture the newest frame.
    pub fn publish(&self, drawing: Drawing) {
        self.0.lock(|slots| {
            let mut slots = slots.borrow_mut();
            slots.pictures[drawing.index] = Some(drawing.image);
            slots.latest = Some(drawing.index);
            slots.generation = slots.generation.wrapping_add(1);
            slots.generations[drawing.index] = Some(slots.generation);
            let pending = pending_count(&slots.generations, slots.picture_count, slots.presented);
            slots.pending_peak = slots.pending_peak.max(pending as u8);
        });
    }

    /// The sequence number of the newest completed picture.
    pub fn generation(&self) -> Option<u32> {
        self.0.lock(|slots| {
            let slots = slots.borrow();
            slots.latest.map(|_| slots.generation)
        })
    }

    /// [`Self::blit_latest`], then blend `blends` over it, in one job. The
    /// PPA always smooths, which blurs pixel art enlarged 2.6-3.75 times, so
    /// the picture is first enlarged by the whole part of `scale` (exact
    /// squares, by DMA) into `sharp`, and the PPA only scales the rest: just
    /// the squares' edges soften. Without memory for `sharp`, the plain
    /// scale.
    pub async fn blit_latest_sharp_blended(
        &self,
        fb: &mut platform::board::FrameBuffer<'_>,
        x: u32,
        y: u32,
        scale: f32,
        sharp: &mut Option<Image>,
        blends: &[platform::board::Blend],
    ) -> Option<(u32, bool)> {
        let (index, image, generation) = self.0.lock(|slots| {
            let mut slots = slots.borrow_mut();
            let index = slots.latest?;
            Some((index, slots.pictures[index].take()?, slots.generation))
        })?;
        // At most 2x: a 3x copy (720x480) took the PPA 13 ms a frame, not 9.
        let factor = (scale as u32).min(2);
        let (w, h) = (image.width * factor, image.height * factor);
        if factor > 1 && sharp.as_ref().is_none_or(|sharp| sharp.pic_w != w || sharp.pic_h != h) {
            *sharp = None;
            *sharp = Image::blank(w, h);
        }
        let enlarged = match sharp.as_mut() {
            Some(sharp) if factor > 1 => sharp.upscale_from(&image, factor).await,
            _ => false,
        };
        let success = if enlarged {
            // The game may reuse its picture while the PPA scales the copy.
            self.0.lock(|slots| slots.borrow_mut().pictures[index] = Some(image));
            match sharp.as_ref() {
                Some(sharp) => fb.blit_scaled_blended_offloaded(sharp, x, y, scale / factor as f32, blends).await,
                None => false,
            }
        } else {
            let success = fb.blit_scaled_blended_offloaded(&image, x, y, scale, blends).await;
            self.0.lock(|slots| slots.borrow_mut().pictures[index] = Some(image));
            success
        };
        Some((generation, success))
    }

    /// Scale the newest frame onto `fb` with the PPA, off the executor
    /// worker. The game cannot reuse that picture until this returns.
    #[allow(dead_code)]
    pub async fn blit_latest(&self, fb: &mut platform::board::FrameBuffer<'_>, x: u32, y: u32, scale: f32) -> Option<u32> {
        let (index, image, generation) = self.0.lock(|slots| {
            let mut slots = slots.borrow_mut();
            let index = slots.latest?;
            Some((index, slots.pictures[index].take()?, slots.generation))
        })?;
        let success = fb.blit_scaled_offloaded(&image, x, y, scale).await;
        self.0.lock(|slots| slots.borrow_mut().pictures[index] = Some(image));
        success.then_some(generation)
    }

    /// Scale the oldest completed frame after the last successful PICO presentation.
    pub async fn blit_next_pending(
        &self,
        fb: &mut platform::board::FrameBuffer<'_>,
        x: u32,
        y: u32,
        scale: f32,
    ) -> Option<u32> {
        let (index, image, generation) = self.0.lock(|slots| {
            let mut slots = slots.borrow_mut();
            let presented = slots.presented?;
            let index = next_pending_index(&slots.generations, slots.picture_count, presented)?;
            Some((index, slots.pictures[index].take()?, slots.generations[index]?))
        })?;
        let success = fb.blit_scaled_offloaded(&image, x, y, scale).await;
        self.0.lock(|slots| slots.borrow_mut().pictures[index] = Some(image));
        success.then_some(generation)
    }

    /// Record a frame only after its panel presentation succeeds.
    pub fn mark_presented(&self, generation: u32) {
        self.0.lock(|slots| slots.borrow_mut().presented = Some(generation));
    }

    /// Completed pictures still waiting to be presented.
    pub fn pending_count(&self) -> u32 {
        self.0.lock(|slots| {
            let slots = slots.borrow();
            let Some(presented) = slots.presented else {
                return 0;
            };
            slots
                .generations[..slots.picture_count]
                .iter()
                .flatten()
                .filter(|&&generation| is_after(generation, presented))
                .count() as u32
        })
    }

    /// Greatest number of completed but unpresented PICO pictures observed since allocation.
    pub fn pending_peak(&self) -> u8 {
        self.0.lock(|slots| slots.borrow().pending_peak)
    }
}

fn is_after(generation: u32, reference: u32) -> bool {
    let distance = generation.wrapping_sub(reference);
    distance != 0 && distance < (1 << 31)
}

fn next_pending_index(generations: &[Option<u32>; MAX_PICTURES], picture_count: usize, presented: u32) -> Option<usize> {
    generations
        .get(..picture_count)?
        .iter()
        .enumerate()
        .filter_map(|(index, generation)| {
            generation
                .filter(|&generation| is_after(generation, presented))
                .map(|generation| (index, generation.wrapping_sub(presented)))
        })
        .min_by_key(|&(_, distance)| distance)
        .map(|(index, _)| index)
}

fn oldest_reusable_index(
    generations: &[Option<u32>; MAX_PICTURES],
    available: [bool; MAX_PICTURES],
    picture_count: usize,
    latest: Option<usize>,
    presented: Option<u32>,
    current: u32,
) -> Option<usize> {
    (0..picture_count)
        .filter(|&index| available[index] && latest != Some(index))
        .filter(|&index| {
            generations[index]
                .is_none_or(|generation| !presented.is_some_and(|p| is_after(generation, p)))
        })
        .max_by_key(|&index| {
            generations[index].map_or(u32::MAX, |g| current.wrapping_sub(g))
        })
}

fn pending_count(
    generations: &[Option<u32>; MAX_PICTURES],
    picture_count: usize,
    presented: Option<u32>,
) -> u32 {
    let Some(presented) = presented else {
        return 0;
    };
    generations[..picture_count]
        .iter()
        .flatten()
        .filter(|&&generation| is_after(generation, presented))
        .count() as u32
}

#[cfg(test)]
mod tests {
    use super::{next_pending_index, oldest_reusable_index, pending_count};

    #[test]
    fn pending_selection_drains_oldest_generation_including_wrap() {
        let generations = [Some(12), Some(10), Some(11), Some(13)];
        assert_eq!(next_pending_index(&generations, 3, 9), Some(1));
        assert_eq!(next_pending_index(&generations, 3, 10), Some(2));
        assert_eq!(next_pending_index(&generations, 3, 12), None);
        assert_eq!(next_pending_index(&generations, 4, 12), Some(3));
        assert_eq!(next_pending_index(&[Some(0), Some(u32::MAX - 1), Some(1), None], 3, u32::MAX - 2), Some(1));
        assert_eq!(next_pending_index(&[Some(0), Some(u32::MAX - 1), Some(1), None], 3, u32::MAX - 1), Some(0));
        assert_eq!(next_pending_index(&[Some(0), None, None, None], 3, u32::MAX), Some(0));
    }

    #[test]
    fn producer_reuses_oldest_presented_or_uninitialized_slot_only() {
        assert_eq!(
            oldest_reusable_index(
                &[Some(13), Some(10), Some(12), None],
                [true; 4],
                3,
                Some(0),
                Some(12),
                13,
            ),
            Some(1),
        );
        assert_eq!(
            oldest_reusable_index(
                &[Some(13), Some(11), Some(12), None],
                [true; 4],
                3,
                Some(0),
                Some(10),
                13,
            ),
            None,
        );
        assert_eq!(
            oldest_reusable_index(
                &[Some(u32::MAX - 1), Some(0), Some(1), None],
                [true; 4],
                3,
                Some(2),
                Some(0),
                1,
            ),
            Some(0),
        );
        assert_eq!(
            oldest_reusable_index(
                &[Some(13), Some(11), Some(12), Some(10)],
                [true; 4],
                3,
                Some(0),
                Some(10),
                13,
            ),
            None,
        );
        assert_eq!(
            oldest_reusable_index(
                &[Some(13), Some(11), Some(12), Some(10)],
                [true; 4],
                4,
                Some(0),
                Some(10),
                13,
            ),
            Some(3),
        );
        let queue = [Some(11), Some(12), Some(13), Some(14)];
        assert_eq!(pending_count(&queue, 3, Some(10)), 3);
        assert_eq!(pending_count(&queue, 4, Some(10)), 4);
    }
}
