//! A command line whose shell the caller cannot name: on Windows some hosts
//! send the line and not which shell runs it (PowerShell, Git Bash or `cmd`).
//! It is read as each of them, and every atom counts, so the strictest
//! reading decides and a line one of them cannot read is never allowed on
//! another's reading alone.

use super::{ParseOutcome, ShellContext, Unparsed, classify_globs, powershell};
use crate::action::AtomicAction;

/// The atoms of `command` read as a POSIX line, as a PowerShell line and, when
/// it names a `%VARIABLE%`, as a `cmd` line.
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
/// aliases, so its reader then reads the line. `None` when it names none. A
/// name of one or two characters is left alone: `%an%`, `%h%` are `git log`
/// and `date` formats.
fn cmd_as_powershell(command: &str) -> Option<String> {
    let mut out = String::with_capacity(command.len());
    let mut rest = command;
    let mut named = false;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        if let Some((name, tail)) = after.split_once('%').filter(|(name, _)| is_variable(name)) {
            named = true;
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
    named.then_some(out)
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
    fn only_a_cmd_variable_is_rewritten() {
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
            ("git log --format=%h%n%an%ae%s", None),
            ("date +%Y%m%d", None),
            ("curl https://x.example/a%20b%20c", None),
        ] {
            assert_eq!(cmd_as_powershell(line).as_deref(), read, "{line}");
        }
    }
}
