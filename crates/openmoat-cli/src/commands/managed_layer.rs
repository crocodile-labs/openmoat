//! `openmoat managed status` (ADR-177): the policy this computer's
//! administrator installed, as the guard finds it. It reads that file and
//! nothing of the person's, so it answers whatever state theirs are in.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::Serialize;

use crate::cli::{Format, ManagedStatusArgs};
use crate::exit::Code;
use crate::home::write_private;
use crate::integrity::sha256_hex;
use crate::managed_layer::{self, Layer};
use crate::render::{self, Deferred};
use crate::report::{Mark, Style};
use crate::signing::{self, Signed};

/// The system's `ssh-keygen`: this command reads no person's snapshot.
const SSH_KEYGEN: &str = "/usr/bin/ssh-keygen";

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
        let signer = layer.record.signer.split_whitespace().next();
        let (fingerprint, signature_verifies) = signature(layer);
        Self {
            team: layer.manifest.name.clone(),
            serial: layer.manifest.serial,
            deny,
            review,
            signer: signer.unwrap_or_default().to_owned(),
            fingerprint,
            signature_verifies,
            manifest_sha256: sha256_hex(layer.record.manifest.as_bytes()),
            installed_at_ms: layer.record.installed_at_ms,
        }
    }
}

/// The signing key's fingerprint and whether the signature verifies with it,
/// each `None` where it cannot be asked.
fn signature(layer: &Layer) -> (Option<String>, Option<bool>) {
    let program = Path::new(SSH_KEYGEN);
    if !program.is_file() {
        return (None, None);
    }
    let Ok(line) = signing::team_signer_line(&layer.record.signer) else {
        return (None, Some(false));
    };
    let asked = crate::team::bundle::in_staging(|dir| {
        let (signers, sig, key) = (dir.join("signers"), dir.join("sig"), dir.join("key.pub"));
        write_private(&signers, format!("{line}\n").as_bytes())?;
        write_private(&sig, layer.record.signature.as_bytes())?;
        // `<name> <options> <type> <base64>`: a `.pub` file is the last two.
        let public = line.splitn(3, ' ').last().unwrap_or_default();
        write_private(&key, format!("{public}\n").as_bytes())?;
        let manifest = layer.record.manifest.as_bytes();
        let signed = signing::verify(program, &signers, manifest, &sig, Signed::TeamBundle)?;
        Ok((signing::fingerprint(program, &key).ok(), signed.is_some()))
    });
    asked.map_or((None, None), |(key, verifies)| (key, Some(verifies)))
}

pub fn status(args: &ManagedStatusArgs) -> Result<Code> {
    let path = managed_layer::path();
    let found = managed_layer::read();
    let status = match &found {
        _ if path.is_none() => Status {
            state: State::Unsupported,
            path,
            problem: None,
            layer: None,
        },
        Ok(found) => Status {
            state: match found.as_ref() {
                Some(_) => State::InForce,
                None => State::None,
            },
            path,
            problem: None,
            layer: found.as_ref().as_ref().map(Shown::of),
        },
        Err(error) => Status {
            state: State::Unusable,
            path,
            problem: Some(managed_layer::cause(error)),
            layer: None,
        },
    };
    match args.format {
        Format::Json => render::json(&status)?,
        Format::Text => text(&status)?,
    }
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
    out.finish()
}
