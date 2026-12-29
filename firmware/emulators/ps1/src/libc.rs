// SPDX-License-Identifier: GPL-3.0-or-later

//! The part of a C library that the core uses, on the frame. `mem*` come from
//! the compiler's builtins. There are no files: every open fails.

use core::ffi::{VaList, c_char, c_int, c_long, c_ulong, c_void};

// --- heap: `malloc` and friends are esp-alloc's, on the same heap as Rust's ---

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

// --- strings ---
// SAFETY, throughout: C strings and buffers as the C standard requires them.

unsafe fn at(s: *const c_char, i: usize) -> u8 {
    unsafe { s.add(i).read() }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strlen(s: *const c_char) -> usize {
    let mut n = 0;
    while unsafe { at(s, n) } != 0 {
        n += 1;
    }
    n
}

unsafe fn compare(a: *const c_char, b: *const c_char, n: usize, fold: bool) -> c_int {
    for i in 0..n {
        let (mut x, mut y) = unsafe { (at(a, i), at(b, i)) };
        if fold {
            (x, y) = (x.to_ascii_lowercase(), y.to_ascii_lowercase());
        }
        if x != y || x == 0 {
            return c_int::from(x) - c_int::from(y);
        }
    }
    0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strcmp(a: *const c_char, b: *const c_char) -> c_int {
    unsafe { compare(a, b, usize::MAX, false) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strncmp(a: *const c_char, b: *const c_char, n: usize) -> c_int {
    unsafe { compare(a, b, n, false) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strncasecmp(a: *const c_char, b: *const c_char, n: usize) -> c_int {
    unsafe { compare(a, b, n, true) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strcpy(to: *mut c_char, from: *const c_char) -> *mut c_char {
    unsafe { core::ptr::copy(from, to, strlen(from) + 1) };
    to
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strncpy(to: *mut c_char, from: *const c_char, n: usize) -> *mut c_char {
    let mut end = false;
    for i in 0..n {
        let byte = if end {
            0
        } else {
            unsafe { from.add(i).read() }
        };
        end |= byte == 0;
        unsafe { to.add(i).write(byte) };
    }
    to
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strchr(s: *const c_char, c: c_int) -> *mut c_char {
    let mut i = 0;
    loop {
        let byte = unsafe { at(s, i) };
        if byte == c as u8 {
            return unsafe { s.add(i).cast_mut() };
        }
        if byte == 0 {
            return core::ptr::null_mut();
        }
        i += 1;
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strstr(s: *const c_char, find: *const c_char) -> *mut c_char {
    let n = unsafe { strlen(find) };
    let mut s = s;
    loop {
        if unsafe { compare(s, find, n, false) } == 0 {
            return s.cast_mut();
        }
        if unsafe { at(s, 0) } == 0 {
            return core::ptr::null_mut();
        }
        s = unsafe { s.add(1) };
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strdup(s: *const c_char) -> *mut c_char {
    let new = unsafe { malloc(strlen(s) + 1) }.cast::<c_char>();
    if !new.is_null() {
        unsafe { strcpy(new, s) };
    }
    new
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strtok(s: *mut c_char, separators: *const c_char) -> *mut c_char {
    static NEXT: core::sync::atomic::AtomicPtr<c_char> =
        core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());
    use core::sync::atomic::Ordering::Relaxed;
    let mut s = if s.is_null() { NEXT.load(Relaxed) } else { s };
    if s.is_null() {
        return s;
    }
    let separator = |c: c_char| c != 0 && !unsafe { strchr(separators, c_int::from(c)) }.is_null();
    while separator(unsafe { s.read() }) {
        s = unsafe { s.add(1) };
    }
    if unsafe { s.read() } == 0 {
        NEXT.store(core::ptr::null_mut(), Relaxed);
        return core::ptr::null_mut();
    }
    let token = s;
    while unsafe { s.read() } != 0 && !separator(unsafe { s.read() }) {
        s = unsafe { s.add(1) };
    }
    if unsafe { s.read() } == 0 {
        NEXT.store(core::ptr::null_mut(), Relaxed);
    } else {
        unsafe { s.write(0) };
        NEXT.store(unsafe { s.add(1) }, Relaxed);
    }
    token
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strtoul(s: *const c_char, end: *mut *const c_char, base: c_int) -> c_ulong {
    let mut i = 0;
    while unsafe { at(s, i) }.is_ascii_whitespace() {
        i += 1;
    }
    let mut base = base as u32;
    if (base == 0 || base == 16) && unsafe { at(s, i) == b'0' && at(s, i + 1) | 0x20 == b'x' } {
        i += 2;
        base = 16;
    } else if base == 0 {
        base = if unsafe { at(s, i) } == b'0' { 8 } else { 10 };
    }
    let mut value: c_ulong = 0;
    while let Some(digit) = char::from(unsafe { at(s, i) }).to_digit(base) {
        value = value
            .wrapping_mul(base as c_ulong)
            .wrapping_add(digit as c_ulong);
        i += 1;
    }
    if !end.is_null() {
        unsafe { end.write(s.add(i)) };
    }
    value
}

#[unsafe(no_mangle)]
unsafe extern "C" fn strtol(s: *const c_char, end: *mut *const c_char, base: c_int) -> c_long {
    let mut s = s;
    while unsafe { at(s, 0) }.is_ascii_whitespace() {
        s = unsafe { s.add(1) };
    }
    let negative = unsafe { at(s, 0) } == b'-';
    if negative || unsafe { at(s, 0) } == b'+' {
        s = unsafe { s.add(1) };
    }
    let value = unsafe { strtoul(s, end, base) } as c_long;
    if negative {
        value.wrapping_neg()
    } else {
        value
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn atoi(s: *const c_char) -> c_int {
    unsafe { strtol(s, core::ptr::null_mut(), 10) as c_int }
}

#[unsafe(no_mangle)]
extern "C" fn abs(value: c_int) -> c_int {
    value.wrapping_abs()
}

#[unsafe(no_mangle)]
extern "C" fn isalnum(c: c_int) -> c_int {
    c_int::from(u8::try_from(c).is_ok_and(|c| c.is_ascii_alphanumeric()))
}

#[unsafe(no_mangle)]
extern "C" fn toupper(c: c_int) -> c_int {
    u8::try_from(c).map_or(c, |c| c_int::from(c.to_ascii_uppercase()))
}

// --- formatting: %d %i %u %x %X %c %s %p, with `-`, `0`, width and precision ---

struct Out {
    to: *mut u8,
    room: usize,
    count: usize,
}

impl Out {
    fn put(&mut self, byte: u8) {
        if self.count + 1 < self.room {
            // SAFETY: inside the caller's buffer, with room for the end.
            unsafe { self.to.add(self.count).write(byte) };
        }
        self.count += 1;
    }

    fn pad(&mut self, byte: u8, n: usize) {
        for _ in 0..n {
            self.put(byte);
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn vsnprintf(
    to: *mut c_char,
    room: usize,
    format: *const c_char,
    mut args: VaList,
) -> c_int {
    let mut out = Out {
        to: to.cast(),
        room,
        count: 0,
    };
    let mut f = format.cast::<u8>();
    let mut next = || {
        // SAFETY: the format is a C string, and nothing follows its end.
        let byte = unsafe { f.read() };
        if byte != 0 {
            f = unsafe { f.add(1) };
        }
        byte
    };
    loop {
        let mut c = next();
        if c == 0 {
            break;
        }
        if c != b'%' {
            out.put(c);
            continue;
        }
        let (mut left, mut zero, mut width, mut precision) = (false, false, 0usize, None::<usize>);
        c = next();
        while matches!(c, b'-' | b'0' | b'+' | b' ' | b'#') {
            left |= c == b'-';
            zero |= c == b'0';
            c = next();
        }
        // SAFETY, for each argument: the format says what the caller passed.
        if c == b'*' {
            width = unsafe { args.next_arg::<c_int>() }.max(0) as usize;
            c = next();
        }
        while c.is_ascii_digit() {
            width = width * 10 + usize::from(c - b'0');
            c = next();
        }
        if c == b'.' {
            c = next();
            let mut n = 0;
            if c == b'*' {
                n = unsafe { args.next_arg::<c_int>() }.max(0) as usize;
                c = next();
            }
            while c.is_ascii_digit() {
                n = n * 10 + usize::from(c - b'0');
                c = next();
            }
            precision = Some(n);
        }
        let mut longs = 0;
        while matches!(c, b'l' | b'h' | b'z') {
            longs += u32::from(c == b'l');
            c = next();
        }
        match c {
            b's' => {
                let s = unsafe { args.next_arg::<*const c_char>() };
                let s = if s.is_null() { c"(null)".as_ptr() } else { s };
                let mut len = 0;
                while precision.is_none_or(|p| len < p) && unsafe { at(s, len) } != 0 {
                    len += 1;
                }
                if !left {
                    out.pad(b' ', width.saturating_sub(len));
                }
                for i in 0..len {
                    out.put(unsafe { at(s, i) });
                }
                if left {
                    out.pad(b' ', width.saturating_sub(len));
                }
            }
            b'c' => out.put(unsafe { args.next_arg::<c_int>() } as u8),
            b'd' | b'i' | b'u' | b'x' | b'X' | b'p' => {
                let signed = matches!(c, b'd' | b'i');
                let value: u64 = if longs >= 2 {
                    unsafe { args.next_arg::<u64>() }
                } else if signed {
                    i64::from(unsafe { args.next_arg::<c_int>() }) as u64
                } else {
                    u64::from(unsafe { args.next_arg::<u32>() })
                };
                let negative = signed && (value as i64) < 0;
                let mut rest = if negative {
                    (value as i64).unsigned_abs()
                } else {
                    value
                };
                let base = if signed || c == b'u' { 10 } else { 16 };
                let mut digits = [0u8; 20];
                let mut len = 0;
                for slot in digits.iter_mut() {
                    let digit = (rest % base) as u8;
                    *slot = match digit {
                        0..=9 => b'0' + digit,
                        _ if c == b'X' => b'A' + digit - 10,
                        _ => b'a' + digit - 10,
                    };
                    len += 1;
                    rest /= base;
                    if rest == 0 {
                        break;
                    }
                }
                let zeros = precision.map_or(0, |p| p.saturating_sub(len));
                let total = len + zeros + usize::from(negative);
                let fill = width.saturating_sub(total);
                let zero = zero && !left && precision.is_none();
                if !left && !zero {
                    out.pad(b' ', fill);
                }
                if negative {
                    out.put(b'-');
                }
                if zero {
                    out.pad(b'0', fill);
                }
                out.pad(b'0', zeros);
                for &digit in digits.iter().take(len).rev() {
                    out.put(digit);
                }
                if left {
                    out.pad(b' ', fill);
                }
            }
            0 => break,
            other => out.put(other),
        }
    }
    if room > 0 {
        // SAFETY: inside the buffer.
        unsafe { out.to.add(out.count.min(room - 1)).write(0) };
    }
    out.count as c_int
}

#[unsafe(no_mangle)]
unsafe extern "C" fn snprintf(
    to: *mut c_char,
    room: usize,
    format: *const c_char,
    args: ...
) -> c_int {
    unsafe { vsnprintf(to, room, format, args) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn sprintf(to: *mut c_char, format: *const c_char, args: ...) -> c_int {
    unsafe { vsnprintf(to, usize::MAX, format, args) }
}

fn log_format(format: *const c_char, args: VaList) -> c_int {
    let mut line = [0 as c_char; 160];
    // SAFETY: the buffer and its length.
    let n = unsafe { vsnprintf(line.as_mut_ptr(), line.len(), format, args) };
    // SAFETY: `vsnprintf` ended the string.
    let text = unsafe { core::ffi::CStr::from_ptr(line.as_ptr()) };
    log::info!("ps1: {}", text.to_str().unwrap_or("?").trim_end());
    n
}

#[unsafe(no_mangle)]
unsafe extern "C" fn printf(format: *const c_char, args: ...) -> c_int {
    log_format(format, args)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn fprintf(_file: *mut c_void, format: *const c_char, args: ...) -> c_int {
    log_format(format, args)
}

/// Literals, white space and `%<width>s`, which is what reading `SYSTEM.CNF`
/// takes. Any other conversion ends the scan.
#[unsafe(no_mangle)]
unsafe extern "C" fn sscanf(from: *const c_char, format: *const c_char, mut args: ...) -> c_int {
    let (mut s, mut f, mut found) = (from.cast::<u8>(), format.cast::<u8>(), 0);
    // SAFETY: both are C strings, and neither is read past its end.
    unsafe {
        while f.read() != 0 {
            if f.read().is_ascii_whitespace() {
                while s.read().is_ascii_whitespace() {
                    s = s.add(1);
                }
                f = f.add(1);
            } else if f.read() == b'%' {
                f = f.add(1);
                let mut width = 0;
                while f.read().is_ascii_digit() {
                    width = width * 10 + usize::from(f.read() - b'0');
                    f = f.add(1);
                }
                if f.read() != b's' {
                    break;
                }
                f = f.add(1);
                while s.read().is_ascii_whitespace() {
                    s = s.add(1);
                }
                let to = args.next_arg::<*mut u8>();
                let mut n = 0;
                while s.read() != 0 && !s.read().is_ascii_whitespace() && (width == 0 || n < width)
                {
                    to.add(n).write(s.read());
                    s = s.add(1);
                    n += 1;
                }
                if n == 0 {
                    break;
                }
                to.add(n).write(0);
                found += 1;
            } else if f.read() == s.read() {
                (s, f) = (s.add(1), f.add(1));
            } else {
                break;
            }
        }
    }
    found
}

// --- files: none ---

#[unsafe(no_mangle)]
static mut errno: c_int = 0;

#[unsafe(no_mangle)]
extern "C" fn fopen(_path: *const c_char, _mode: *const c_char) -> *mut c_void {
    core::ptr::null_mut()
}

macro_rules! fails {
    ($($name:ident($($arg:ident: $kind:ty),*) -> $result:ty = $value:expr;)*) => {$(
        #[unsafe(no_mangle)]
        extern "C" fn $name($($arg: $kind),*) -> $result {
            $(let _ = $arg;)*
            $value
        }
    )*};
}

fails! {
    fclose(file: *mut c_void) -> c_int = -1;
    fseek(file: *mut c_void, at: c_long, from: c_int) -> c_int = -1;
    ftell(file: *mut c_void) -> c_long = -1;
    fread(to: *mut c_void, size: usize, count: usize, file: *mut c_void) -> usize = 0;
    fwrite(from: *const c_void, size: usize, count: usize, file: *mut c_void) -> usize = 0;
    fgetc(file: *mut c_void) -> c_int = -1;
    fgets(to: *mut c_char, size: c_int, file: *mut c_void) -> *mut c_char = core::ptr::null_mut();
    fputc(byte: c_int, file: *mut c_void) -> c_int = -1;
    getchar() -> c_int = -1;
    stat(path: *const c_char, to: *mut c_void) -> c_int = -1;
}

#[unsafe(no_mangle)]
unsafe extern "C" fn time(to: *mut c_long) -> c_long {
    let now = 0;
    if !to.is_null() {
        unsafe { to.write(now) };
    }
    now
}

#[unsafe(no_mangle)]
extern "C" fn abort() -> ! {
    panic!("ps1: the core gave up");
}

/// The boot checks of the vector routines end their lines with this.
#[unsafe(no_mangle)]
extern "C" fn putchar(byte: c_int) -> c_int {
    byte
}
