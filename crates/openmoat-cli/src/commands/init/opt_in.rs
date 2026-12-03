//! `openmoat init`'s two opt-in extras (ADR-106), turned on by flag and never
//! asked about at set-up (ADR-151): `--decoys` plants decoy keys, and
//! `--sandboxed-start` makes typing each hook-only agent's name start it in
//! `openmoat run`'s sandbox. Typing the flag is the person's yes, so both are
//! refused without a person at a terminal (a script, an agent, `--yes` alone
//! never turns them on). Each names every file it writes, and `openmoat
//! uninstall` takes them back. The `openmoat` home screen offers them later
//! (`commands/tips.rs`).

use std::io::Write as _;
use std::path::Path;

use anyhow::{Result, bail};
use openmoat_hosts::Host;

use crate::canary;
use crate::cli::InitExtraArgs;
use crate::home::{Home, user_home};
use crate::protection::os_sandbox::RunHere;
use crate::render::Deferred;
use crate::report::Paths;
use crate::start::{self, enable};

/// The extras this run turns on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Extras {
    decoys: bool,
    sandboxed_start: bool,
}

impl Extras {
    /// The extras `args` asks for; refused, before anything is written, without
    /// a person at a terminal.
    pub fn of(args: &InitExtraArgs) -> Result<Self> {
        let extras = Self {
            decoys: args.decoys,
            sandboxed_start: args.sandboxed_start,
        };
        if (extras.decoys || extras.sandboxed_start)
            && !crate::terminal::person_for("openmoat init")
        {
            bail!(
                "`openmoat init --decoys` and `--sandboxed-start` write files in your home \
                 directory, so a person must run them in a terminal of their own; nothing was \
                 changed"
            );
        }
        Ok(extras)
    }

    /// Turn on what was asked for, for `hosts` (the agents set up in this
    /// run); whether anything was written.
    pub fn apply(
        self,
        home: &Home,
        binary: &Path,
        hosts: &[Host],
        out: &mut Deferred,
    ) -> Result<bool> {
        if !self.decoys && !self.sandboxed_start {
            return Ok(false);
        }
        let user = user_home()?;
        let paths = Paths::detect();
        let mut changed = false;
        if self.decoys {
            changed |= decoys(home, &user, &paths, out)?;
        }
        if self.sandboxed_start {
            changed |= sandboxed_start(home, binary, hosts, (&user, &paths), out)?;
        }
        Ok(changed)
    }
}

/// Plant every decoy there is a free name for.
fn decoys(home: &Home, user: &Path, paths: &Paths, out: &mut Deferred) -> Result<bool> {
    let mut record = canary::Record::load(home)?;
    let offers = canary::offers(&record, user);
    if offers.is_empty() {
        writeln!(
            out,
            "· decoy keys       none planted now: {} planted already, and each other name has \
             a file of yours or no folder",
            record.decoys.len()
        )?;
        return Ok(false);
    }
    let planted = canary::plant(home, &mut record, &offers)?;
    // Each file with the fake it holds: a file that appeared since the offer
    // was left alone, so only the planted ones are named.
    let planted: Vec<String> = offers
        .iter()
        .filter(|o| planted.contains(&o.file))
        .map(|o| format!("{} ({})", paths.path(&o.file), o.target.what))
        .collect();
    writeln!(
        out,
        "✔ decoy keys       {} planted: {}; reading or sending one is denied (rule canary)",
        planted.len(),
        planted.join(", ")
    )?;
    Ok(!planted.is_empty())
}

/// A shim for each of `hosts` that can start in `openmoat run` here and has
/// none yet (ADR-108 §8), with the protection score it has and will have.
fn sandboxed_start(
    home: &Home,
    binary: &Path,
    hosts: &[Host],
    (user, paths): (&Path, &Paths),
    out: &mut Deferred,
) -> Result<bool> {
    let search = crate::environment::absolute_search_path();
    let shims = start::offers(home, binary, hosts, &search, &RunHere::detect())?;
    if shims.is_empty() {
        writeln!(
            out,
            "· sandboxed start  no agent set up here can start in `openmoat run` without one \
             already; `openmoat confine <agent>` says why for each"
        )?;
        return Ok(false);
    }
    let score = crate::commands::run_default_score();
    for shim in &shims {
        writeln!(
            out,
            "  {:<16} {}: {}; {}",
            shim.host.display_name(),
            enable::score_change(score),
            enable::what_starts(shim),
            enable::evidence(shim.host)
        )?;
    }
    enable::enable(home, &shims, (user, paths), out)?;
    Ok(true)
}
