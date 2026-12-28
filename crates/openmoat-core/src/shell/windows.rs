//! A command line whose shell the caller cannot name: on Windows some hosts
//! send the line and not which shell runs it (PowerShell, Git Bash or `cmd`).
//! It is read as each of them, and every atom counts, so the strictest
//! reading decides and a line one of them cannot read is never allowed on
//! another's reading alone.

use super::{ParseOutcome, ShellContext, Unparsed, classify_globs, powershell};
use crate::action::AtomicAction;

/// The atoms of `command` read as a POSIX line, as a PowerShell line and, when
/// it names a `%VARIABLE%` or joins commands with `&`, as a `cmd` line.
pub(crate) fn classify(
    command: &str,
    ctx: &ShellContext<'_>,
) -> (ParseOutcome, Vec<(AtomicAction, bool)>) {
    let (outcome, mut globs) = classify_globs(command, ctx);
    let (mut atoms, mut unparsed) = outcome.into_parts();
    let cmd = cmd_as_powershell(command);
    for line in std::iter::once(command).chain(cmd.as_deref()) {
        let (outcome, more) = powershell::classify(line, ctx);
        let (found, why) = outcome.into_parts();
        for atom in found {
            if !atoms.contains(&atom) {
                atoms.push(atom);
            }
        }
        globs.extend(more);
        unparsed = stricter(unparsed, why);
    }
    let outcome = match unparsed {
        Some(Unparsed {
            reason,
            needs_review,
        }) => ParseOutcome::Unparseable {
            reason,
            atoms,
            needs_review,
        },
        None => ParseOutcome::Parsed(atoms),
    };
    (outcome, globs)
}

/// The one of two reasons that needs review, else the first.
fn stricter(first: Option<Unparsed>, second: Option<Unparsed>) -> Option<Unparsed> {
    match (first, second) {
        (Some(a), Some(b)) if b.needs_review && !a.needs_review => Some(b),
        (first, second) => first.or(second),
    }
}

/// `command` with each `%NAME%` that `cmd` expands written as PowerShell's
/// `$env:NAME`: `cmd`'s own commands (`type`, `copy`, `del`) are PowerShell
/// aliases, so its reader then reads the line. `%NAME:~0%`, a part of the
/// value, is read as the whole value, and a `&` that joins two commands as
/// `;`. `None` when the line has neither. A name of one or two characters is
/// left alone: `%an%`, `%h%` are `git log` and `date` formats.
fn cmd_as_powershell(command: &str) -> Option<String> {
    let mut out = String::with_capacity(command.len());
    let (mut rewritten, joined) = match joined_in_turn(command) {
        Some(line) => (true, line),
        None => (false, command.to_owned()),
    };
    let mut rest = joined.as_str();
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        let variable = after.split_once('%').map(|(name, tail)| {
            let name = name.split_once(':').map_or(name, |(name, _)| name);
            (name, tail)
        });
        if let Some((name, tail)) = variable.filter(|(name, _)| is_variable(name)) {
            rewritten = true;
            match name.to_ascii_uppercase().as_str() {
                // `%HOMEDRIVE%%HOMEPATH%` is the home directory in two parts
                "HOMEDRIVE" => {}
                "HOMEPATH" => out.push_str("${env:USERPROFILE}"),
                name => {
                    out.push_str("${env:");
                    out.push_str(name);
                    out.push('}');
                }
            }
            rest = tail;
        } else {
            out.push('%');
            rest = after;
        }
    }
    out.push_str(rest);
    rewritten.then_some(out)
}

/// `command` with each unquoted `&` between two commands as `;`: `cmd` runs
/// them in turn in one shell, so a `cd` before it moves what follows, where
/// the other shells start the first in the background. `None` when it has
/// none; `&&`, `2>&1`, `&>` and PowerShell's call operator (`& 'x.exe'`) are
/// not one.
fn joined_in_turn(command: &str) -> Option<String> {
    let mut out = String::with_capacity(command.len());
    let mut quoted = false;
    let mut found = false;
    let mut last = None;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        quoted ^= c == '"';
        let joins = c == '&'
            && !quoted
            && !matches!(chars.peek(), None | Some('&' | '>'))
            && !matches!(
                last,
                None | Some('&' | '>' | '<' | '^' | '|' | ';' | '(' | '{' | '=')
            );
        found |= joins;
        out.push(if joins { ';' } else { c });
        if !c.is_whitespace() {
            last = Some(c);
        }
    }
    found.then_some(out)
}

fn is_variable(name: &str) -> bool {
    name.len() > 2
        && name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::cmd_as_powershell;

    #[test]
    fn only_what_cmd_reads_its_own_way_is_rewritten() {
        for (line, read) in [
            (
                r"type %USERPROFILE%\.ssh\id_rsa",
                Some(r"type ${env:USERPROFILE}\.ssh\id_rsa"),
            ),
            (
                r"type %homedrive%%homepath%\x",
                Some(r"type ${env:USERPROFILE}\x"),
            ),
            ("echo 100% %PATH%", Some("echo 100% ${env:PATH}")),
            (
                r"type %USERPROFILE:~0%\x",
                Some(r"type ${env:USERPROFILE}\x"),
            ),
            (r"cd %TEMP% & type x", Some(r"cd ${env:TEMP} ; type x")),
            ("cd ..&type x", Some("cd ..;type x")),
            ("npm test && npm run build 2>&1", None),
            ("npm start &> log", None),
            ("npm start &", None),
            ("echo \"a & b\"", None),
            (r"& 'C:\x\y.exe' -v; & 'z.exe'", None),
            ("git log --format=%h%n%an%ae%s", None),
            ("date +%Y%m%d", None),
            ("curl https://x.example/a%20b%20c", None),
        ] {
            assert_eq!(cmd_as_powershell(line).as_deref(), read, "{line}");
        }
    }
}
