//! The machine side of OpenMoat Cloud (ADR-148, ADR-152, ADR-153): the
//! device-code sign-in `openmoat cloud enrol` runs, the files it keeps, the
//! Cloud sink it writes into `delivery.yaml`, and the messages `cloud leave`
//! and the sink send.
//!
//! Everything Cloud is sent is built from `openmoat-protocol`'s types; every
//! request goes through a [`CloudEndpoint`], which the tests replace with an
//! in-process fake. The API's address is the one the person named
//! (`--api`, else `OPENMOAT_CLOUD_API`, else [`DEFAULT_API`]), over https; plain http only to this
//! machine and only in a debug build, for the tests. The `api` Cloud names in
//! its enrolment answer is never used: Cloud cannot choose where a machine
//! sends.

mod browser;
pub mod discovery;
mod endpoint;
mod flow;
pub mod org_key;
mod sink_file;
mod store;

pub use browser::open as open_browser;
pub use endpoint::{CloudEndpoint, Failure, HttpEndpoint};
pub use flow::{Clock, Outcome, SystemClock, poll, poll_showing};
pub use sink_file::{Removed, add_sink, add_sink_sharing, remove_sink};
#[cfg(test)]
pub use store::key_path as store_key_path;
pub use store::{Record, Stored, read_key};

use anyhow::{Result, ensure};
use openmoat_protocol::{Group, Share};
use openmoat_proxy::{Endpoint, Scheme};

/// Where OpenMoat Cloud's API is, unless the person names another.
pub const DEFAULT_API: &str = "https://api.openmoat.dev";

/// The environment variable naming another Cloud's API when `--api` does not: a
/// self-hosted Cloud, or one run locally. Only `cloud enrol` reads it, and only a
/// person at a terminal runs that; `leave` and the sink use the API recorded at
/// enrolment.
pub const API_ENV: &str = "OPENMOAT_CLOUD_API";

/// The API `cloud enrol` talks to: `--api`, else [`API_ENV`] when set and not
/// empty, else [`DEFAULT_API`].
#[must_use]
pub fn api_url(flag: Option<&str>, env: Option<&str>) -> String {
    flag.or(env.map(str::trim).filter(|v| !v.is_empty()))
        .unwrap_or(DEFAULT_API)
        .to_owned()
}

/// The id of the sink `cloud enrol` adds to `delivery.yaml`.
pub const SINK_ID: &str = "cloud";

/// What a Cloud sink sends, as a person reads it: `metadata only · full text
/// off`, or `metadata + sessions, taint · full text off · names on`.
#[must_use]
pub fn sends(share: &Share, full_text: bool) -> String {
    let groups: Vec<&str> = share.groups().map(Group::name).collect();
    let mut parts = vec![if groups.is_empty() {
        "metadata only".to_owned()
    } else {
        format!("metadata + {}", groups.join(", "))
    }];
    parts.push(
        if full_text {
            "full text on"
        } else {
            "full text off"
        }
        .to_owned(),
    );
    if share.names().is_some() {
        parts.push("names on".to_owned());
    }
    parts.join(" · ")
}

/// The API at `url`: https, or plain http to this machine in a debug build.
pub fn api(url: &str) -> Result<Endpoint> {
    let endpoint = Endpoint::parse(url.trim_end_matches('/'))?;
    ensure!(
        endpoint.scheme == Scheme::Https || cfg!(debug_assertions),
        "`{url}`: OpenMoat Cloud is reached over https only"
    );
    Ok(endpoint)
}

/// `api` with `path` (`/v1/enrol/start`) after its own path.
#[must_use]
pub fn at(api: &Endpoint, path: &str) -> Endpoint {
    let mut endpoint = api.clone();
    endpoint.path = format!("{}{path}", api.path.trim_end_matches('/'));
    endpoint
}

#[cfg(test)]
pub(crate) mod tests;
