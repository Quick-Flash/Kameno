/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

/// The CPU status byte, including the stored break and unused bits.
///
/// Stack operations apply their own B/U rules. Raw state and CPU vectors must
/// round-trip every byte without normalization.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(transparent)]
pub struct CpuStatus(u8);

impl CpuStatus {
    pub const CARRY: u8 = 0x01;
    pub const ZERO: u8 = 0x02;
    pub const INTERRUPT_DISABLE: u8 = 0x04;
    pub const DECIMAL: u8 = 0x08;
    pub const BREAK: u8 = 0x10;
    pub const UNUSED: u8 = 0x20;
    pub const OVERFLOW: u8 = 0x40;
    pub const NEGATIVE: u8 = 0x80;

    #[inline(always)]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    #[inline(always)]
    pub const fn bits(self) -> u8 {
        self.0
    }

    #[inline(always)]
    pub const fn contains(self, mask: u8) -> bool {
        self.0 & mask == mask
    }

    #[inline(always)]
    pub fn set(&mut self, mask: u8, enabled: bool) {
        self.0 = (self.0 & !mask) | if enabled { mask } else { 0 };
    }

    #[inline(always)]
    pub fn update_nz(&mut self, value: u8) {
        self.0 = (self.0 & !(Self::NEGATIVE | Self::ZERO))
            | (value & Self::NEGATIVE)
            | ((value == 0) as u8) << 1;
    }
}

/// Live controller buttons: player 1 occupies the high byte, player 2 the low
/// byte. Each byte is A, B, Select, Start, Up, Down, Left, Right from bit 7 to 0.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(transparent)]
pub struct ControllerButtons(u16);

impl ControllerButtons {
    #[inline(always)]
    pub const fn from_bits(bits: u16) -> Self {
        Self(bits)
    }

    #[inline(always)]
    pub const fn bits(self) -> u16 {
        self.0
    }

    #[inline(always)]
    pub fn player1_serial_bit(self, offset: u8) -> u8 {
        (u32::from(self.0) & 0x8000_u32.wrapping_shr(u32::from(offset)) != 0) as u8
    }

    #[inline(always)]
    pub fn player2_serial_bit(self, offset: u8) -> u8 {
        (u32::from(self.0) & 0x80_u32.wrapping_shr(u32::from(offset)) != 0) as u8
    }
}

/// PPUCTRL, preserving the full register byte.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(transparent)]
pub struct PpuControl(u8);

impl PpuControl {
    #[inline(always)]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    #[inline(always)]
    pub const fn bits(self) -> u8 {
        self.0
    }

    #[inline(always)]
    pub const fn nametable(self) -> u8 {
        self.0 & 3
    }

    #[inline(always)]
    pub const fn address_increment(self) -> u16 {
        if self.0 & 4 != 0 {
            32
        } else {
            1
        }
    }

    #[inline(always)]
    pub const fn sprite_pattern_high(self) -> bool {
        self.0 & 0x08 != 0
    }

    #[inline(always)]
    pub const fn background_pattern_high(self) -> bool {
        self.0 & 0x10 != 0
    }

    #[inline(always)]
    pub const fn large_sprites(self) -> bool {
        self.0 & 0x20 != 0
    }

    #[inline(always)]
    pub const fn master_slave(self) -> bool {
        self.0 & 0x40 != 0
    }

    #[inline(always)]
    pub const fn nmi_enabled(self) -> bool {
        self.0 & 0x80 != 0
    }
}

/// PPUMASK; output callbacks retain the raw register value.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(transparent)]
pub struct PpuMask(u8);

impl PpuMask {
    #[inline(always)]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    #[inline(always)]
    pub const fn bits(self) -> u8 {
        self.0
    }

    #[inline(always)]
    pub const fn grayscale(self) -> bool {
        self.0 & 0x01 != 0
    }

    #[inline(always)]
    pub const fn show_background_left(self) -> bool {
        self.0 & 0x02 != 0
    }

