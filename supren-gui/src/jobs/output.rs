/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Reads a job's terminal output for stages, progress and diagnostics.

/// Diagnostics kept per job.
const DIAGNOSTICS: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    Compile,
    Uf2,
    Flash,
    Reconnect,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Compile => "Compile",
            Stage::Uf2 => "UF2",
            Stage::Flash => "Flash",
            Stage::Reconnect => "Reconnect",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageState {
    Waiting,
    Active,
    Done,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub stages: Vec<(Stage, StageState)>,
    pub warnings: u32,
    pub errors: u32,
    /// Cargo's `done/total` crate count from its progress line.
    pub progress: Option<(u32, u32)>,
    pub diagnostics: Vec<Diagnostic>,
    /// Bytes after the last line break, waiting for the rest of the line.
    partial: Vec<u8>,
}

impl Output {
    pub fn new(stages: &[Stage]) -> Self {
        let mut stages: Vec<_> = stages.iter().map(|s| (*s, StageState::Waiting)).collect();
        if let Some(first) = stages.first_mut() {
            first.1 = StageState::Active;
        }
        Self {
            stages,
            warnings: 0,
            errors: 0,
            progress: None,
            diagnostics: Vec::new(),
            partial: Vec::new(),
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        self.partial.extend_from_slice(bytes);
        while let Some(end) = self.partial.iter().position(|b| matches!(b, b'\n' | b'\r')) {
            let line: Vec<u8> = self.partial.drain(..=end).collect();
            let text = strip_ansi(&String::from_utf8_lossy(&line[..line.len() - 1]));
            self.line(text.trim_end());
        }
    }

    fn line(&mut self, line: &str) {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("Building [") {
            // `Building [=====>   ] 312/418: crate…`
            if let Some((done, total)) = rest
                .split_once("] ")
                .and_then(|(_, n)| n.split([':', ' ']).next())
                .and_then(|n| n.split_once('/'))
                && let (Ok(done), Ok(total)) = (done.parse(), total.parse())
            {
                self.progress = Some((done, total));
            }
        } else if line.starts_with("warning:") && !is_summary(line) {
            self.warnings += 1;
            self.diagnose(Severity::Warning, line);
        } else if (line.starts_with("error:") || line.starts_with("error[")) && !is_summary(line) {
            self.errors += 1;
            self.diagnose(Severity::Error, line);
        } else if line.contains("✓ Build completed successfully") {
            self.complete(Stage::Compile);
        } else if line.contains("UF2 conversion completed") {
            self.complete(Stage::Uf2);
        } else if line.contains("Searching for RP2350") {
            self.activate(Stage::Flash);
        } else if line.contains("✓ Deploy completed successfully") {
            self.complete(Stage::Flash);
        }
    }

    fn diagnose(&mut self, severity: Severity, line: &str) {
        if self.diagnostics.len() < DIAGNOSTICS {
            self.diagnostics.push(Diagnostic {
                severity,
                text: line.to_string(),
            });
        }
    }

    /// Marks `stage` done and the next one active.
    fn complete(&mut self, stage: Stage) {
        let Some(index) = self.stages.iter().position(|(s, _)| *s == stage) else {
            return;
        };
        for (_, state) in &mut self.stages[..=index] {
            *state = StageState::Done;
        }
        if let Some((_, next)) = self.stages.get_mut(index + 1) {
            *next = StageState::Active;
        }
    }

    fn activate(&mut self, stage: Stage) {
        if let Some(index) = self.stages.iter().position(|(s, _)| *s == stage) {
            for (_, state) in &mut self.stages[..index] {
                *state = StageState::Done;
            }
            self.stages[index].1 = StageState::Active;
        }
    }

    /// The radio came back after a flash.
    pub fn reconnected(&mut self) {
        if self
            .stages
            .contains(&(Stage::Reconnect, StageState::Active))
        {
            self.complete(Stage::Reconnect);
        }
    }

    /// The process ended. A failure marks the stage it was in.
    pub fn finish(&mut self, success: bool) {
        if !success {
            for (_, state) in &mut self.stages {
                if *state == StageState::Active {
                    *state = StageState::Failed;
                }
            }
        }
    }
}

/// `warning: `supren` (lib) generated 3 warnings` and `error: could not compile` repeat
/// what was already counted.
fn is_summary(line: &str) -> bool {
    line.contains(" generated ")
        || line.starts_with("error: could not compile")
        || line.starts_with("error: aborting due to")
}

/// Removes CSI and OSC escape sequences.
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => {
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\x07' || (c == '\x1b' && chars.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_follow_the_build_and_flash_messages() {
        let mut out = Output::new(&[Stage::Compile, Stage::Uf2, Stage::Flash, Stage::Reconnect]);
        out.feed(b"\x1b[1m\x1b[32m   Compiling\x1b[0m supren v0.1.0\n");
        out.feed(b"   Building [=====>   ] 312/418: supren\r");
        assert_eq!(out.progress, Some((312, 418)));
        out.feed(b"\x1b[33mwarning\x1b[0m: unused variable\n");
        out.feed(b"warning: `supren` (bin) generated 1 warning\n");
        out.feed("✓ Build completed successfully\n".as_bytes());
        out.feed("✓ elf2uf2-rs UF2 conversion completed successfully\n".as_bytes());
        out.feed("\n🔍 Searching for RP2350 device...\n".as_bytes());
        assert_eq!(out.warnings, 1);
        assert_eq!(
            out.stages.iter().map(|s| s.1).collect::<Vec<_>>(),
            [
                StageState::Done,
                StageState::Done,
                StageState::Active,
                StageState::Waiting
            ]
        );
        out.feed("✓ Deploy completed successfully!\n".as_bytes());
        out.reconnected();
        assert!(out.stages.iter().all(|s| s.1 == StageState::Done));
    }

    #[test]
    fn a_failure_marks_the_active_stage() {
        let mut out = Output::new(&[Stage::Compile, Stage::Uf2]);
        out.feed(b"error[E0308]: mismatched types\nerror: could not compile `supren`\n");
        out.finish(false);
        assert_eq!(out.errors, 1);
        assert_eq!(out.stages[0].1, StageState::Failed);
    }
}
