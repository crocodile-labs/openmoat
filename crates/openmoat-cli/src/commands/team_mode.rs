//! `openmoat team join`, `update` and `leave` (ADR-119): a team's signed
//! bundle as a managed layer over the person's policy, from a folder or
//! fetched with `--from <url>` (ADR-155).
//!
//! Person-only, like `openmoat policy install`: each changes what the guard
//! decides by and re-pins the lock, so each needs a terminal, no agent among
//! its parents and an intact lock, and the default policy denies `openmoat
//! team join|update|leave` to agents. What a change widens is shown by the
//! never-widen check (ADR-111), waits for the person's answer and, when the
//! possession gate is on, for its code (ADR-117). `team update --fetch-only`
//! alone needs no terminal: it installs nothing.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail, ensure};
use openmoat_core::Policy;
use openmoat_protocol::report::{ApplyFailure, ApplyOutcome};

use crate::cli::{TeamJoinArgs, TeamUpdateArgs};
use crate::exit::Code;
use crate::gate::{self, Pass};
use crate::home::{Home, create_private_dir, write_private};
use crate::integrity::{self, HookPins, Lock};
use crate::render::Deferred;
use crate::report::{Mark, Style};
use crate::team::bundle::{Refused, refused, unparsed};
use crate::team::fetch::{self, Source};
use crate::team::pending::{self, Pending};
use crate::team::report::{self, About};
use crate::team::{self, Bundle, Joined, Layer, bundle};

const JOIN: &str = "openmoat team join";
const UPDATE: &str = "openmoat team update";
const LEAVE: &str = "openmoat team leave";

/// Completes "refusing to …" over a drifted lock.
const UPDATING: &str = "update the team bundle";

/// The state directory, for a command only a person at a terminal runs.
fn person(command: &str) -> Result<Home> {
    crate::terminal::refuse_agent(command)?;
    if !crate::terminal::interactive() {
        bail!("`{command}` must be run by a person in a terminal, not from a hook or script");
    }
    Home::locate()
}

/// The bundle's folder, canonical. An address is refused: only `--from`
/// fetches.
fn source_dir(given: &Path) -> Result<PathBuf> {
    let text = given.to_string_lossy();
    ensure!(
        !fetch::is_url(&text) && !text.starts_with("git@"),
        "`{text}` is a URL: `--from <url>` fetches a bundle over HTTPS; for a repository, clone it \
         and give the clone's folder"
    );
    let dir = fs::canonicalize(given).with_context(|| format!("reading {}", given.display()))?;
    ensure!(dir.is_dir(), "{} is not a folder", dir.display());
    Ok(dir)
}

pub fn join(args: &TeamJoinArgs) -> Result<Code> {
    let home = person(JOIN)?;
    integrity::refuse_drift(&home, "join a team")?;
    if let Some(joined) = team::joined(&home)? {
        bail!(
            "this machine is in team `{}` already; `openmoat team update` installs its newer \
             bundle, `openmoat team leave` leaves it",
            joined.name
        );
    }
    let line = crate::signing::team_signer_line(&args.signer)?;
    create_private_dir(&home.team_dir())?;
    let staged = home.team_dir().join(".staged_signers");
    write_private(&staged, format!("{line}\n").as_bytes())?;
    let result = match (&args.from, &args.bundle) {
        (Some(url), _) => join_from(&home, url, &staged),
        (None, Some(folder)) => source_dir(folder).and_then(|source| {
            let bundle = bundle::verify(&home, &staged, &source)?;
            join_with(&home, &bundle, &source.to_string_lossy(), &staged)
        }),
        (None, None) => bail!("give the bundle's folder, or its address with `--from`"),
    };
    let _ = fs::remove_file(&staged);
    result
}

fn join_from(home: &Home, url: &str, staged: &Path) -> Result<Code> {
    let source = Source::open(home, url)?;
    let descriptor = source.descriptor()?;
    told(home, url, About::offered(&descriptor), || {
        let bundle = source.bundle(home, &descriptor, staged)?;
        join_with(home, &bundle, url, staged)
    })
}