    #[inline(always)]
    pub const fn show_sprites_left(self) -> bool {
        self.0 & 0x04 != 0
    }

    #[inline(always)]
    pub const fn show_background(self) -> bool {
        self.0 & 0x08 != 0
    }

    #[inline(always)]
    pub const fn show_sprites(self) -> bool {
        self.0 & 0x10 != 0
    }

    #[inline(always)]
    pub const fn emphasis(self) -> u8 {
        self.0 >> 5
    }

    #[inline(always)]
    pub const fn rendering_enabled(self) -> bool {
        self.0 & 0x18 != 0
    }
}

/// PPUSTATUS, including the retained low five bits.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(transparent)]
pub struct PpuStatus(u8);

impl PpuStatus {
    #[inline(always)]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    #[inline(always)]
    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const SPRITE_OVERFLOW: u8 = 0x20;
    pub const SPRITE_ZERO_HIT: u8 = 0x40;
    pub const VBLANK: u8 = 0x80;

    #[inline(always)]
    pub const fn contains(self, mask: u8) -> bool {
        self.0 & mask == mask
    }

    #[inline(always)]
    pub fn set(&mut self, mask: u8, enabled: bool) {
        self.0 = (self.0 & !mask) | if enabled { mask } else { 0 };
    }
}

/// Fine-X and write-toggle storage; the unused high nibble is retained.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(transparent)]
pub struct ScrollLatch(u8);

impl ScrollLatch {
    #[inline(always)]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    #[inline(always)]
    pub const fn bits(self) -> u8 {
        self.0
    }

    #[inline(always)]
    pub const fn fine_x(self) -> u8 {
        self.0 & 7
    }

    #[inline(always)]
    pub fn set_fine_x(&mut self, value: u8) {
        self.0 = (self.0 & !7) | (value & 7);
    }

    #[inline(always)]
    pub const fn second_write(self) -> bool {
        self.0 & 8 != 0
    }

    #[inline(always)]
    pub fn set_second_write(&mut self, enabled: bool) {
        self.0 = (self.0 & !8) | ((enabled as u8) << 3);
    }

    /// The legacy state format writes only the low four bits.
    #[inline(always)]
    pub const fn serialized_bits(self) -> u8 {
        self.0 & 0x0f
    }

    /// State restoration leaves the destination's unused high nibble intact.
    #[inline(always)]
    pub fn apply_serialized_bits(&mut self, value: u8) {
        self.0 = (self.0 & 0xf0) | (value & 0x0f);
    }
}

/// Shared v/t scroll word. Bit 15 is retained; bus accesses mask separately.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(transparent)]
pub struct PpuAddress(u16);

impl PpuAddress {
    #[inline(always)]
    pub const fn from_bits(bits: u16) -> Self {
        Self(bits)
    }

    #[inline(always)]
    pub const fn bits(self) -> u16 {
        self.0
    }

    #[inline(always)]
    pub const fn coarse_x(self) -> u8 {
        (self.0 & 0x001f) as u8
    }

    #[inline(always)]
    pub fn set_coarse_x(&mut self, value: u8) {
        self.0 = (self.0 & !0x001f) | u16::from(value & 0x1f);
    }

    #[inline(always)]
    pub const fn coarse_y(self) -> u8 {
        ((self.0 & 0x03e0) >> 5) as u8
    }

    #[inline(always)]
    pub fn set_coarse_y(&mut self, value: u8) {
        self.0 = (self.0 & !0x03e0) | ((u16::from(value) << 5) & 0x03e0);
    }

    #[inline(always)]
    pub const fn nametable(self) -> u8 {
        ((self.0 & 0x0c00) >> 10) as u8
    }

    #[inline(always)]
    pub fn set_nametable(&mut self, value: u8) {
        self.0 = (self.0 & !0x0c00) | ((u16::from(value) << 10) & 0x0c00);
    }

