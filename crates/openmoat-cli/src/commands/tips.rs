//! The one tip the `openmoat` home screen shows (ADR-151): what `openmoat
//! init` leaves off and no longer asks about, decoy keys and sandboxed start
//! (ADR-106), with the flag that turns each on. It names only what can be
//! turned on here and is still off, so it goes once the person has acted;
//! `openmoat tips --off` hides it for good, `--on` brings it back.
//!
//! The marker file only hides a line of advice: nothing is decided from it,
//! so it is not pinned by the lock.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use crate::cli::TipsArgs;
use crate::exit::Code;
use crate::home::Home;
use crate::protection::os_sandbox::RunHere;

/// The marker file in the state directory that hides the tip.
const HIDDEN_FILE: &str = "tips-off";

fn hidden_path(home: &Home) -> PathBuf {
    home.root().join(HIDDEN_FILE)
}

pub fn run(args: &TipsArgs) -> Result<Code> {
    let home = Home::locate()?;
    let path = hidden_path(&home);
    if args.off {
        crate::home::write_private(&path, b"")?;
        println!("The home screen's tip is hidden; `openmoat tips --on` shows it again.");
        return Ok(Code::Ok);
    }
    if args.on {
        if path.exists() {
            std::fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))?;
        }
        println!("The home screen shows its tip again when there is one.");
        return Ok(Code::Ok);
    }
    let binary = crate::install::hook_binary()?;
    match text(available(&home, &binary)) {
        Some(tip) => println!("{tip}"),
        None => println!("No tip: decoy keys and sandboxed start are on, or cannot be used here."),
    }
    if path.exists() {
        println!("(hidden from the home screen; `openmoat tips --on` shows it there again)");
    }
    Ok(Code::Ok)
}

/// The home screen's tip line, unless hidden or there is nothing to offer.
pub fn home_line(home: &Home, binary: &Path) -> Option<String> {
    if hidden_path(home).exists() {
        return None;
    }
    text(available(home, binary)).map(|tip| format!("{tip} (hide: openmoat tips --off)"))
}

/// What is off and could be turned on here.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Off {
    /// No decoy is planted, and there is somewhere to plant one.
    decoys: bool,
    /// No agent has a shim, and one set up here can start in `openmoat run`.
    sandboxed_start: bool,
}

fn available(home: &Home, binary: &Path) -> Off {
    let decoys = crate::canary::Record::load(home).is_ok_and(|record| {
        record.decoys.is_empty()
            && crate::home::user_home()
                .is_ok_and(|user| !crate::canary::offers(&record, &user).is_empty())
    });
    let sandboxed_start = crate::start::Record::load(home).is_ok_and(|r| r.shims.is_empty()) && {
        let hosts = crate::mcp::set_up_hosts(home, binary);
        let search = crate::environment::absolute_search_path();
        crate::start::offers(home, binary, &hosts, &search, &RunHere::detect())
            .is_ok_and(|offers| !offers.is_empty())
    };
    Off {
        decoys,
        sandboxed_start,
    }
}

/// The tip for what is `off`; `None` when nothing is.
fn text(off: Off) -> Option<String> {
    let (what, flags) = match (off.decoys, off.sandboxed_start) {
        (true, true) => (
            "decoy keys and sandboxed start are off",
            "--decoys --sandboxed-start",
        ),
        (true, false) => ("decoy keys are off", "--decoys"),
        (false, true) => ("sandboxed start is off", "--sandboxed-start"),
        (false, false) => return None,
    };
    Some(format!("Tip: {what}; turn on: openmoat init {flags}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tip_names_only_what_is_still_off() {
        let both = Off {
            decoys: true,
            sandboxed_start: true,
        };
        assert_eq!(
            text(both).as_deref(),
            Some(
                "Tip: decoy keys and sandboxed start are off; turn on: openmoat init --decoys \
                 --sandboxed-start"
            )
        );
        let decoys = Off {
            decoys: true,
            ..Off::default()
        };
        assert_eq!(
            text(decoys).as_deref(),
            Some("Tip: decoy keys are off; turn on: openmoat init --decoys")
        );
        assert_eq!(text(Off::default()), None, "acted on: no tip");
    }

    #[test]
    fn a_hidden_tip_is_not_shown() {
        let dir = tempfile::tempdir().unwrap();
        let home = Home::at(dir.path().join("moat"));
        std::fs::create_dir_all(home.root()).unwrap();
        crate::home::write_private(&hidden_path(&home), b"").unwrap();
        assert_eq!(home_line(&home, Path::new("/nowhere/openmoat")), None);
    }
}
