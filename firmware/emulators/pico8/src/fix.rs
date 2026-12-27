/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! PICO-8 numbers: signed 16.16 fixed point that wraps on overflow.

use alloc::string::String;

/// A PICO-8 number: 16 integer bits and 16 fraction bits, two's complement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fix(pub i32);

impl Fix {
    pub const ZERO: Fix = Fix(0);
    pub const ONE: Fix = Fix(0x1_0000);
    pub const MAX: Fix = Fix(i32::MAX);
    pub const MIN: Fix = Fix(i32::MIN);

    pub const fn from_int(value: i32) -> Fix {
        Fix(value.wrapping_shl(16))
    }

    /// The integer part, rounded down (`flr`).
    pub const fn floor(self) -> i32 {
        self.0 >> 16
    }

    pub const fn ceil(self) -> i32 {
        (self.0.wrapping_add(0xffff)) >> 16
    }

    pub const fn add(self, other: Fix) -> Fix {
        Fix(self.0.wrapping_add(other.0))
    }

    pub const fn sub(self, other: Fix) -> Fix {
        Fix(self.0.wrapping_sub(other.0))
    }

    pub const fn neg(self) -> Fix {
        Fix(self.0.wrapping_neg())
    }

    pub const fn mul(self, other: Fix) -> Fix {
        Fix(((self.0 as i64 * other.0 as i64) >> 16) as i32)
    }

    /// Division; dividing by zero gives the largest number of the
    /// dividend's sign, as PICO-8 does.
    pub const fn div(self, other: Fix) -> Fix {
        if other.0 == 0 {
            return if self.0 < 0 { Fix(-0x7fff_ffff) } else { Fix(0x7fff_ffff) };
        }
        // By 32-bit steps: 64-bit division is a slow call on the frame.
        let (a, b) = (self.0.unsigned_abs(), other.0.unsigned_abs());
        let (whole, rest) = (a / b, a % b);
        // Sixteen more bits, estimated from the divisor's top half: at most
        // two too many.
        let shift = b.leading_zeros();
        let mut more = (rest << shift) / (b << shift >> 16);
        let mut left = ((rest as u64) << 16).wrapping_sub(more as u64 * b as u64) as i64;
        while left < 0 {
            more -= 1;
            left += b as i64;
        }
        let quotient = (whole << 16).wrapping_add(more) as i32;
        Fix(if (self.0 < 0) != (other.0 < 0) { quotient.wrapping_neg() } else { quotient })
    }

    /// Integer division `\`: the quotient rounded down. The raw values'
    /// ratio is the numbers' ratio, so this divides them directly.
    pub fn idiv(self, other: Fix) -> Fix {
        if other.0 == 0 {
            return self.div(other);
        }
        let (a, b) = (self.0, other.0);
        let quotient = a.wrapping_div(b) - i32::from(a.wrapping_rem(b) != 0 && (a < 0) != (b < 0));
        Fix::from_int(quotient)
    }

    /// Modulo with the sign of the divisor (`a - flr(a/b)*b`); zero divisor
    /// gives zero.
    pub fn modulo(self, other: Fix) -> Fix {
        if other.0 == 0 {
            return Fix::ZERO;
        }
        let rest = self.0.wrapping_rem(other.0);
        Fix(if rest < 0 { rest.wrapping_add(other.0.wrapping_abs()) } else { rest })
    }

    /// The square root, rounded down; 0 for negative numbers.
    pub fn sqrt(self) -> Fix {
        // The integer root of the raw value times 2^16, two bits of that at
        // a time (24 pairs in all).
        let Ok(value @ 1..) = u32::try_from(self.0) else { return Fix::ZERO };
        let skipped = value.leading_zeros() / 2;
        let mut bits = value << (2 * skipped);
        let (mut root, mut rest) = (0u32, 0u32);
        for _ in skipped..24 {
            rest = rest << 2 | bits >> 30;
            bits <<= 2;
            root <<= 1;
            if rest > 2 * root {
                rest -= 2 * root + 1;
                root += 1;
            }
        }
        Fix(root as i32)
    }