    #[inline(always)]
    pub const fn fine_y(self) -> u8 {
        ((self.0 & 0x7000) >> 12) as u8
    }

    #[inline(always)]
    pub fn set_fine_y(&mut self, value: u8) {
        self.0 = (self.0 & !0x7000) | ((u16::from(value) << 12) & 0x7000);
    }
}

/// Raw sprite attribute byte with named NES bit fields.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(transparent)]
pub struct SpriteAttributes(u8);

impl SpriteAttributes {
    #[inline(always)]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    #[inline(always)]
    pub const fn bits(self) -> u8 {
        self.0
    }

    #[inline(always)]
    pub const fn palette(self) -> u8 {
        self.0 & 3
    }

    #[inline(always)]
    pub const fn behind_background(self) -> bool {
        self.0 & 0x20 != 0
    }

    #[inline(always)]
    pub const fn flip_horizontal(self) -> bool {
        self.0 & 0x40 != 0
    }

    #[inline(always)]
    pub const fn flip_vertical(self) -> bool {
        self.0 & 0x80 != 0
    }
}

/// Raw sprite tile byte. In 8x16 mode bit 0 selects the pattern table and the
/// upper seven bits select an even/odd tile pair.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(transparent)]
pub struct SpriteTile(u8);

impl SpriteTile {
    #[inline(always)]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    #[inline(always)]
    pub const fn bits(self) -> u8 {
        self.0
    }

    #[inline(always)]
    pub const fn pattern_8x16(self) -> bool {
        self.0 & 1 != 0
    }

    #[inline(always)]
    pub const fn tile_index_8x16(self) -> u8 {
        self.0 >> 1
    }

    #[inline(always)]
    pub const fn even_tile_8x16(self) -> u8 {
        self.0 & 0xfe
    }
}

/// One decoded, copied OAM record. The four fields retain the byte layout.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(C)]
pub struct Sprite {
    pub y: u8,
    pub tile: SpriteTile,
    pub attributes: SpriteAttributes,
    pub x: u8,
}

/// The single 256-byte OAM store. Sprite records are decoded by value so no
/// reference into OAM can live across a mapper callback.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(transparent)]
pub struct Oam([u8; 256]);

impl Default for Oam {
    fn default() -> Self {
        Self([0; 256])
    }
}

impl Oam {
    #[inline(always)]
    pub const fn from_bytes(bytes: [u8; 256]) -> Self {
        Self(bytes)
    }

    #[inline(always)]
    pub const fn bytes(&self) -> &[u8; 256] {
        &self.0
    }

    #[inline(always)]
    pub fn bytes_mut(&mut self) -> &mut [u8; 256] {
        &mut self.0
    }

    #[inline(always)]
    pub fn read(&self, address: u8) -> u8 {
        self.0[address as usize]
    }

    #[inline(always)]
    pub fn write(&mut self, address: u8, value: u8) {
        self.0[address as usize] = value;
    }

