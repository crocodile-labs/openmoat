//! Linux: `/etc/passwd`, then `getent` for an account of a directory service
//! (LDAP, SSSD), which is not listed there.

use std::path::PathBuf;

use anyhow::{Context as _, Result};

use super::database::{PASSWD, ask, home_of};

const FILE: &str = "/etc/passwd";

pub(super) fn home() -> Result<PathBuf> {
    let uid = rustix::process::getuid().as_raw();
    // A comment field may be in an older encoding.
    let bytes = std::fs::read(FILE).with_context(|| format!("reading {FILE}"))?;
    match home_of(&String::from_utf8_lossy(&bytes), &PASSWD, uid)? {
        Some(home) => Ok(home),
        None => ask(
            "/usr/bin/getent",
            &["passwd", &uid.to_string()],
            &PASSWD,
            uid,
        ),
    }
}
