/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! RGB565 pictures shared by a game and the display: the game draws
//! into one that is not the newest, publishes it, and the display scales
//! it onto the panel. Neither side ever waits for the other.

use core::cell::RefCell;

use embassy_sync::blocking_mutex::{Mutex, raw::CriticalSectionRawMutex};
use platform::gfx::Image;

pub const MAX_PICTURES: usize = 4;

struct Slots {
    pictures: [Option<Image>; MAX_PICTURES],
    generations: [Option<u32>; MAX_PICTURES],
    picture_count: usize,
    requested_picture_count: usize,
    latest: Option<usize>,
    generation: u32,
    /// The number of the newest frame [`Pictures::publish_in_order`] took.
    newest: Option<u32>,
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

impl Drawing {
    /// Which of the pictures it is.
    pub const fn index(&self) -> usize {
        self.index
    }
}

impl Slots {
    fn publish(&mut self, drawing: Drawing) {
        self.pictures[drawing.index] = Some(drawing.image);
        self.latest = Some(drawing.index);
        self.generation = self.generation.wrapping_add(1);
        self.generations[drawing.index] = Some(self.generation);
        let pending = pending_count(&self.generations, self.picture_count, self.presented);
        self.pending_peak = self.pending_peak.max(pending as u8);
    }
}

impl Pictures {
    /// `count` pictures (at most [`MAX_PICTURES`]): the newest, the one the
    /// display scales, and one for each that is drawn at a time.
    pub const fn with_count(count: usize) -> Self {
        Self(Mutex::new(RefCell::new(Slots {
            pictures: [None, None, None, None],
            generations: [None; MAX_PICTURES],
            picture_count: count,
            requested_picture_count: count,
            latest: None,
            generation: 0,
            newest: None,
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
            newest: None,
            presented: None,
            retain_pending: true,
            pending_peak: 0,
        })))
    }

    /// Make the configured pictures and forget the newest frame. False if memory ran out.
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
            slots.newest = None;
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

    /// The game has ended: free its pictures. They lie behind its ROM, where
    /// they would split the space the next ROM needs in one piece.
    pub async fn release(&self) {
        // The display may be scaling one: it gives it back within a frame.
        for _ in 0..100 {
            let lent = self.0.lock(|slots| {
                let slots = slots.borrow();
                let held = slots.pictures[..slots.picture_count].iter().flatten().count();
                held != 0 && held != slots.picture_count
            });
            if !lent {
                break;
            }
            embassy_time::Timer::after_millis(1).await;
        }
        let pictures = self.0.lock(|slots| {
            let mut slots = slots.borrow_mut();
            slots.latest = None;
            core::mem::take(&mut slots.pictures)
        });
        drop(pictures);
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
            // Rather one that was shown; else the oldest that was not.
            let presented = slots.presented;
            let index = (0..slots.picture_count)
                .filter(|&index| latest != Some(index) && slots.pictures[index].is_some())
                .min_by_key(|&index| {
                    let generation = slots.generations[index]?;
                    presented.filter(|&p| is_after(generation, p)).map(|p| generation.wrapping_sub(p))
                })?;
            slots.generations[index] = None;
            slots.pictures[index].take().map(|image| Drawing { index, image })
        })
    }

    /// Make a drawn picture the newest frame.
    pub fn publish(&self, drawing: Drawing) {
        self.0.lock(|slots| slots.borrow_mut().publish(drawing));
    }

    /// [`Self::publish`] the picture of a game's frame. Its generation is that
    /// frame's number, so frames without a new picture leave a gap.
    pub fn publish_frame(&self, drawing: Drawing, number: u32) {
        self.0.lock(|slots| {
            let mut slots = slots.borrow_mut();
            slots.generation = number.wrapping_sub(1);
            slots.publish(drawing);
        });
    }

    /// Give a picture back that is not worth showing.
    pub fn give_back(&self, drawing: Drawing) {
        self.0.lock(|slots| slots.borrow_mut().pictures[drawing.index] = Some(drawing.image));
    }

    /// [`Self::publish`] frame `number`, unless a later one was published
    /// already: then its picture is only given back.
    pub fn publish_in_order(&self, drawing: Drawing, number: u32) {
        self.0.lock(|slots| {
            let mut slots = slots.borrow_mut();
            if slots.newest.is_none_or(|newest| is_after(number, newest)) {
                slots.newest = Some(number);
                slots.publish(drawing);
            } else {
                // Its number stays unused: the display counts it as missed.
                slots.generation = slots.generation.wrapping_add(1);
                slots.pictures[drawing.index] = Some(drawing.image);
            }
        });
    }

    /// The sequence number of the newest completed picture.
    pub fn generation(&self) -> Option<u32> {
        self.0.lock(|slots| {
            let slots = slots.borrow();
            slots.generations[slots.latest?]
        })
    }

    /// Scale the oldest picture not shown yet, or else the newest, then blend
    /// `blends` over it, in one job: when two are done at nearly the same time,
    /// both show. False if the scale or a blend was refused.
    pub async fn blit_next_blended(
        &self,
        fb: &mut platform::board::FrameBuffer<'_>,
        x: u32,
        y: u32,
        scale: f32,
        blends: &[platform::board::Blend],
    ) -> Option<(u32, bool)> {
        let (index, image, generation) = self.0.lock(|slots| {
            let mut slots = slots.borrow_mut();
            let next = slots.presented.and_then(|p| next_pending_index(&slots.generations, slots.picture_count, p));
            let index = next.or(slots.latest)?;
            let generation = slots.generations[index]?;
            Some((index, slots.pictures[index].take()?, generation))
        })?;
        let success = fb.blit_scaled_blended_offloaded(&image, x, y, scale, blends).await;
        self.0.lock(|slots| {
            let mut slots = slots.borrow_mut();
            slots.pictures[index] = Some(image);
            slots.presented = Some(generation);
        });
        Some((generation, success))
    }

    /// Scale the oldest frame not shown yet, or else the newest, onto `fb`
    /// with the PPA, off the executor worker. The game cannot reuse that
    /// picture until this returns.
    #[allow(dead_code)]
    pub async fn blit_console(&self, fb: &mut platform::board::FrameBuffer<'_>, max_width: u32, lines: bool, blends: &[platform::board::Blend], dirty: bool) -> Option<(u32, bool)> {
        let (index, image, generation) = self.0.lock(|slots| {
            let mut slots = slots.borrow_mut();
            let next = slots.presented.and_then(|p| next_pending_index(&slots.generations, slots.picture_count, p));
            let index = next.or(slots.latest)?;
            let generation = slots.generations[index]?;
            Some((index, slots.pictures[index].take()?, generation))
        })?;
        let (success, blended) = fb.blit_console(&image, max_width, lines, blends, dirty).await;
        self.0.lock(|slots| {
            let mut slots = slots.borrow_mut();
            slots.pictures[index] = Some(image);
            slots.presented = Some(generation);
        });
        success.then_some((generation, blended))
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