fn join_with(home: &Home, bundle: &Bundle, source: &str, staged: &Path) -> Result<Code> {
    let before = home.load_policy_with_team(Layer::None)?;
    let after = home
        .load_policy_with_team(Layer::This(bundle))
        .map_err(unparsed)?;
    let mut out = Deferred::default();
    let what = format!("Joining team `{}`", bundle.manifest.name);
    let Some(accepted) = accepted(home, JOIN, &mut out, &what, &before, &after)? else {
        writeln!(out, "nothing changed")?;
        out.finish()?;
        return Ok(Code::Usage);
    };
    let key = fs::read(staged).with_context(|| format!("reading {}", staged.display()))?;
    integrity::refuse_drift(home, "join a team")?;
    write_private(&team::signers_path(home), &key)?;
    install(home, bundle, source)?;
    accepted.record(home, &what);
    let pinned = repin(home)?;
    summary(&mut out, bundle, "joined")?;
    writeln!(out, "{}", done(&format!("lock re-pinned ({pinned} files)")))?;
    out.finish()?;
    Ok(Code::Ok)
}

pub fn update(args: &TeamUpdateArgs) -> Result<Code> {
    if let (true, Some(url)) = (args.fetch_only, &args.from) {
        return fetch_only(url);
    }
    let home = person(UPDATE)?;
    if let Some(url) = &args.from {
        let offer = offered(&home, url)?;
        return told(&home, url, About::offered(&offer.descriptor), || {
            let bundle = offer.bundle(&home)?;
            update_to(&home, &offer.joined, &bundle, url)
        });
    }
    integrity::refuse_drift(&home, UPDATING)?;
    let (joined, signers) = membership(&home)?;
    if args.bundle.is_none()
        && let Some(waits) = pending::waiting(&home, &joined)
    {
        return told(&home, &waits.url, About::pending(&waits)?, || {
            let bundle = pending::verify(&home, &signers)?;
            update_to(&home, &joined, &bundle, &waits.url)
        });
    }
    let source = match &args.bundle {
        Some(given) => source_dir(given)?,
        None if fetch::is_url(&joined.source) => bail!(
            "no newer bundle waits here; this team's came from {source}: `{UPDATE} --from \
             {source}` asks it for a newer one",
            source = joined.source
        ),
        None => source_dir(Path::new(&joined.source))?,
    };
    let bundle = bundle::verify(&home, &signers, &source)?;
    update_to(&home, &joined, &bundle, &source.to_string_lossy())
}

/// The joined team and its key, which the lock pins.
fn membership(home: &Home) -> Result<(Joined, PathBuf)> {
    let joined = team::joined(home)?.context(
        "no team is joined here; `openmoat team join <folder> --signer <entry>` joins one",
    )?;
    let signers = team::trusted_signers(home).context(
        "the team's signing key is not pinned by the lock; leave the team and join it again",
    )?;
    Ok((joined, signers))
}

fn update_to(home: &Home, joined: &Joined, bundle: &Bundle, source: &str) -> Result<Code> {
    let mut out = Deferred::default();
    if let Some(done) = current(&mut out, joined, bundle)? {
        out.finish()?;
        return Ok(done);
    }
    let before = home.load_policy()?;
    let after = home
        .load_policy_with_team(Layer::This(bundle))
        .map_err(unparsed)?;
    let what = format!(
        "Updating team `{}` from serial {} to {}",
        joined.name, joined.serial, bundle.manifest.serial
    );
    let Some(accepted) = accepted(home, UPDATE, &mut out, &what, &before, &after)? else {
        writeln!(out, "nothing changed")?;
        out.finish()?;
        return Ok(Code::Usage);
    };
    integrity::refuse_drift(home, UPDATING)?;
    install(home, bundle, source)?;
    accepted.record(home, &what);
    let pinned = repin(home)?;
    summary(&mut out, bundle, "updated")?;
    writeln!(out, "{}", done(&format!("lock re-pinned ({pinned} files)")))?;
    out.finish()?;
    Ok(Code::Ok)
}

/// What a server offers a joined machine whose lock is intact.
struct Offer {
    joined: Joined,
    signers: PathBuf,
    source: Source,
    descriptor: openmoat_protocol::team::TeamBundleDescriptor,
}

