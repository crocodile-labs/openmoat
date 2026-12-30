//! `openmoat managed` (ADR-177): the policy this computer's administrator
//! installed, as the guard finds it, and installing and removing it
//! ([`crate::managed_layer::admin`]). Nothing here reads a person's own files,
//! so it answers whatever state theirs are in.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::Serialize;

use crate::cli::{Format, ManagedInstallArgs, ManagedRemoveArgs, ManagedStatusArgs};
use crate::exit::Code;
use crate::managed_layer::admin::{self, Change, Request};
use crate::managed_layer::hooks::{self, Holds};
use crate::managed_layer::{self, Found, Layer, only_administrators, signature};
use crate::render::{self, Deferred};
use crate::report::{Mark, Style};

/// What the guard finds at the layer's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum State {
    /// OpenMoat reads no layer on this system.
    Unsupported,
    None,
    InForce,
    /// It is there and every agent call is denied.
    Unusable,
}

/// What `--format json` prints.
#[derive(Debug, Serialize)]
struct Status {
    state: State,
    path: Option<PathBuf>,
    /// Why it cannot be used.
    problem: Option<String>,
    layer: Option<Shown>,
    /// Each agent's file for the hook of every account (ADR-178).
    hooks: Vec<hooks::Shown>,
    /// What `--check` found wrong; absent without it.
    #[serde(skip_serializing_if = "Option::is_none")]
    findings: Option<Vec<Finding>>,
}

/// One reason `--check` exits 1.
#[derive(Debug, Serialize)]
struct Finding {
    /// `unsupported`, `missing`, `unusable`, `writable`, `program`, `serial`,
    /// `signature`, or a `hook-` one of [`hooks::findings`].
    check: &'static str,
    detail: String,
}

#[derive(Debug, Serialize)]
struct Shown {
    team: String,
    serial: u64,
    deny: usize,
    review: usize,
    /// The name its signing key was installed under.
    signer: String,
    /// The key's fingerprint; `null` where `ssh-keygen` cannot say.
    fingerprint: Option<String>,
    /// Whether the signature verifies now with that key; `null` where it
    /// cannot be asked. The file's ownership, not this, is what the guard
    /// trusts it by.
    signature_verifies: Option<bool>,
    manifest_sha256: String,
    installed_at_ms: i64,
}

impl Shown {
    fn of(layer: &Layer) -> Self {
        let (deny, review) = layer.rule_count();
        Self {
            team: layer.manifest.name.clone(),
            serial: layer.manifest.serial,
            deny,
            review,
            signer: layer.signer_name().to_owned(),
            fingerprint: signature::fingerprint(layer).ok(),
            signature_verifies: signature::verifies(layer, &layer.record.signer).ok(),
            manifest_sha256: layer.digest(),
            installed_at_ms: layer.record.installed_at_ms,
        }
    }
}

pub fn status(args: &ManagedStatusArgs) -> Result<Code> {
    let path = managed_layer::path();
    let found = managed_layer::read();
    let findings = args
        .signer
        .as_deref()
        .zip(args.serial)
        .filter(|_| args.check)
        .map(|(signer, serial)| check(path.as_deref(), &found, signer, serial, args.hooks))
        .transpose()?;
    let (state, layer) = match &found {
        _ if path.is_none() => (State::Unsupported, None),
        Ok(found) => match found.as_ref() {
            Some(layer) => (State::InForce, Some(Shown::of(layer))),
            None => (State::None, None),
        },
        Err(_) => (State::Unusable, None),
    };
    let status = Status {
        state,
        path,
        problem: found.as_ref().err().map(managed_layer::cause),
        layer,
        hooks: hooks::shown(),
        findings,
    };
    match args.format {
        Format::Json => render::json(&status)?,
        Format::Text => text(&status)?,
    }
    Ok(match &status.findings {
        Some(findings) if !findings.is_empty() => Code::Failed,
        _ => Code::Ok,
    })
}

