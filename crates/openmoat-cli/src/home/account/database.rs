//! The lines of an account database, and asking a program of the system's for
//! them.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, bail, ensure};

/// How a line is laid out: fields separated by `:`, the uid third.
pub(super) struct Layout {
    fields: usize,
    /// The home directory's place, from 0.
    home: usize,
}

/// The uid's place, from 0.
const UID: usize = 2;

/// `passwd(5)`: name, password, uid, gid, comment, home, shell.
#[cfg(any(test, target_os = "linux"))]
pub(super) const PASSWD: Layout = Layout { fields: 7, home: 5 };

/// macOS's `id -P`: name, password, uid, gid, class, change, expire, comment,
/// home, shell.
#[cfg(any(test, target_os = "macos"))]
pub(super) const ID_P: Layout = Layout {
    fields: 10,
    home: 8,
};

/// The home of `uid` in `text`; `None` when no line is about it. An error when
/// two lines disagree, or the home is not an absolute path.
pub(super) fn home_of(text: &str, layout: &Layout, uid: u32) -> Result<Option<PathBuf>> {
    let uid = uid.to_string();
    let mut found: Option<&str> = None;
    for line in text.lines() {
        // A `+` or `-` line includes another database, which `getent` reads.
        if line.starts_with(['#', '+', '-']) {
            continue;
        }
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() != layout.fields || fields[UID] != uid {
            continue;
        }
        let home = fields[layout.home];
        if found.is_some_and(|other| other != home) {
            bail!("uid {uid} is listed with two home directories");
        }
        found = Some(home);
    }
    let Some(home) = found.map(PathBuf::from) else {
        return Ok(None);
    };
    ensure!(
        home.is_absolute(),
        "the home directory of uid {uid}, `{}`, is not an absolute path",
        home.display()
    );
    Ok(Some(home))
}

/// The home of `uid` in what `program` with `args` prints.
pub(super) fn ask(program: &str, args: &[&str], layout: &Layout, uid: u32) -> Result<PathBuf> {
    let out = Command::new(program)
        .env_clear()
        .args(args)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("running {program}"))?;
    ensure!(
        out.status.success(),
        "{program} knows no account with uid {uid}"
    );
    let text = String::from_utf8(out.stdout).with_context(|| format!("reading {program}"))?;
    home_of(&text, layout, uid)?.with_context(|| format!("{program} did not answer for uid {uid}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passwd(text: &str) -> Result<Option<PathBuf>> {
        home_of(text, &PASSWD, 501)
    }

    #[test]
    fn reads_the_ninth_field_of_id() {
        let line = "me:********:501:20::0:0:My Name:/Users/me:/bin/zsh\n";
        let home = |uid| home_of(line, &ID_P, uid).unwrap();
        assert_eq!(home(501), Some(PathBuf::from("/Users/me")));
        assert_eq!(home(502), None);
    }

    #[test]
    fn reads_the_uid_from_passwd() {
        // Neither the name, the group nor a longer number is the uid.
        let text = "root:x:0:0:root:/root:/bin/sh\n501:x:7:501:a:/home/a:/bin/sh\n\
                    b:x:5010:1:b:/home/b:/bin/sh\nme:x:501:1:Me,,,:/home/m e:/bin/sh\n";
        assert_eq!(passwd(text).unwrap(), Some(PathBuf::from("/home/m e")));
        assert_eq!(home_of(text, &PASSWD, 1).unwrap(), None);
    }

    #[test]
    fn ignores_comments_nis_lines_and_short_lines() {
        for line in [
            "#me:x:501:1::/evil:/bin/sh",
            "+me:x:501:1::/evil:/bin/sh",
            "-me:x:501:1::/evil:/bin/sh",
            "me:x:501:1::/evil",
            "me:x:501:1::/evil:/bin/sh:more",
            "+",
            "",
        ] {
            assert_eq!(passwd(line).unwrap(), None, "{line}");
        }
    }

    #[test]
    fn refuses_a_relative_or_empty_home() {
        for home in ["", "home/me", "~", "."] {
            let line = format!("me:x:501:1::{home}:/bin/sh");
            assert!(passwd(&line).is_err(), "{home}");
        }
    }

    #[test]
    fn refuses_two_lines_for_one_uid_that_disagree() {
        let line = |home: &str| format!("me:x:501:1::{home}:/bin/sh\n");
        assert!(passwd(&(line("/home/me") + &line("/home/other"))).is_err());
        assert!(passwd(&line("/home/me").repeat(2)).unwrap().is_some());
    }

    #[test]
    fn a_program_that_fails_or_says_nothing_is_an_error() {
        for program in ["/usr/bin/false", "/usr/bin/true", "/no/such/program"] {
            assert!(ask(program, &[], &PASSWD, 501).is_err(), "{program}");
        }
    }

    /// The real database, read as the guard reads it.
    #[test]
    fn this_account_has_a_home() {
        assert!(super::super::system::home().unwrap().is_absolute());
    }
}
