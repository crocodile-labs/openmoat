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

use anyhow::{Context as _, Result, bail};
use openmoat_audit::WitnessKey;
use openmoat_proxy::{Answer, Endpoint};
use zeroize::Zeroizing;

use crate::home::Home;

/// The header the token goes in.
const AUTHORIZATION: &str = "Authorization";

/// Cloud's witness under the enrolled API (ADR-182): `--witness cloud` asks
/// `<API>/v1/witness`.
pub const WITNESS_PATH: &str = "/v1/witness";

/// Where the enrolled Cloud answers its witness's public key (ADR-182).
pub const KEY_PATH: &str = "/v1/witness/key";

/// What `--witness` and `witness add --cloud` say on a machine with no
/// enrolment.
const NOT_ENROLLED: &str =
    "this machine is not enrolled in OpenMoat Cloud: `openmoat cloud enrol` first";

/// The enrolled Cloud's witness URL, `<API as enrolled>/v1/witness`, for
/// `openmoat audit checkpoint --witness cloud`.
pub fn witness_url(home: &Home) -> Result<String> {
    let stored = crate::cloud::Stored::load(&home.delivery_dir())?.context(NOT_ENROLLED)?;
    crate::cloud::api(&stored.record.api)?;
    Ok(format!(
        "{}{WITNESS_PATH}",
        stored.record.api.trim_end_matches('/')
    ))
}

/// What sends one `GET` with its headers and gives the answer: a
/// `Poster`, or a test Cloud in memory.
pub type Get<'a> = dyn FnMut(&Endpoint, &[(&str, &str)]) -> Result<Answer> + 'a;

/// The public key of `cloud`'s witness (ADR-182): `GET <API>/v1/witness/key`
/// with the machine token, one line of the text `witness add` takes. Nothing
/// that does not read as a witness key is ever returned.
pub fn witness_key(cloud: &CloudCredential, get: &mut Get<'_>) -> Result<WitnessKey> {
    let endpoint = crate::cloud::at(cloud.api(), KEY_PATH);
    let host = &cloud.api().host;
    let bearer = cloud
        .bearer_for(&endpoint)
        .context("the witness key's address is not on the enrolled API")?;
    let agent = format!("openmoat/{}", env!("CARGO_PKG_VERSION"));
    let headers = [
        ("Accept", "text/plain"),
        ("User-Agent", agent.as_str()),
        (AUTHORIZATION, bearer),
    ];
    // An error names the endpoint, never a header's value.
    let answer = get(&endpoint, &headers)
        .with_context(|| format!("asking your Cloud at {host} for its witness key"))?;
    match answer.status {
        200 => {}
        401 => bail!(
            "your Cloud at {host} does not accept this machine's token; `openmoat cloud status` \
             says why"
        ),
        404 => bail!(
            "your Cloud at {host} runs no checkpoint witness (its admin sets one up), or is too \
             old to name it; nothing was added"
        ),
        status => bail!("HTTP {status} from your Cloud at {host} asking for its witness key"),
    }
    let text = answer
        .body
        .as_deref()
        .and_then(|b| std::str::from_utf8(b).ok())
        .map(str::trim)
        .with_context(|| format!("your Cloud at {host}'s witness key was not read whole"))?;
    WitnessKey::parse(text).ok().with_context(|| {
        format!(
            "your Cloud at {host} answered something that is not a witness key; nothing was added"
        )
    })
}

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