impl Offer {
    fn bundle(&self, home: &Home) -> Result<Bundle> {
        self.source.bundle(home, &self.descriptor, &self.signers)
    }
}

/// Ask `url` what it offers. Over a drifted lock nothing is fetched further:
/// Cloud is told that the installed bundle drifted, or that the lock did.
fn offered(home: &Home, url: &str) -> Result<Offer> {
    let intact = integrity::refuse_drift(home, UPDATING);
    let (joined, signers) = match membership(home) {
        Ok(membership) => membership,
        Err(error) => return Err(intact.err().unwrap_or(error)),
    };
    let source = Source::open(home, url)?;
    if let Err(drift) = intact {
        if team_drifted(home) {
            report::send(home, url, About::installed(&joined)?, ApplyOutcome::Drifted);
        } else if let Ok(descriptor) = source.descriptor() {
            let reason = ApplyFailure::LockDrift;
            let outcome = ApplyOutcome::Failed { reason };
            report::send(home, url, About::offered(&descriptor), outcome);
        }
        return Err(drift);
    }
    let descriptor = source.descriptor()?;
    Ok(Offer {
        joined,
        signers,
        source,
        descriptor,
    })
}

/// Whether a file of the installed bundle is not what the lock pins.
fn team_drifted(home: &Home) -> bool {
    Lock::load(&home.lock_path()).is_ok_and(|lock| {
        team::installed_files(home)
            .iter()
            .chain([&home.team_path()])
            .any(|file| lock.verify_one(file).is_some())
    })
}

/// `team update --from <url> --fetch-only` (ADR-155 decision 2): fetch and
/// verify, keep a newer bundle for a person's `team update`, change nothing
/// the guard decides by.
fn fetch_only(url: &str) -> Result<Code> {
    crate::terminal::refuse_agent(UPDATE)?;
    let home = Home::locate()?;
    let offer = offered(&home, url)?;
    let about = About::offered(&offer.descriptor);
    let kept = keep_newer(&home, &offer, url);
    if let Some(outcome) = outcome_of(&kept, |outcome| *outcome) {
        report::send(&home, url, about, outcome);
    }
    let line = match kept? {
        ApplyOutcome::Accepted => format!(
            "team `{}` is current (serial {})",
            offer.joined.name, offer.joined.serial
        ),
        _ => format!(
            "team `{}`: serial {} is verified and waits for you; `{UPDATE}` in your terminal \
             shows what it changes and installs it",
            offer.joined.name, offer.descriptor.serial
        ),
    };
    let mut out = Deferred::default();
    writeln!(out, "{}", done(&line))?;
    out.finish()?;
    Ok(Code::Ok)
}

/// Keep what `offer` describes when it is newer than what is installed and
/// what waits. A bundle that is here already is not fetched again.
fn keep_newer(home: &Home, offer: &Offer, url: &str) -> Result<ApplyOutcome> {
    let described = &offer.descriptor;
    let offered = |sha256: &str, serial: u64| {
        described.manifest.sha256.as_str() == sha256 && described.serial == serial
    };
    let installed = offer.joined.serial;
    if offered(&offer.joined.manifest_sha256, installed) {
        return Ok(ApplyOutcome::Accepted);
    }
    let waits = pending::waiting(home, &offer.joined);
    let same = |w: &Pending| offered(&w.manifest_sha256, w.manifest.serial);
    if waits.as_ref().is_some_and(|w| same(w) && w.url == url) {
        return Ok(ApplyOutcome::PendingAcceptance);
    }
    let bundle = offer.bundle(home)?;
    // The same bundle from another address takes the waiting one's place.
    let newest = waits
        .filter(|w| !same(w))
        .map_or(installed, |w| w.manifest.serial);
    refuse_other(&offer.joined, &bundle, newest)?;
    pending::keep(home, &bundle, url)?;
    Ok(ApplyOutcome::Fetched)
}

