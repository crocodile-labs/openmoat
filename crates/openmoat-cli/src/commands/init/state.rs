//! OpenMoat's own state as `init` writes it: the state directory, the default
//! policy, the audit log and its keys, and the search-path snapshot.

use std::io::Write as _;

use anyhow::{Result, bail};
use openmoat_core::DEFAULT_POLICY;

use crate::environment::Snapshot;
use crate::home::Home;
use crate::render::Deferred;

/// How [`write`] writes.
pub(super) struct Writing<'a> {
    pub dry_run: bool,
    /// No person over an existing lock: the recorded search path is kept.
    pub unattended: bool,
    /// `--strict`: a new policy gets `sandbox.strict: true`.
    pub strict: bool,
    /// The search path to record; `None` keeps the recorded one.
    pub snapshot: Option<&'a Snapshot>,
}

/// OpenMoat's own state: the directory, the default policy (kept when there is
/// one), the audit log and the search-path snapshot (the recorded one kept
/// when `unattended` or when [`search_path`] found nothing); the update a kept
/// policy can take from this release's default. `notes` is what every run
/// shows, `out` the detail `--verbose` adds.
pub(super) fn write(
    home: &Home,
    how: &Writing<'_>,
    (notes, out): (&mut Deferred, &mut Deferred),
) -> Result<Option<String>> {
    let Writing {
        dry_run,
        unattended,
        strict,
        snapshot,
    } = *how;
    let prefix = if dry_run { "would" } else { "✔" };
    if !dry_run {
        home.ensure()?;
    }
    writeln!(out, "{prefix} state directory  {}", home.root().display())?;

    let policy_path = home.policy_path();
    let wrote_policy = if dry_run {
        !policy_path.exists()
    } else if strict {
        home.ensure_policy_text(&strict_default())?
    } else {
        home.ensure_policy()?
    };
    let mut update = None;
    if wrote_policy {
        writeln!(
            out,
            "{prefix} policy           {} (defaults v1)",
            policy_path.display()
        )?;
        if strict {
            writeln!(
                notes,
                "{prefix} strict mode      sandbox.strict: true in {} (docs/POLICY.md §9.7)",
                policy_path.display()
            )?;
        }
    } else {
        writeln!(out, "✔ policy           {} (kept)", policy_path.display())?;
        if strict {
            // A narrowing of a policy the person may have edited: theirs to
            // make, shown as a diff (`policy edit`), not written here.
            writeln!(
                notes,
                "! --strict         {} was kept as it is; set `sandbox: strict: true` in it with \
                 `openmoat policy edit`",
                policy_path.display()
            )?;
        }
        update = crate::upgrade::available(home);
        if let Some(update) = &update {
            writeln!(
                out,
                "! policy update    {update}: `openmoat policy upgrade` shows them and asks"
            )?;
        }
    }

    // The log and its key (ADR-101), so the first call is keyed.
    let kept = if dry_run {
        None
    } else {
        crate::audit_key::open(home)?
    };
    writeln!(
        out,
        "{prefix} audit log        {}",
        home.audit_path().display()
    )?;
    if let Some(kept) = kept {
        writeln!(
            out,
            "  a new audit log starts with a new audit key; the previous key is kept as {} \
             (it still checks a log you moved aside)",
            kept.display()
        )?;
    }
    // The key checkpoints are signed with (ADR-110), kept across new logs:
    // its public key is what others check them with.
    if !dry_run && crate::audit_signing::ensure(home)?.1 {
        writeln!(
            out,
            "✔ audit signing    {} (its public key: `openmoat doctor`)",
            crate::audit_signing::path(home).display()
        )?;
    }

    if dry_run {
        writeln!(
            out,
            "would environment      {}",
            home.environment_path().display()
        )?;
    } else if unattended && home.environment_path().is_file() {
        writeln!(
            out,
            "· environment      {} kept: no person at a terminal to record a new search path",
            home.environment_path().display()
        )?;
    } else if let Some(snapshot) = snapshot {
        snapshot.save(&home.environment_path())?;
        writeln!(
            out,
            "✔ environment      {} ({} dirs, {} programs pinned)",
            home.environment_path().display(),
            snapshot.path.len(),
            snapshot.programs.len()
        )?;
    } else {
        writeln!(
            out,
            "· environment      {} kept",
            home.environment_path().display()
        )?;
    }
    Ok(update)
}

/// The default policy with `sandbox.strict: true` (`init --strict`): the line
/// goes first in the default's `sandbox:` mapping, so the rest of the text
/// stays the default's and `openmoat policy upgrade` sees one change of the
/// person's own.
pub(super) fn strict_default() -> String {
    // The default keeps the line ending it was checked out with (`\r\n` on
    // Windows), so the inserted lines use the same one, or nothing matches.
    let nl = newline_of(DEFAULT_POLICY);
    let at = format!("{nl}sandbox:{nl}");
    let strict = DEFAULT_POLICY.replacen(&at, &format!("{at}{}", strict_lines(nl)), 1);
    debug_assert_ne!(
        strict, DEFAULT_POLICY,
        "the default has a `sandbox:` mapping"
    );
    strict
}

/// The lines `--strict` adds at the top of the default's `sandbox:` mapping.
fn strict_lines(nl: &str) -> String {
    format!("  # `openmoat init --strict` (docs/POLICY.md §9.7){nl}  strict: true{nl}")
}

/// `\r\n` when `text` uses it, else `\n`.
fn newline_of(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

/// This shell's search path, as `init` records it; `None` when it finds none
/// of [`PINNED_PROGRAMS`](crate::environment::PINNED_PROGRAMS) (an empty or
/// broken `PATH`, a service's bare environment) and a snapshot is recorded
/// already, which is then kept. Without one it is refused: a snapshot that
/// pins nothing would check no program the guard resolves, and `init` would
/// say it succeeded.
pub(super) fn search_path(home: &Home) -> Result<Option<Snapshot>> {
    let snapshot = Snapshot::capture();
    if !snapshot.programs.is_empty() {
        return Ok(Some(snapshot));
    }
    if home.environment_path().is_file() {
        return Ok(None);
    }
    bail!(
        "this shell's PATH finds none of the programs OpenMoat pins (sh, git, curl, …), so \
         there is no search path to record and nothing was changed; run `openmoat init` from a \
         normal shell"
    )
}

#[cfg(test)]
mod tests {
    use openmoat_core::Policy;

    use super::*;

    /// `--strict` narrows the default by exactly one setting, and the result
    /// still parses and lints as the default does.
    #[test]
    fn the_strict_default_is_the_default_with_strict_mode_on() {
        let strict = strict_default();
        assert_ne!(
            strict, DEFAULT_POLICY,
            "the default has its `sandbox:` mapping"
        );
        assert!(!Policy::parse(DEFAULT_POLICY).unwrap().sandbox_strict());
        assert!(Policy::parse(&strict).unwrap().sandbox_strict());
        let removed = strict.replacen(&strict_lines(newline_of(DEFAULT_POLICY)), "", 1);
        assert_eq!(removed, DEFAULT_POLICY);
    }

    /// A default checked out with Windows line endings still gets the line.
    #[test]
    fn the_strict_lines_follow_the_defaults_line_ending() {
        assert_eq!(newline_of("a\r\nsandbox:\r\n"), "\r\n");
        assert_eq!(newline_of("a\nsandbox:\n"), "\n");
        assert!(strict_lines("\r\n").ends_with("strict: true\r\n"));
    }
}
