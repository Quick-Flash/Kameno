/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Measure reset-painted stacks from halted-target raw binary dumps.

use std::{fs, path::PathBuf};

use crate::DynError;

const PAINT: u8 = 0xcc;
const REQUIRED_MARGIN: usize = 8 * 1024;

fn stack_margin(data: &[u8]) -> Result<usize, &'static str> {
    if data.is_empty() || !data.len().is_multiple_of(4) {
        return Err("stack dump must contain a nonempty, word-aligned region");
    }
    data.iter()
        .position(|&byte| byte != PAINT)
        // Round down to a complete untouched word.
        .map(|offset| offset & !3)
        .ok_or("stack entirely painted: confirm core ran and dump bounds match ELF")
}

pub fn stack_high_water(dumps: &[PathBuf]) -> Result<(), DynError> {
    if dumps.is_empty() {
        return Err("Usage: cargo xtask stack-high-water STACK_DUMP [STACK_DUMP ...]".into());
    }
    let mut failed = false;
    for path in dumps {
        let result = fs::read(path)
            .map_err(|error| error.to_string())
            .and_then(|data| {
                stack_margin(&data)
                    .map(|margin| (data.len(), margin))
                    .map_err(str::to_owned)
            });
        match result {
            Ok((size, margin)) => {
                let passed = margin >= REQUIRED_MARGIN;
                println!(
                    "{}: size={size} touched_span={} painted_margin={margin} bytes; {REQUIRED_MARGIN}-byte gate={}",
                    path.display(),
                    size - margin,
                    if passed { "PASS" } else { "FAIL" }
                );
                failed |= !passed;
            }
            Err(error) => {
                println!("{}: INVALID: {error}", path.display());
                failed = true;
            }
        }
    }
    if failed {
        Err("stack dump check failed".into())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn margin_stops_at_first_touched_word_not_later_paint() {
        let mut data = vec![PAINT; 8200];
        data[8193] = 0;
        assert_eq!(stack_margin(&data), Ok(8192));
    }

    #[test]
    fn overflow_into_stack_bottom_has_no_margin() {
        let mut data = vec![PAINT; 8192];
        data[0] = 0;
        assert_eq!(stack_margin(&data), Ok(0));
    }

    #[test]
    fn invalid_or_unused_dump_cannot_pass_gate() {
        for data in [vec![], vec![0; 3], vec![PAINT; 8192]] {
            assert!(stack_margin(&data).is_err());
        }
    }
}