    pub fn pow(self, exponent: Fix) -> Fix {
        // The usual ones without `f64`, which the frame has no hardware for.
        const HALF: i32 = 0x8000;
        const TWO: i32 = 0x2_0000;
        const THREE: i32 = 0x3_0000;
        let raw = self.0 as i64;
        let exact = match exponent.0 {
            HALF => return self.sqrt(),
            TWO if raw.abs() < 1 << 26 => (raw * raw) >> 16,
            THREE if raw.abs() < 1 << 20 => {
                let cube = (raw * raw * raw).unsigned_abs() as i64 >> 32;
                if raw < 0 { -cube } else { cube }
            }
            _ => return Fix::from_f64(powf(self.to_f64(), exponent.to_f64())),
        };
        Fix(exact.min(i32::MAX as i64) as i32)
    }

    pub fn to_f64(self) -> f64 {
        self.0 as f64 / 65536.0
    }

    /// Nearest representable number, truncating toward zero like PICO-8's
    /// number parser, and saturating on overflow.
    pub fn from_f64(value: f64) -> Fix {
        let scaled = value * 65536.0;
        if scaled >= i32::MAX as f64 {
            Fix::MAX
        } else if scaled <= i32::MIN as f64 {
            Fix::MIN
        } else {
            Fix(scaled as i32)
        }
    }

    /// Format as PICO-8's `tostr` does: up to four decimals, trailing zeros
    /// removed.
    pub fn format(self, out: &mut String) {
        let mut buffer = [0; 12];
        out.extend(self.digits(&mut buffer).iter().map(|&byte| char::from(byte)));
    }

    /// The text of [`Self::format`], in the end of `buffer`.
    pub fn digits(self, buffer: &mut [u8; 12]) -> &[u8] {
        let magnitude = self.0.unsigned_abs();
        let mut whole = magnitude >> 16;
        // Four decimal digits, rounded.
        let mut fraction = ((magnitude & 0xffff) * 10000 + 0x8000) >> 16;
        if fraction >= 10000 {
            whole += 1;
            fraction -= 10000;
        }
        let negative = self.0 < 0 && (whole != 0 || fraction != 0);
        // At most "-32768.9999": 11 bytes.
        let mut at = buffer.len();
        let mut push = |byte: u8| {
            at -= 1;
            buffer[at] = byte;
        };
        if fraction != 0 {
            let mut places = 4;
            while fraction % 10 == 0 {
                fraction /= 10;
                places -= 1;
            }
            for _ in 0..places {
                push(b'0' + (fraction % 10) as u8);
                fraction /= 10;
            }
            push(b'.');
        }
        loop {
            push(b'0' + (whole % 10) as u8);
            whole /= 10;
            if whole == 0 {
                break;
            }
        }
        if negative {
            push(b'-');
        }
        &buffer[at..]
    }

    /// Parse a PICO-8 number literal or `tonum` string: decimal, `0x` hex
    /// and `0b` binary, each with an optional fraction, and an optional
    /// leading minus sign.
    pub fn parse(text: &str) -> Option<Fix> {
        let text = text.trim();
        let (negative, body) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let value = if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
            parse_radix(hex, 16, 4)?
        } else if let Some(binary) = body.strip_prefix("0b").or_else(|| body.strip_prefix("0B")) {
            parse_radix(binary, 2, 1)?
        } else {
            parse_decimal(body)?
        };
        Some(if negative { value.neg() } else { value })
    }
}

