/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

/// A number at the start of `s`, in 48ths: whole ("2"), a fraction
/// ("1/2") or a decimal ("1.5"); whether it was whole; and the rest.
pub(super) fn number(s: &str) -> Option<(u32, bool, &str)> {
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let n = digits(s);
    if n == 0 || n > 4 {
        return None;
    }
    let whole: u32 = s[..n].parse().ok()?;
    let rest = &s[n..];
    if let Some(after) = rest.strip_prefix('/') {
        let d = digits(after);
        let den: u32 = after.get(..d)?.parse().ok().filter(|&d| d > 0 && d <= 48)?;
        return Some((whole * 48 / den, false, &after[d..]));
    }
    if let Some(after) = rest.strip_prefix('.') {
        let d = digits(after);
        if d > 0 {
            let frac: u32 = after[..d.min(2)].parse().ok()?;
            let scale = if d == 1 { 10 } else { 100 };
            return Some((whole * 48 + frac * 48 / scale, false, &after[d..]));
        }
    }
    Some((whole * 48, true, rest))
}

/// An amount at the start of an ingredient ("2", "1.5", "1/2", "1 3/4",
/// "2-3"), in 48ths (a range's top too), and the rest of the line.
pub(super) fn amount(line: &str) -> Option<(u32, Option<u32>, &str)> {
    let (mut lo, whole, mut rest) = number(line)?;
    // "1 3/4".
    if whole
        && let Some((frac, false, after)) = rest.strip_prefix(' ').and_then(number)
        && frac < 48
        && rest[1..].split(' ').next().is_some_and(|w| w.contains('/'))
    {
        (lo, rest) = (lo + frac, after);
    }
    let (hi, rest) = match rest.strip_prefix('-').and_then(number) {
        Some((hi, _, after)) => (Some(hi), after),
        None => (None, rest),
    };
    Some((lo, hi, rest.trim_start()))
}

/// `v` 48ths as "2", "1 1/2", "3/4" or "0.4".
fn write_amount(w: &mut impl core::fmt::Write, v: u32) {
    const FRACTIONS: [(u32, &str); 12] = [
        (3, "1/16"),
        (6, "1/8"),
        (8, "1/6"),
        (12, "1/4"),
        (16, "1/3"),
        (18, "3/8"),
        (24, "1/2"),
        (30, "5/8"),
        (32, "2/3"),
        (36, "3/4"),
        (40, "5/6"),
        (42, "7/8"),
    ];
    let (whole, rest) = (v / 48, v % 48);
    let _ = match (whole, rest, FRACTIONS.iter().find(|(f, _)| *f == rest)) {
        (w0, 0, _) => write!(w, "{w0}"),
        (0, _, Some((_, f))) => write!(w, "{f}"),
        (w0, _, Some((_, f))) => write!(w, "{w0} {f}"),
        (w0, r, None) => write!(w, "{w0}.{}", (r * 10 + 24) / 48),
    };
}

/// An ingredient's amount times `scale`, into `buf` ("" when it has none).
pub(super) fn scaled<'a>(line: &str, (num, den): (u32, u32), buf: &'a mut [u8; 24]) -> (&'a str, bool) {
    use core::fmt::Write;
    let Some((lo, hi, _)) = amount(line) else {
        return ("", false);
    };
    let mut w = Text { buf, len: 0 };
    write_amount(&mut w, (lo * num + den / 2) / den);
    if let Some(hi) = hi {
        let _ = w.write_str("-");
        write_amount(&mut w, (hi * num + den / 2) / den);
    }
    let Text { buf, len } = w;
    (core::str::from_utf8(&buf[..len]).unwrap_or(""), true)
}
