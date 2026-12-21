//! A Cloud sink in `delivery.yaml` (ADR-152, ADR-153 decision 2):
//!
//! ```yaml
//! sinks:
//!   - id: cloud
//!     cloud: https://api.openmoat.dev
//!     org: acme-labs
//!     full_text: false
//!     share: []
//!     share_names: false
//!     inventory: true
//! ```
//!
//! `openmoat cloud enrol` writes it with metadata only, the inventory on
//! (ADR-172), and `share: []`, or
//! with the analytics groups when the person says yes to its one question
//! (ADR-169); anything more is a person's edit, accepted with `openmoat
//! doctor --accept`. Its token and the organisation key are files `cloud enrol`
//! wrote in the state directory's `delivery/`, never settings here.

use std::path::PathBuf;

use anyhow::{Result, bail, ensure};
use openmoat_protocol::Share;
use openmoat_protocol::ids::OrgSlug;
use openmoat_protocol::repository::RepositorySalt;
use openmoat_proxy::{Endpoint, Scheme};

use super::Kind;
use crate::home::Home;

/// The Cloud settings of one sink as the file holds them.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    pub org: Option<String>,
    pub share: Option<Vec<String>>,
    pub share_names: Option<bool>,
    pub full_text: Option<bool>,
    pub repository_salt: Option<String>,
    /// The sink's `inventory:`, which any kind of sink may say.
    pub inventory: bool,
}

/// A checked Cloud sink.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudSink {
    pub org: OrgSlug,
    /// The groups it sends beyond metadata only, and whether names go too.
    pub share: Share,
    /// Each event with its masked text (ADR-152 decision 5).
    pub full_text: bool,
    /// The salt repository hashes are made with; none, none are made.
    pub repository_salt: Option<RepositorySalt>,
    /// Whether it sends the machine's inventory too (ADR-172), as the
    /// sink's `inventory:` says.
    pub inventory: bool,
    /// The state directory's `delivery/`, which holds the token and the key.
    pub delivery_dir: PathBuf,
}

/// The Cloud settings of a sink of `kind` at `endpoint`: refused on any other
/// kind, and a Cloud sink must say `org:`, list only known groups, and use
/// https (plain http to this machine only in a debug build, for the tests).
pub fn check(
    settings: &Settings,
    kind: Kind,
    endpoint: &Endpoint,
    home: &Home,
) -> Result<Option<CloudSink>> {
    if kind != Kind::Cloud {
        ensure!(
            settings.org.is_none()
                && settings.share.is_none()
                && settings.share_names.is_none()
                && settings.full_text.is_none()
                && settings.repository_salt.is_none(),
            "`org:`, `share:`, `share_names:`, `full_text:` and `repository_salt:` belong to a \
             `cloud:` sink"
        );
        return Ok(None);
    }
    ensure!(
        endpoint.scheme == Scheme::Https || cfg!(debug_assertions),
        "a Cloud sink is sent over https only"
    );
    let Some(org) = &settings.org else {
        bail!("a Cloud sink needs `org:`, the organisation `openmoat cloud enrol` joined");
    };
    let org = OrgSlug::new(org).map_err(anyhow::Error::msg)?;
    let groups = settings.share.as_deref().unwrap_or_default();
    let share = Share::parse(
        groups.iter().map(String::as_str),
        settings.share_names.unwrap_or(false),
    )
    .map_err(anyhow::Error::msg)?;
    let repository_salt = settings
        .repository_salt
        .as_deref()
        .map(RepositorySalt::new)
        .transpose()
        .map_err(anyhow::Error::msg)?;
    Ok(Some(CloudSink {
        org,
        share,
        full_text: settings.full_text.unwrap_or(false),
        repository_salt,
        inventory: settings.inventory,
        delivery_dir: home.delivery_dir(),
    }))
}

/// The sink `openmoat cloud enrol` adds: metadata only, and the groups of
/// `share` (none, unless the person said yes to sharing analytics, ADR-169);
/// never names, never full text; the inventory on, as the privacy screen
/// says (ADR-172).
#[must_use]
pub fn sink_yaml(id: &str, api: &str, org: &OrgSlug, share: &Share) -> String {
    let groups: Vec<&str> = share.groups().map(openmoat_protocol::Group::name).collect();
    format!(
        "  - id: {id}\n    cloud: {api}\n    org: {org}\n    full_text: false\n    \
         share: [{}]\n    share_names: false\n    inventory: true\n",
        groups.join(", ")
    )
}