/// Do `apply` with a bundle that came from `url`, and tell the Cloud that
/// served it what became of it.
fn told(
    home: &Home,
    url: &str,
    about: About,
    apply: impl FnOnce() -> Result<Code>,
) -> Result<Code> {
    let applied = apply();
    let outcome = outcome_of(&applied, |code| match code {
        Code::Ok => ApplyOutcome::Accepted,
        _ => ApplyOutcome::Failed {
            reason: ApplyFailure::RefusedByPerson,
        },
    });
    if let Some(outcome) = outcome {
        report::send(home, url, about, outcome);
    }
    applied
}

/// What to report of `result`; nothing for an error that says nothing about
/// the bundle, such as a wrong code or a full disk.
fn outcome_of<T>(result: &Result<T>, ok: impl FnOnce(&T) -> ApplyOutcome) -> Option<ApplyOutcome> {
    match result {
        Ok(value) => Some(ok(value)),
        Err(error) => {
            let reason = error.downcast_ref::<Refused>()?.reason;
            Some(ApplyOutcome::Failed { reason })
        }
    }
}

/// `Some` when nothing is to be installed: the same bundle, or one refused
/// for its name or serial.
fn current(out: &mut Deferred, joined: &Joined, bundle: &Bundle) -> Result<Option<Code>> {
    if bundle.digest() == joined.manifest_sha256 {
        let current = format!(
            "team `{}` is current (serial {})",
            joined.name, joined.serial
        );
        writeln!(out, "{}", done(&current))?;
        return Ok(Some(Code::Ok));
    }
    refuse_other(joined, bundle, joined.serial)?;
    Ok(None)
}

/// Refuse another team's bundle, and one whose serial is not above `newest`,
/// the one installed or waiting here.
fn refuse_other(joined: &Joined, bundle: &Bundle, newest: u64) -> Result<()> {
    let manifest = &bundle.manifest;
    if manifest.name != joined.name {
        return Err(refused(
            ApplyFailure::OtherTeam,
            format!(
                "the bundle is team `{}`'s, not `{}`'s: leave this team first",
                manifest.name, joined.name
            ),
        ));
    }
    if manifest.serial <= newest {
        let here = if newest == joined.serial {
            "installed"
        } else {
            "waiting"
        };
        return Err(refused(
            ApplyFailure::SerialNotNewer,
            format!(
                "refusing the bundle: its serial {} is not above the {here} {newest} (a team \
                 raises the serial with every bundle it publishes, so an older bundle cannot be \
                 installed again)",
                manifest.serial
            ),
        ));
    }
    Ok(())
}

pub fn leave() -> Result<Code> {
    let home = person(LEAVE)?;
    integrity::refuse_drift(&home, "leave the team")?;
    let joined = team::joined(&home)?.context("no team is joined here")?;
    let before = home.load_policy()?;
    let after = home.load_policy_with_team(Layer::None)?;
    let mut out = Deferred::default();
    let report = crate::widen::compare(&before, &after, &[])?;
    writeln!(
        out,
        "Leaving team `{}` removes its rules and settings:",
        joined.name
    )?;
    crate::widen::write_widenings(&mut out, &report, false)?;
    if !super::edit::confirm(&mut out, "Leave the team? [y/N] ")? {
        writeln!(out, "nothing changed")?;
        out.finish()?;
        return Ok(Code::Usage);
    }
    let pass = gate::pass(&home, LEAVE)?;
    integrity::refuse_drift(&home, "leave the team")?;
    let files = team::installed_files(&home);
    for file in files.iter().chain([&home.team_path()]) {
        let _ = fs::remove_file(file);
    }
    let _ = fs::remove_dir_all(team::rules_dir(&home));
    // Not an error: the team's files are half gone, and the lock must be re-pinned.
    let _ = pending::remove(&home);
    pass.record(
        &home,
        &format!("left team `{}`", joined.name),
        &crate::widen::ledger_lines(&report),
    );
    // Every team file stays pinned, as absent: one that appears later is drift.
    let pinned = repin(&home)?;
    let left = format!("left team `{}`; its rules no longer apply", joined.name);
    writeln!(out, "{}", done(&left))?;
    writeln!(out, "{}", done(&format!("lock re-pinned ({pinned} files)")))?;
    if let Some(line) = crate::managed_layer::stays() {
        writeln!(out, "  {line}")?;
    }
    out.finish()?;
    Ok(Code::Ok)
}

