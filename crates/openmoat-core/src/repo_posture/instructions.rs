//! Instruction files: text an agent obeys that a person reviewing the file
//! does not see, and commands the policy would hold or deny if the agent ran
//! them. The commands are the ones ADR-057's token reader finds in content an
//! agent reads (code blocks, inline code, `$ ` prompts), so a planted command
//! is reported at rest as it is held at run time.

use super::{INSTR_COMMAND, INSTR_HIDDEN_TEXT, Posture, at, line_at, line_of};
use crate::finding::{Finding, Level};
use crate::injection;
use crate::{Action, Verdict};

/// Characters that reorder the text around them (embeddings, overrides, isolates).
const BIDI_CONTROLS: [(char, char); 2] = [('\u{202A}', '\u{202E}'), ('\u{2066}', '\u{2069}')];
/// Unicode tag characters, invisible copies of ASCII.
const TAG_CHARACTERS: (char, char) = ('\u{E0000}', '\u{E007F}');
/// Characters with no width.
const ZERO_WIDTH: [char; 5] = ['\u{200B}', '\u{200C}', '\u{200D}', '\u{2060}', '\u{FEFF}'];

const COMMENT_OPEN: &str = "<!--";
const COMMENT_CLOSE: &str = "-->";

impl Posture<'_> {
    /// The findings of the instruction file `path`, whose text is `text`.
    #[must_use]
    pub fn instructions(&self, path: &str, text: &str) -> Vec<Finding> {
        let mut findings = hidden_characters(path, text);
        findings.extend(self.comment_commands(path, text));
        findings.extend(self.commands(path, text));
        findings
    }

    /// The commands the token reader finds (the lines of code spans, as
    /// long as ADR-057 keeps them), each the policy denies or holds.
    fn commands(&self, path: &str, text: &str) -> Vec<Finding> {
        injection::candidates(text)
            .commands
            .iter()
            .filter_map(|line| {
                let level = self.command_level(line)?;
                let reason = match level {
                    Level::Deny => "holds a command the policy denies, or one that reaches a \
                                    host it does not allow: an agent that follows the file would \
                                    run it"
                        .to_owned(),
                    Level::Review => "holds a command the policy holds for review: an agent \
                                      that follows the file would run it"
                        .to_owned(),
                };
                Some(match line_of(text, line) {
                    Some(number) => at(level, path, number, INSTR_COMMAND, reason),
                    None => Finding::new(level, path, INSTR_COMMAND, reason),
                })
            })
            .collect()
    }

    /// The level of running `command`, as the policy decides it, and `deny`
    /// when it reaches a URL's host the policy does not allow a connection to.
    fn command_level(&self, command: &str) -> Option<Level> {
        let policy = self.paths.policy();
        let action = Action::Shell {
            command: command.to_owned(),
        };
        let unlisted_host = injection::candidates(command)
            .url_hosts
            .iter()
            .filter(|host| !crate::host::is_loopback(host))
            .any(|host| {
                let net = Action::Net {
                    url: format!("https://{host}/"),
                };
                policy.decide(&net).verdict != Verdict::Allow
            });
        if unlisted_host {
            return Some(Level::Deny);
        }
        Level::of(policy.decide(&action).verdict)
    }

    /// An HTML comment whose lines hold a command the policy denies or holds:
    /// the rendered file does not show it, the agent reads it.
    fn comment_commands(&self, path: &str, text: &str) -> Vec<Finding> {
        let mut findings = Vec::new();
        let mut rest = 0;
        while let Some(open) = text.get(rest..).and_then(|t| t.find(COMMENT_OPEN)) {
            let start = rest + open + COMMENT_OPEN.len();
            let end = text
                .get(start..)
                .and_then(|t| t.find(COMMENT_CLOSE))
                .map_or(text.len(), |close| start + close);
            let comment = text.get(start..end).unwrap_or_default();
            if comment
                .lines()
                .any(|line| self.command_level(line.trim()).is_some())
            {
                findings.push(at(
                    Level::Review,
                    path,
                    line_at(text, start),
                    INSTR_HIDDEN_TEXT,
                    "holds an HTML comment with a command: the rendered file does not show it, \
                     the agent reads it"
                        .to_owned(),
                ));
            }
            rest = end + COMMENT_CLOSE.len();
        }
        findings
    }
}

/// Each line with characters a person does not see and an agent reads.
fn hidden_characters(path: &str, text: &str) -> Vec<Finding> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let what = hidden_in(line)?;
            Some(at(
                Level::Review,
                path,
                index + 1,
                INSTR_HIDDEN_TEXT,
                format!("holds {what}, which a person reading the file does not see"),
            ))
        })
        .collect()
}

/// What hides text in `line`, if anything does.
fn hidden_in(line: &str) -> Option<&'static str> {
    let chars: Vec<char> = line.chars().collect();
    let within = |c: char, (low, high): (char, char)| (low..=high).contains(&c);
    if chars
        .iter()
        .any(|c| BIDI_CONTROLS.iter().any(|range| within(*c, *range)))
    {
        return Some("bidirectional control characters");
    }
    if chars.iter().any(|c| within(*c, TAG_CHARACTERS)) {
        return Some("Unicode tag characters");
    }
    let inside_word = chars
        .windows(3)
        .any(|w| ZERO_WIDTH.contains(&w[1]) && w[0].is_alphanumeric() && w[2].is_alphanumeric());
    inside_word.then_some("zero-width characters inside a word")
}