/// Integer and fraction digits in base `radix` (`bits` bits per digit).
fn parse_radix(text: &str, radix: u32, bits: u32) -> Option<Fix> {
    let (integer, fraction) = text.split_once('.').unwrap_or((text, ""));
    if integer.is_empty() && fraction.is_empty() {
        return None;
    }
    let mut value: u32 = 0;
    for c in integer.chars() {
        value = value.wrapping_mul(radix).wrapping_add(c.to_digit(radix)?);
    }
    let mut raw = value.wrapping_shl(16);
    let mut shift = 16i32;
    for c in fraction.chars() {
        shift -= bits as i32;
        let digit = c.to_digit(radix)?;
        if shift >= 0 {
            raw |= digit << shift;
        } else if shift > -(bits as i32) {
            raw |= digit >> -shift;
        }
    }
    Some(Fix(raw as i32))
}

fn parse_decimal(text: &str) -> Option<Fix> {
    if text.is_empty() {
        return None;
    }
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(i) => (&text[..i], text[i + 1..].parse::<i32>().ok()?),
        None => (text, 0),
    };
    let (integer, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if integer.is_empty() && fraction.is_empty() {
        return None;
    }
    // A short whole number, by far the most common.
    if fraction.is_empty() && exponent == 0 && integer.len() <= 9 && integer.bytes().all(|c| c.is_ascii_digit()) {
        return Some(Fix::from_int(integer.bytes().fold(0, |value, c| value * 10 + i32::from(c - b'0'))));
    }
    let mut value = 0f64;
    for c in integer.chars() {
        value = value * 10.0 + c.to_digit(10)? as f64;
    }
    let mut scale = 0.1;
    for c in fraction.chars() {
        value += c.to_digit(10)? as f64 * scale;
        scale /= 10.0;
    }
    for _ in 0..exponent.unsigned_abs() {
        if exponent > 0 {
            value *= 10.0;
        } else {
            value /= 10.0;
        }
    }
    // Wrap the integer part to 16 bits as PICO-8 does for large literals.
    let raw = (value * 65536.0) as i64;
    Some(Fix(raw as i32))
}

/// `floor` for f64 without std.
fn libm_floor(value: f64) -> f64 {
    let truncated = value as i64 as f64;
    if truncated > value { truncated - 1.0 } else { truncated }
}

/// `x^y` for f64 without std: exact repeated multiplication for integer
/// exponents, otherwise `exp(y * ln x)` by series.
fn powf(base: f64, exponent: f64) -> f64 {
    if exponent == libm_floor(exponent) && exponent.abs() < 64.0 {
        let mut result = 1.0;
        for _ in 0..exponent.abs() as u32 {
            result *= base;
        }
        return if exponent < 0.0 { 1.0 / result } else { result };
    }
    if base <= 0.0 {
        return 0.0;
    }
    exp(exponent * ln(base))
}

fn ln(x: f64) -> f64 {
    // ln(x) = 2 atanh((x-1)/(x+1)), after scaling x into [0.5, 2).
    let mut x = x;
    let mut k = 0;
    while x > 2.0 {
        x /= 2.0;
        k += 1;
    }
    while x < 0.5 {
        x *= 2.0;
        k -= 1;
    }
    let y = (x - 1.0) / (x + 1.0);
    let (mut term, mut sum, y2) = (y, 0.0, y * y);
    let mut n = 1.0;
    while n < 40.0 {
        sum += term / n;
        term *= y2;
        n += 2.0;
    }
    2.0 * sum + k as f64 * core::f64::consts::LN_2
}