/// What keeps the layer `found` at `path` from being the one signed by
/// `signer`, at `serial` or above, that no other account can change; with
/// `hooks`, what is wrong with the hook of every account too.
fn check(
    path: Option<&Path>,
    found: &Result<Found>,
    signer: &str,
    serial: u64,
    hooks: bool,
) -> Result<Vec<Finding>> {
    let mut findings = Vec::new();
    let mut add = |check, detail: String| findings.push(Finding { check, detail });
    let Some(path) = path else {
        add(
            "unsupported",
            "OpenMoat reads no policy here yet".to_owned(),
        );
        return Ok(findings);
    };
    // The guard tells a removed file from one that never was by nothing, and
    // asks of its own account only: a parent another account may write is
    // looked for here, with or without the file (decision 2).
    let there = managed_layer::nearest(path);
    let writable = only_administrators(there).err().map(|e| format!("{e:#}"));
    match found {
        // Not there, which a hook of every account makes an error.
        Err(_) if there != path => add("missing", format!("there is no {}", path.display())),
        Err(error) => add("unusable", managed_layer::cause(error)),
        Ok(found) => match found.as_ref() {
            None => add("missing", format!("there is no {}", path.display())),
            Some(layer) => {
                if let Err(error) = admin::everyone_reads(path) {
                    add("unusable", format!("{error:#}"));
                }
                let installed = layer.manifest.serial;
                if installed < serial {
                    let detail = format!("serial {installed} is installed, below {serial}");
                    add("serial", detail);
                }
                match signature::verifies(layer, signer) {
                    Ok(true) => {}
                    Ok(false) => add(
                        "signature",
                        "that key did not sign it: it was changed, or another key signed it".into(),
                    ),
                    Err(error) => add("signature", format!("cannot be checked: {error:#}")),
                }
            }
        },
    }
    if let Some(detail) = writable {
        add("writable", detail);
    }
    if admin::is_administrator()
        && let Err(error) = admin::own_program()
    {
        add("program", format!("{error:#}"));
    }
    if hooks {
        for (check, detail) in hooks::findings()? {
            add(check, detail);
        }
    }
    Ok(findings)
}

pub fn install(args: &ManagedInstallArgs) -> Result<Code> {
    let done = admin::install(&Request {
        bundle: &args.bundle,
        signer: &args.signer,
        replace_signer: args.replace_signer,
        allow_widening: args.allow_widening,
        hooks: args.hooks,
    })?;
    let style = Style::detect();
    let mut out = Deferred::default();
    let (name, serial) = (&done.layer.manifest.name, done.layer.manifest.serial);
    if let Change::ReplacedUnverified(why) = &done.change {
        let line = format!(
            "the file that was there is no signed policy ({why}), so neither its serial nor its \
             rules were compared with the new ones"
        );
        writeln!(
            out,
            "{}",
            style.line(Mark::Attention, &render::clean(&line))
        )?;
    }
    let what = match &done.change {
        Change::Unchanged => "is in force already".to_owned(),
        Change::Repaired => "was put back as it was installed".to_owned(),
        Change::Updated(from) => format!("replaces serial {from}"),
        Change::First | Change::ReplacedUnverified(_) => "is installed".to_owned(),
    };
    let (deny, review) = done.layer.rule_count();
    let line = format!(
        "policy of `{name}`, serial {serial}, {what}: {deny} deny, {review} review rules for \
         every account"
    );
    writeln!(out, "{}", style.line(Mark::Ok, &render::clean(&line)))?;
    for lost in &done.loosened {
        writeln!(out, "  no longer held: {}", render::clean(lost))?;
    }
    for hook in &done.hooks {
        let what = if hook.written {
            "is installed"
        } else {
            "is in place already"
        };
        let line = format!(
            "hook of {} for every account {what}: {}",
            hook.agent,
            hook.file.display()
        );
        writeln!(out, "{}", style.line(Mark::Ok, &render::clean(&line)))?;
    }
    if !args.hooks && hooks::shown().iter().any(|h| h.holds != Holds::None) {
        let line = "the agents' managed hook files were not changed; `--hooks` installs or repairs \
                    OpenMoat's";
        writeln!(out, "{}", style.line(Mark::Info, line))?;
    }
    out.finish()?;
    Ok(Code::Ok)
}

