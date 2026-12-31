//! The machine token on a witness request, for the enrolled Cloud's own
//! witness only (ADR-179).
//!
//! Cloud witnesses the checkpoints of its enrolled machines, and must know
//! whose log a request is: the request carries the machine token, as every
//! other request to Cloud does (`delivery/send.rs`). A witness a person runs
//! themselves, or anyone else's, must never receive it. So the token goes
//! only to a URL on the enrolled Cloud's API: the same scheme, host and port
//! as the API recorded at enrolment, and a path under the API's own path.
//! Anything else, a look-alike host, another port, plain http where the API
//! is https, a path beside the API's or one with a dot segment, gets no
//! header at all. The check is made for every request, on the endpoint the
//! request goes to.

use openmoat_proxy::Endpoint;
use zeroize::Zeroizing;

use crate::home::Home;

/// The header the token goes in.
const AUTHORIZATION: &str = "Authorization";

/// The enrolled Cloud's API and the `Bearer` value of the machine token.
/// `Debug` names the API only.
pub struct CloudCredential {
    api: Endpoint,
    bearer: Zeroizing<String>,
}

impl std::fmt::Debug for CloudCredential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudCredential")
            .field("host", &self.api.host)
            .finish_non_exhaustive()
    }
}

impl CloudCredential {
    /// The API recorded at enrolment and the machine token, for `token`.
    pub fn new(api: Endpoint, token: &str) -> Self {
        Self {
            api,
            bearer: Zeroizing::new(format!("Bearer {token}")),
        }
    }

    /// This machine's Cloud enrolment, when it has one that reads whole:
    /// none otherwise, and a witness of the person's own still works.
    pub fn load(home: &Home) -> Option<Self> {
        let stored = crate::cloud::Stored::load(&home.delivery_dir())
            .ok()
            .flatten()?;
        let api = crate::cloud::api(&stored.record.api).ok()?;
        Some(Self::new(api, stored.token.as_str()))
    }

    /// Whether `endpoint` is on this Cloud's API.
    #[must_use]
    pub fn covers(&self, endpoint: &Endpoint) -> bool {
        is_under(&self.api, endpoint)
    }

    /// The `Authorization` value for a request to `endpoint`: only when this
    /// Cloud's API [covers](Self::covers) it. The approvals channel that
    /// relays held calls to Cloud asks this for every request (ADR-181).
    #[must_use]
    pub fn bearer_for(&self, endpoint: &Endpoint) -> Option<&str> {
        self.covers(endpoint).then_some(self.bearer.as_str())
    }

    /// The enrolled API.
    #[must_use]
    pub fn api(&self) -> &Endpoint {
        &self.api
    }
}

/// The headers a request to `endpoint` carries besides its head: the machine
/// token when `cloud` covers the endpoint, else none.
pub fn headers<'a>(
    cloud: Option<&'a CloudCredential>,
    endpoint: &Endpoint,
) -> Vec<(&'static str, &'a str)> {
    cloud
        .filter(|c| c.covers(endpoint))
        .map(|c| (AUTHORIZATION, c.bearer.as_str()))
        .into_iter()
        .collect()
}

/// Whether `endpoint` is on `api`: the same scheme, host (in any case) and
/// port, and a path at or under the API's own path with no dot segment.
pub fn is_under(api: &Endpoint, endpoint: &Endpoint) -> bool {
    api.scheme == endpoint.scheme
        && api.host.eq_ignore_ascii_case(&endpoint.host)
        && api.port == endpoint.port
        && path_under(&api.path, &endpoint.path)
}

fn path_under(base: &str, path: &str) -> bool {
    let base = base.split('?').next().unwrap_or(base).trim_end_matches('/');
    let Some(rest) = path.strip_prefix(base) else {
        return false;
    };
    let dotted = path
        .split('/')
        .any(|s| s == "." || s == ".." || s.to_ascii_lowercase().contains("%2e"));
    (rest.is_empty() || rest.starts_with('/')) && !path.contains('?') && !dotted
}

#[cfg(test)]
mod tests;