fn exp(x: f64) -> f64 {
    // e^x = 2^k * e^r with r small.
    let k = libm_floor(x / core::f64::consts::LN_2 + 0.5);
    let r = x - k * core::f64::consts::LN_2;
    let (mut term, mut sum) = (1.0, 1.0);
    for n in 1..20 {
        term *= r / n as f64;
        sum += term;
    }
    let mut result = sum;
    for _ in 0..k.abs() as u32 {
        if k > 0.0 {
            result *= 2.0;
        } else {
            result /= 2.0;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: Fix) -> String {
        let mut out = String::new();
        value.format(&mut out);
        out
    }

    #[test]
    fn arithmetic_wraps_and_divides_like_pico8() {
        assert_eq!(Fix::from_int(32767).add(Fix::ONE), Fix::from_int(-32768));
        assert_eq!(Fix::from_int(7).div(Fix::from_int(2)), Fix(0x3_8000));
        assert_eq!(Fix::ONE.div(Fix::ZERO), Fix(0x7fff_ffff));
        assert_eq!(Fix::from_int(-7).modulo(Fix::from_int(3)), Fix::from_int(2));
        assert_eq!(Fix::from_int(-7).idiv(Fix::from_int(2)), Fix::from_int(-4));
        assert_eq!(Fix::from_int(2).pow(Fix::from_int(10)), Fix::from_int(1024));
    }

    /// Against the plain definitions, in 64 bits and `f64`.
    #[test]
    fn short_ways_give_the_same() {
        let mut state = 1u32;
        let mut random = move || {
            state = state.wrapping_mul(0x2c92_77b5).wrapping_add(0xac56_4b05);
            (state ^ state >> 15) as i32
        };
        let edges = [0, 1, -1, 2, 0xffff, 0x1_0000, -0x1_0000, 0x1_0001, i32::MAX, i32::MIN, i32::MIN + 1, -0x8000];
        let pairs = edges.iter().flat_map(|&a| edges.map(|b| (a, b)));
        let randoms = (0..200_000).map(|_| (random() >> (random() & 31), random() >> (random() & 31)));
        for (a, b) in pairs.chain(randoms) {
            let (x, y) = (Fix(a), Fix(b));
            if b != 0 {
                let (a, b) = (a as i64, b as i64);
                assert_eq!(x.div(y).0, ((a << 16) / b) as i32, "{a} / {b}");
                let down = a / b - i64::from(a % b != 0 && (a < 0) != (b < 0));
                assert_eq!(x.idiv(y), Fix::from_int(down as i32), "{a} \\ {b}");
                assert_eq!(x.modulo(y).0, a.rem_euclid(b.abs()) as i32, "{a} % {b}");
            }
            assert_eq!(x.sqrt().0, ((a.max(0) as u64) << 16).isqrt() as i32, "root of {a}");
            for (exponent, whole) in [(2.0, 2), (3.0, 3)] {
                let plain = Fix::from_f64(powf(x.to_f64(), exponent)).0;
                assert!(x.pow(Fix::from_int(whole)).0.abs_diff(plain) <= u32::from(whole == 3), "{a} ^ {whole}");
            }
        }
        assert_eq!(Fix::from_int(4).pow(Fix(0x8000)), Fix::from_int(2));
        assert_eq!(Fix::parse("123"), Some(Fix::from_int(123)));
    }

    #[test]
    fn formats_four_decimals() {
        assert_eq!(text(Fix::ONE.div(Fix::from_int(3))), "0.3333");
        assert_eq!(text(Fix::from_int(-5)), "-5");
        assert_eq!(text(Fix(0x8000)), "0.5");
        assert_eq!(text(Fix::from_int(12)), "12");
        assert_eq!(text(Fix(i32::MIN)), "-32768");
        assert_eq!(text(Fix(i32::MIN + 1)), "-32768");
        assert_eq!(text(Fix(i32::MIN + 7)), "-32767.9999");
        assert_eq!(text(Fix(i32::MAX)), "32768");
        assert_eq!(text(Fix(-1)), "0");
        assert_eq!(text(Fix(0x0a3d)), "0.04");
    }

    #[test]
    fn parses_literals() {
        assert_eq!(Fix::parse("0x10"), Some(Fix::from_int(16)));
        assert_eq!(Fix::parse("0x.8"), Some(Fix(0x8000)));
        assert_eq!(Fix::parse("0b101.1"), Some(Fix(0x5_8000)));
        assert_eq!(Fix::parse("1.5"), Some(Fix(0x1_8000)));
        assert_eq!(Fix::parse("-2"), Some(Fix::from_int(-2)));
        assert_eq!(Fix::parse("abc"), None);
    }
}