    #[inline(always)]
    pub fn sprite(&self, index: u8) -> Sprite {
        let start = usize::from(index & 0x3f) * 4;
        let y = self.0[start];
        let tile = self.0[start + 1];
        let attributes = self.0[start + 2];
        let x = self.0[start + 3];
        Sprite {
            y,
            tile: SpriteTile::from_bits(tile),
            attributes: SpriteAttributes::from_bits(attributes),
            x,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ControllerButtons, CpuStatus, Oam, PpuAddress, PpuControl, PpuMask, PpuStatus, ScrollLatch,
        Sprite, SpriteAttributes, SpriteTile,
    };
    use crate::nes::nes_joypad;

    fn joypad(bits: u16) -> nes_joypad {
        nes_joypad {
            offset1: 0,
            offset2: 0,
            mask: 7,
            exp_keyboard: 0,
            buttons: ControllerButtons::from_bits(bits),
        }
    }

    #[test]
    fn controllers_serialize_both_players_independently_and_repeat_after_eight() {
        for bit in 0..8 {
            let mut pad = joypad((0x8000 >> bit) | (0x80 >> (7 - bit)));
            for offset in 0..24 {
                assert_eq!(pad.read(0x4016), ((offset & 7) == bit) as u8);
            }
            assert_eq!(pad.offset2, 0);
            for offset in 0..24 {
                assert_eq!(pad.read(0x4017), ((offset & 7) == (7 - bit)) as u8);
            }
        }
    }

    #[test]
    fn controller_strobe_reads_live_a_buttons_and_resets_only_while_high() {
        let mut pad = joypad(0x8000);
        pad.offset1 = 5;
        pad.offset2 = 3;
        pad.write(1);
        assert_eq!((pad.offset1, pad.offset2, pad.mask), (0, 0, 0));
        for _ in 0..3 {
            assert_eq!(pad.read(0x4016), 1);
            assert_eq!(pad.read(0x4017), 0);
        }
        pad.buttons = ControllerButtons::from_bits(0x0080);
        assert_eq!(pad.read(0x4016), 0);
        assert_eq!(pad.read(0x4017), 1);
        pad.write(0);
        assert_eq!((pad.offset1, pad.offset2, pad.mask), (4, 4, 7));
        assert_eq!(pad.read(0x4017), 0);
        pad.write(1);
        assert_eq!((pad.offset1, pad.offset2), (0, 0));
    }

    #[test]
    fn controller_expansion_and_offset_wrapping_keep_original_behavior() {
        let mut pad = joypad(0x0101);
        pad.offset1 = u8::MAX;
        pad.offset2 = u8::MAX;
        pad.write(4);
        assert_eq!(pad.read(0x4017), 0x1e);
        assert_eq!(pad.offset2, u8::MAX);
        assert_eq!(pad.read(0x4016), 1);
        assert_eq!(pad.offset1, 0);
        pad.write(0);
        assert_eq!(pad.read(0x4017), 1);
        assert_eq!(pad.offset2, 0);
        assert_eq!(pad.read(0x4015), 0);
        assert_eq!((pad.offset1, pad.offset2), (0, 0));
    }

    #[test]
    fn status_nz_preserves_every_other_flag_for_all_bytes() {
        for bits in 0..=u8::MAX {
            for value in 0..=u8::MAX {
                let mut status = CpuStatus::from_bits(bits);
                status.update_nz(value);
                let expected = (bits & 0x7d) | (value & 0x80) | if value == 0 { 2 } else { 0 };
                assert_eq!(
                    status.bits(),
                    expected,
                    "status={bits:02x} value={value:02x}"
                );
            }
        }
    }

    #[test]
    fn status_masks_preserve_unrelated_bits_and_raw_values() {
        for bits in 0..=u8::MAX {
            assert_eq!(CpuStatus::from_bits(bits).bits(), bits);
            for mask in 0..=u8::MAX {
                let mut status = CpuStatus::from_bits(bits);
                assert_eq!(status.contains(mask), bits & mask == mask);
                status.set(mask, true);
                assert_eq!(status.bits(), bits | mask);
                status.set(mask, false);
                assert_eq!(status.bits(), bits & !mask);
            }
        }
        for bits in 0..=u16::MAX {
            assert_eq!(ControllerButtons::from_bits(bits).bits(), bits);
        }
    }

    #[test]
    fn ppu_register_getters_preserve_and_decode_every_byte() {
        for bits in 0..=u8::MAX {
            let control = PpuControl::from_bits(bits);
            assert_eq!(control.bits(), bits);
            assert_eq!(control.nametable(), bits & 3);
            assert_eq!(
                control.address_increment(),
                if bits & 4 == 0 { 1 } else { 32 }
            );
            assert_eq!(control.sprite_pattern_high(), bits & 0x08 != 0);
            assert_eq!(control.background_pattern_high(), bits & 0x10 != 0);
            assert_eq!(control.large_sprites(), bits & 0x20 != 0);
            assert_eq!(control.master_slave(), bits & 0x40 != 0);
            assert_eq!(control.nmi_enabled(), bits & 0x80 != 0);

            let mask = PpuMask::from_bits(bits);
            assert_eq!(mask.bits(), bits);
            assert_eq!(mask.grayscale(), bits & 0x01 != 0);
            assert_eq!(mask.show_background_left(), bits & 0x02 != 0);
            assert_eq!(mask.show_sprites_left(), bits & 0x04 != 0);
            assert_eq!(mask.show_background(), bits & 0x08 != 0);
            assert_eq!(mask.show_sprites(), bits & 0x10 != 0);
            assert_eq!(mask.emphasis(), bits >> 5);
            assert_eq!(mask.rendering_enabled(), bits & 0x18 != 0);

            let status = PpuStatus::from_bits(bits);
            assert_eq!(status.bits(), bits);
            for flag in [
                PpuStatus::SPRITE_OVERFLOW,
                PpuStatus::SPRITE_ZERO_HIT,
                PpuStatus::VBLANK,
            ] {
                assert_eq!(status.contains(flag), bits & flag == flag);
            }

            let scroll = ScrollLatch::from_bits(bits);
            assert_eq!(scroll.bits(), bits);
            assert_eq!(scroll.fine_x(), bits & 7);
            assert_eq!(scroll.second_write(), bits & 8 != 0);
            assert_eq!(scroll.serialized_bits(), bits & 0x0f);
            let mut restored = ScrollLatch::from_bits(!bits);
            restored.apply_serialized_bits(bits);
            assert_eq!(restored.bits(), (!bits & 0xf0) | (bits & 0x0f));
        }
    }

    #[test]
    fn ppu_status_and_scroll_setters_preserve_unrelated_bits() {
        let flags = [
            PpuStatus::SPRITE_OVERFLOW,
            PpuStatus::SPRITE_ZERO_HIT,
            PpuStatus::VBLANK,
        ];
        for bits in 0..=u8::MAX {
            for flag in flags {
                let mut status = PpuStatus::from_bits(bits);
                status.set(flag, true);
                assert_eq!(status.bits(), bits | flag);
                status.set(flag, false);
                assert_eq!(status.bits(), bits & !flag);
            }
            for value in 0..=u8::MAX {
                let mut scroll = ScrollLatch::from_bits(bits);
                scroll.set_fine_x(value);
                assert_eq!(scroll.bits(), (bits & !7) | (value & 7));
                let mut scroll = ScrollLatch::from_bits(bits);
                scroll.set_second_write(value & 1 != 0);
                assert_eq!(scroll.bits(), (bits & !8) | ((value & 1) << 3));
            }
        }
    }

    #[test]
    fn ppu_address_getters_round_trip_all_words() {
        for bits in 0..=u16::MAX {
            let address = PpuAddress::from_bits(bits);
            assert_eq!(address.bits(), bits);
            assert_eq!(address.coarse_x(), (bits & 0x001f) as u8);
            assert_eq!(address.coarse_y(), ((bits & 0x03e0) >> 5) as u8);
            assert_eq!(address.nametable(), ((bits & 0x0c00) >> 10) as u8);
            assert_eq!(address.fine_y(), ((bits & 0x7000) >> 12) as u8);
        }
    }

    #[test]
    fn ppu_address_setters_truncate_and_preserve_every_other_bit() {
        for bits in 0..=u16::MAX {
            for value in 0..32 {
                let mut address = PpuAddress::from_bits(bits);
                address.set_coarse_x(value);
                assert_eq!(address.bits(), (bits & !0x001f) | u16::from(value));

                let mut address = PpuAddress::from_bits(bits);
                address.set_coarse_y(value);
                assert_eq!(address.bits(), (bits & !0x03e0) | (u16::from(value) << 5));
            }
            for value in 0..4 {
                let mut address = PpuAddress::from_bits(bits);
                address.set_nametable(value);
                assert_eq!(address.bits(), (bits & !0x0c00) | (u16::from(value) << 10));
            }
            for value in 0..8 {
                let mut address = PpuAddress::from_bits(bits);
                address.set_fine_y(value);
                assert_eq!(address.bits(), (bits & !0x7000) | (u16::from(value) << 12));
            }
        }
    }

    #[test]
    fn sprite_attribute_and_tile_fields_preserve_and_decode_all_bytes() {
        for bits in 0..=u8::MAX {
            let attributes = SpriteAttributes::from_bits(bits);
            assert_eq!(attributes.bits(), bits);
            assert_eq!(attributes.palette(), bits & 3);
            assert_eq!(attributes.behind_background(), bits & 0x20 != 0);
            assert_eq!(attributes.flip_horizontal(), bits & 0x40 != 0);
            assert_eq!(attributes.flip_vertical(), bits & 0x80 != 0);

            let tile = SpriteTile::from_bits(bits);
            assert_eq!(tile.bits(), bits);
            assert_eq!(tile.pattern_8x16(), bits & 1 != 0);
            assert_eq!(tile.tile_index_8x16(), bits >> 1);
            assert_eq!(tile.even_tile_8x16(), bits & 0xfe);
        }
        assert_eq!(core::mem::size_of::<Sprite>(), 4);
        assert_eq!(core::mem::align_of::<Sprite>(), 1);
    }

    #[test]
    fn oam_reads_writes_and_decodes_all_addresses_and_sprites() {
        let mut oam = Oam::default();
        for address in 0..=u8::MAX {
            oam.write(address, address ^ 0xa5);
            assert_eq!(oam.read(address), address ^ 0xa5);
        }
        assert_eq!(core::mem::size_of::<Oam>(), 256);
        assert_eq!(core::mem::align_of::<Oam>(), 1);

        for index in 0..64_u8 {
            let start = usize::from(index) * 4;
            let sprite = oam.sprite(index);
            assert_eq!(
                sprite,
                Sprite {
                    y: (start as u8) ^ 0xa5,
                    tile: SpriteTile::from_bits(((start + 1) as u8) ^ 0xa5),
                    attributes: SpriteAttributes::from_bits(((start + 2) as u8) ^ 0xa5),
                    x: ((start + 3) as u8) ^ 0xa5,
                }
            );
            assert_eq!(oam.sprite(index + 64), sprite);
        }
        assert_eq!(oam.bytes().len(), 256);
    }

    #[test]
    fn register_storage_has_integer_size_and_alignment() {
        assert_eq!(core::mem::size_of::<CpuStatus>(), 1);
        assert_eq!(core::mem::align_of::<CpuStatus>(), 1);
        assert_eq!(core::mem::size_of::<ControllerButtons>(), 2);
        assert_eq!(core::mem::align_of::<ControllerButtons>(), 2);
        assert_eq!(core::mem::size_of::<nes_joypad>(), 6);
        assert_eq!(core::mem::align_of::<nes_joypad>(), 2);
        assert_eq!(core::mem::offset_of!(crate::nes::nes_cpu, status), 6);
        // Fixed-width bank enums replace pointers; host and ARM share this layout.
        // Includes the 16-byte fetch line/tag, four banks, and controller state.
        assert_eq!(core::mem::size_of::<crate::nes::PrgBank>(), 8);
        assert_eq!(core::mem::align_of::<crate::nes::PrgBank>(), 4);
        assert_eq!(core::mem::offset_of!(crate::nes::nes_cpu, prg_banks), 36);
        assert_eq!(core::mem::size_of::<crate::nes::nes_cpu>(), 76);
        assert_eq!(core::mem::align_of::<crate::nes::nes_cpu>(), 4);
    }
}