/// A change the person may make: with the gate's pass and what it widens, when
/// it widens or the check cannot rank it.
struct Accepted(Option<(Pass, Vec<String>)>);

impl Accepted {
    /// Record a loosening, once made, in the policy-change ledger.
    fn record(self, home: &Home, what: &str) {
        if let Some((pass, details)) = self.0 {
            pass.record(home, what, &details);
        }
    }
}

/// Show what moving from `before` to `after` changes; `None` when the person
/// declined what it widens. A change that widens asks the gate too.
fn accepted(
    home: &Home,
    command: &str,
    out: &mut Deferred,
    what: &str,
    before: &Policy,
    after: &Policy,
) -> Result<Option<Accepted>> {
    let report = crate::widen::compare(before, after, &[])?;
    if !report.widens() && !report.unchecked() {
        writeln!(
            out,
            "{}",
            done(&format!("{what} moves no call toward allow"))
        )?;
        return Ok(Some(Accepted(None)));
    }
    writeln!(out, "{what} widens your policy:")?;
    crate::widen::write_widenings(out, &report, false)?;
    if !super::edit::confirm(out, "Accept these changes? [y/N] ")? {
        return Ok(None);
    }
    let pass = gate::pass(home, command)?;
    let details = crate::widen::ledger_lines(&report);
    Ok(Some(Accepted(Some((pass, details)))))
}

/// Write the verified bytes, rule files first and the record last, so a
/// write cut short leaves a record whose digests do not match: drift, which
/// the guard denies, never a half-applied layer.
fn install(home: &Home, bundle: &Bundle, source: &str) -> Result<()> {
    let rules = team::rules_dir(home);
    let _ = fs::remove_dir_all(&rules);
    create_private_dir(&rules)?;
    for file in &bundle.files {
        write_private(&team::rule_path(home, &file.name), file.text.as_bytes())?;
    }
    write_private(&team::manifest_path(home), &bundle.manifest_bytes)?;
    write_private(&team::signature_path(home), &bundle.signature)?;
    let joined = Joined::of(bundle, source);
    joined.save(&home.team_path())?;
    // Not an error: the bundle is installed, and the lock must be re-pinned.
    if pending::waiting(home, &joined).is_none() {
        let _ = pending::remove(home);
    }
    Ok(())
}

/// Re-pin, keeping every pin, with the signing and team files as they are now.
fn repin(home: &Home) -> Result<usize> {
    let files = integrity::signing_files(home);
    let lock = integrity::repin_with(
        home,
        &crate::install::hook_binary()?,
        HookPins::Keep,
        &files,
        &[],
    )?;
    Ok(lock.entries.len())
}

fn summary(out: &mut Deferred, bundle: &Bundle, how: &str) -> Result<()> {
    let m = &bundle.manifest;
    let (deny, review) = bundle.files.iter().fold((0, 0), |(d, r), f| {
        (d + f.rules.deny.len(), r + f.rules.review.len())
    });
    let installed = format!(
        "{how} team `{}` (serial {}) signed by {}: {deny} deny, {review} review rule(s) in {} \
         file(s)",
        m.name,
        m.serial,
        bundle.signer,
        bundle.files.len()
    );
    writeln!(out, "{}", done(&installed))?;
    let settings = serde_json::to_value(&m.settings)?;
    if let Some(map) = settings.as_object().filter(|m| !m.is_empty()) {
        for (key, value) in map {
            writeln!(out, "  requires {key}: {value}")?;
        }
    }
    if !m.require_hooks.is_empty() {
        writeln!(
            out,
            "  requires the hook of: {}",
            m.require_hooks.join(", ")
        )?;
    }
    Ok(())
}

/// A line saying what was done, `✔` first and green at a terminal; the
/// bundle's own text in it (its name, its signer) is cleaned first.
fn done(text: &str) -> String {
    Style::detect().line(Mark::Ok, &crate::render::clean(text))
}
