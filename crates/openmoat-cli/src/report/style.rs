//! Colour for the human output: only when standard output is a terminal, and
//! never when `NO_COLOR` is set to anything but the empty string
//! (<https://no-color.org>). A pipe, a file or a test gets plain text.

use std::ffi::OsString;
use std::io::IsTerminal as _;

use super::Mark;

/// A test captures what a command prints, but the process's own standard output may
/// still be the terminal that ran `cargo test`: a test always gets plain text, as CI
/// (no terminal) does.
fn on_terminal(is_terminal: bool) -> bool {
    !cfg!(test) && is_terminal
}

/// Whether to colour, decided once per command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    colour: bool,
}

impl Style {
    /// For this process: its standard output and its `NO_COLOR`.
    pub fn detect() -> Self {
        Self::new(
            on_terminal(std::io::stdout().is_terminal()),
            std::env::var_os("NO_COLOR"),
        )
    }

    /// For what this process writes to standard error: an error line.
    pub fn stderr() -> Self {
        Self::new(
            on_terminal(std::io::stderr().is_terminal()),
            std::env::var_os("NO_COLOR"),
        )
    }

    /// Colour only on a `terminal` and without a non-empty `no_color`.
    pub fn new(terminal: bool, no_color: Option<OsString>) -> Self {
        Self {
            colour: terminal && no_color.is_none_or(|v| v.is_empty()),
        }
    }

    /// The mark's symbol, green, yellow, red or dim.
    pub fn mark(self, mark: Mark) -> String {
        self.tint(mark, mark.symbol())
    }

    /// `text` in the colour of `mark`: green, yellow, red or dim.
    pub fn tint(self, mark: Mark, text: &str) -> String {
        let code = match mark {
            Mark::Ok => "32",
            Mark::Attention => "33",
            Mark::Broken => "31",
            Mark::Info | Mark::Absent => "2",
        };
        self.paint(code, text)
    }

    /// `text` after `mark`'s symbol, the whole line in the mark's colour:
    /// `✔ lock re-pinned (14 files)` green, `! …` yellow, `✗ …` red.
    pub fn line(self, mark: Mark, text: &str) -> String {
        self.tint(mark, &format!("{} {text}", mark.symbol()))
    }

    /// A line of a unified diff: the file headers bold, a hunk header dim,
    /// an added line green and a removed one red; context as it is.
    pub fn diff_line(self, line: &str) -> String {
        if line.starts_with("--- ") || line.starts_with("+++ ") {
            self.bold(line)
        } else if line.starts_with("@@") {
            self.dim(line)
        } else if line.starts_with('+') {
            self.tint(Mark::Ok, line)
        } else if line.starts_with('-') {
            self.tint(Mark::Broken, line)
        } else {
            line.to_owned()
        }
    }

    /// A whole unified diff, each line as [`Self::diff_line`] colours it.
    pub fn diff(self, diff: &str) -> String {
        if !self.colour {
            return diff.to_owned();
        }
        diff.split_inclusive('\n')
            .map(|line| match line.strip_suffix('\n') {
                Some(body) => format!("{}\n", self.diff_line(body)),
                None => self.diff_line(line),
            })
            .collect()
    }

    pub fn bold(self, text: &str) -> String {
        self.paint("1", text)
    }

    pub fn dim(self, text: &str) -> String {
        self.paint("2", text)
    }

    fn paint(self, code: &str, text: &str) -> String {
        if self.colour {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }
}
