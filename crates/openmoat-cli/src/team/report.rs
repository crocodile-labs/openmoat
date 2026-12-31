//! What became of a team bundle, told to the Cloud that served it (ADR-155
//! decision 7, ADR-153 decision 7): a `TeamApplyReport`, a code and never an
//! error's text. Sent only by an enrolled machine whose accepted Cloud sink
//! lists `team` in `share:`, and only about a bundle that same Cloud served.

use anyhow::Result;
use openmoat_protocol::ids::{PackName, Sha256Hex};
use openmoat_protocol::report::{ApplyOutcome, Since, TeamApplyReport};
use openmoat_protocol::team::TeamBundleDescriptor;

use super::Joined;
use super::pending::Pending;
use crate::cloud::{self, HttpEndpoint, Stored};
use crate::home::Home;

/// The bundle a report is about.
#[derive(Debug, Clone)]
pub struct About {
    team: PackName,
    serial: u64,
    manifest_sha256: Sha256Hex,
}

impl About {
    fn new(team: &str, serial: u64, manifest_sha256: &str) -> Result<Self> {
        Ok(Self {
            team: PackName::new(team).map_err(anyhow::Error::msg)?,
            serial,
            manifest_sha256: Sha256Hex::new(manifest_sha256).map_err(anyhow::Error::msg)?,
        })
    }

    /// The installed bundle.
    pub fn installed(joined: &Joined) -> Result<Self> {
        Self::new(&joined.name, joined.serial, &joined.manifest_sha256)
    }

    /// The bundle that waits for a person.
    pub fn pending(pending: &Pending) -> Result<Self> {
        let manifest = &pending.manifest;
        Self::new(&manifest.name, manifest.serial, &pending.manifest_sha256)
    }

    /// The bundle a server offers.
    pub fn offered(descriptor: &TeamBundleDescriptor) -> Self {
        Self {
            team: descriptor.team.clone(),
            serial: descriptor.serial,
            manifest_sha256: descriptor.manifest.sha256.clone(),
        }
    }
}

/// Tell the Cloud that served the bundle at `url` its `outcome`. A report that
/// does not arrive changes nothing here: it is one line on stderr.
pub fn send(home: &Home, url: &str, about: About, outcome: ApplyOutcome) {
    if let Err(why) = try_send(home, url, about, outcome) {
        let why = format!("{why:#}");
        let why = crate::render::clean(&why);
        eprintln!("OpenMoat Cloud was not told what became of the team bundle: {why}");
    }
}

fn try_send(home: &Home, url: &str, about: About, outcome: ApplyOutcome) -> Result<()> {
    let Some(stored) = Stored::load(&home.delivery_dir())? else {
        return Ok(());
    };
    let api = cloud::api(&stored.record.api)?;
    if !crate::audit_witness::is_under(&api, &cloud::api(url)?) {
        return Ok(());
    }
    let sink = crate::delivery::load_pinned(home)?
        .and_then(|(config, _)| config.sinks.into_iter().find_map(|s| s.cloud));
    if !sink.is_some_and(|s| s.share.sends::<TeamApplyReport>(stored.record.protocol)) {
        return Ok(());
    }
    let report = TeamApplyReport {
        v: TeamApplyReport::SINCE,
        machine: stored.record.machine,
        ts_ms: crate::time::now_ms(),
        team: about.team,
        serial: about.serial,
        manifest_sha256: about.manifest_sha256,
        outcome,
    };
    HttpEndpoint::new(api)?
        .team_report(&stored.token, &report)
        .map_err(|e| anyhow::Error::msg(e.to_string()))
}
