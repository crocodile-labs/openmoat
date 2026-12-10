//! The name this computer gives itself, sent at enrolment so a person can tell
//! their machines apart on the approval page and in the machine list.
//!
//! On macOS that is the local network name from Sharing settings
//! (`dhanasekarans-macbook-air`): `hostname` there is often the address the
//! network handed out (`192.168.0.57`), which names nothing. Elsewhere it is
//! `hostname`. A name that is only an address is never sent; Cloud then calls
//! the machine by its platform ("this Mac").

use openmoat_protocol::ids::MachineName;

#[cfg(test)]
mod tests;

/// The command that prints this computer's name, and its arguments.
#[cfg(target_os = "macos")]
const NAME_COMMAND: (&str, &[&str]) = ("scutil", &["--get", "LocalHostName"]);
#[cfg(not(target_os = "macos"))]
const NAME_COMMAND: (&str, &[&str]) = ("hostname", &[]);

/// This computer's name, or none when it has none Cloud can show.
pub(super) fn computer_name() -> Option<MachineName> {
    let (program, args) = NAME_COMMAND;
    let output = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    name_from(&String::from_utf8(output.stdout).ok()?)
}

/// The name in a command's output: its first label, lower-cased
/// (`Maya-MBP.local` is `maya-mbp`). None for an empty name, one Cloud does not
/// take, or an address (`192.168.0.57`, whose first label `192` names nothing).
pub(super) fn name_from(text: &str) -> Option<MachineName> {
    let whole = text.trim();
    if whole.is_empty()
        || whole
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ':')
    {
        return None;
    }
    let first = whole.split('.').next()?.to_ascii_lowercase();
    if first.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    MachineName::new(&first).ok()
}