pub fn remove(args: &ManagedRemoveArgs) -> Result<Code> {
    let removed = admin::remove(args.hooks)?;
    let style = Style::detect();
    let mut out = Deferred::default();
    for file in &removed.hooks {
        let line = format!("the hook of every account is removed: {}", file.display());
        writeln!(out, "{}", style.line(Mark::Ok, &render::clean(&line)))?;
    }
    if args.hooks && removed.hooks.is_empty() {
        let line = "there is no hook of every account to remove";
        writeln!(out, "{}", style.line(Mark::Ok, line))?;
    }
    let line = if args.hooks {
        "the administrator's policy was not changed".to_owned()
    } else if removed.was_there {
        "the administrator's policy is removed; every account is under its own again".to_owned()
    } else {
        format!("there is no policy to remove ({})", removed.file.display())
    };
    writeln!(out, "{}", style.line(Mark::Ok, &line))?;
    out.finish()?;
    Ok(Code::Ok)
}

fn text(status: &Status) -> Result<()> {
    let style = Style::detect();
    let mut out = Deferred::default();
    let path = status.path.as_deref().unwrap_or(Path::new("")).display();
    let (mark, head) = match (status.state, &status.layer) {
        (State::Unsupported, _) => (
            Mark::Info,
            "OpenMoat reads no administrator's policy on this system yet".to_owned(),
        ),
        (State::Unusable, _) => (
            Mark::Broken,
            format!(
                "the policy this computer's administrator installed cannot be used, so every \
                 agent call is denied: {}",
                status.problem.as_deref().unwrap_or_default()
            ),
        ),
        (_, None) => (
            Mark::Info,
            format!("this computer's administrator installed no policy ({path})"),
        ),
        (_, Some(layer)) => (
            Mark::Ok,
            format!(
                "policy of `{}`, serial {}, installed by this computer's administrator: {} deny, \
                 {} review rules",
                layer.team, layer.serial, layer.deny, layer.review
            ),
        ),
    };
    writeln!(out, "{}", style.line(mark, &render::clean(&head)))?;
    if let Some(layer) = &status.layer {
        let signature = match layer.signature_verifies {
            Some(true) => "verifies",
            Some(false) => "does not verify: the file was changed after it was installed",
            None => "not checked: the system's ssh-keygen gave no answer",
        };
        let key = layer.fingerprint.as_deref().unwrap_or("key not read");
        for (name, value) in [
            ("file", path.to_string()),
            ("signed by", format!("{} · {key}", layer.signer)),
            ("signature", signature.to_owned()),
            ("manifest", format!("sha256:{}", layer.manifest_sha256)),
            ("installed", crate::time::timestamp(layer.installed_at_ms)),
        ] {
            writeln!(out, "  {name:<10} {}", render::clean(&value))?;
        }
        writeln!(
            out,
            "It adds to your own policy and only narrows it. Only the administrator changes it."
        )?;
    }
    for hook in status.hooks.iter().filter(|h| h.holds != Holds::None) {
        let (mark, what) = match hook.holds {
            Holds::EveryAccount => (Mark::Ok, "hook installed for every account"),
            Holds::Unreadable => (Mark::Broken, "managed hook file cannot be read"),
            Holds::None | Holds::Other => (Mark::Info, "another managed hook file"),
        };
        let line = format!("{}: {what}: {}", hook.name, hook.path.display());
        writeln!(out, "{}", style.line(mark, &render::clean(&line)))?;
    }
    for finding in status.findings.iter().flatten() {
        let line = format!("{}: {}", finding.check, finding.detail);
        writeln!(out, "{}", style.line(Mark::Broken, &render::clean(&line)))?;
    }
    if status.findings.as_ref().is_some_and(Vec::is_empty) {
        let line = "the check passes: signed by that key, and at that serial or above";
        writeln!(out, "{}", style.line(Mark::Ok, line))?;
    }
    out.finish()
}
