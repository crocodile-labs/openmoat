//! The requests a machine makes of Cloud outside audit delivery: the
//! device-code sign-in, leaving, and asking whether its token is still
//! accepted (`cloud status --check`, a request with the token and no body,
//! answered by its status alone), and CI's merge check result
//! ([`HttpEndpoint::check_diff`]). [`CloudEndpoint`] is what the commands
//! call; [`HttpEndpoint`] makes the requests, and the tests give a fake.
//!
//! Each answer is read with `openmoat_protocol::read_message`: its version
//! first, then a body with only the fields its type defines. An answer that
//! does not read is refused, never guessed at.

use std::time::Duration;

use openmoat_protocol::enrol::{
    EnrolPoll, EnrolPollResult, EnrolStart, EnrolStarted, MachineToken,
};
use openmoat_protocol::report::{CheckDiffReport, MachineLeave, TeamApplyReport};
use openmoat_proxy::{Endpoint, PostError, Poster, Roots, SystemResolver};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Each step of a request (connect, write, read) gets this long.
const STEP_TIMEOUT: Duration = Duration::from_secs(15);

/// Where CI sends the merge check's result, after the API's address: the
/// contract shared with Cloud.
pub const CHECK_DIFF_PATH: &str = "/v1/ci/check-diff";

/// Where a machine says what became of a team bundle, after the API's
/// address: the contract shared with Cloud.
const TEAM_REPORTS_PATH: &str = "/v1/team-reports";

/// Why a request did not get a usable answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Cloud could not be reached, or asked to try later (a `5xx`, `429`).
    Retry(String),
    /// An answer that trying again cannot change: a refused URL, a `4xx`,
    /// a body that is not the message expected.
    Refused(String),
    /// `HTTP 401` to a request with the machine's token: Cloud does not
    /// accept it (revoked in the console, or expired).
    TokenRefused,
}

impl Failure {
    /// The HTTP status Cloud refused with (`404` of `HTTP 404`); `None` for a
    /// failure that is not an answer's status: no answer, a refused URL, a body
    /// that is not the message expected.
    #[must_use]
    pub fn refused_status(&self) -> Option<u16> {
        match self {
            Self::Refused(why) => why.strip_prefix("HTTP ")?.parse().ok(),
            Self::Retry(_) | Self::TokenRefused => None,
        }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Retry(why) | Self::Refused(why) => f.write_str(why),
            Self::TokenRefused => {
                f.write_str("HTTP 401: Cloud does not accept this machine's token")
            }
        }
    }
}

/// The Cloud API, as the commands use it.
pub trait CloudEndpoint {
    /// Start a sign-in (RFC 8628 3.1).
    fn start(&self, message: &EnrolStart) -> Result<EnrolStarted, Failure>;
    /// Ask whether the person finished (RFC 8628 3.4).
    fn poll(&self, message: &EnrolPoll) -> Result<EnrolPollResult, Failure>;
    /// Tell Cloud the machine leaves; Cloud revokes `token`.
    fn leave(&self, token: &MachineToken, message: &MachineLeave) -> Result<(), Failure>;
    /// Ask whether Cloud still accepts `token`: no body either way, only the
    /// status (`204`, or `401` as [`Failure::TokenRefused`]).
    fn check(&self, token: &MachineToken) -> Result<(), Failure>;
}

/// [`CloudEndpoint`] over HTTPS, through the same client audit delivery uses
/// (`openmoat-proxy`'s `Poster`: system roots, no link-local or metadata
/// addresses, plain http to this machine only).
pub struct HttpEndpoint {
    api: Endpoint,
    poster: Poster,
}

impl std::fmt::Debug for HttpEndpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpEndpoint")
            .field("api", &self.api)
            .finish_non_exhaustive()
    }
}

impl HttpEndpoint {
    /// The API at `api` (checked by [`super::api`]).
    pub fn new(api: Endpoint) -> anyhow::Result<Self> {
        Ok(Self {
            api,
            poster: Poster::new(&Roots::System, Box::new(SystemResolver))?,
        })
    }

    /// POST `message` to `path`; the body of a `2xx` answer, `None` when it
    /// was not read whole.
    fn exchange<T: Serialize>(
        &self,
        path: &str,
        token: Option<&str>,
        message: &T,
    ) -> Result<Option<Vec<u8>>, Failure> {
        let body = serde_json::to_vec(message)
            .map_err(|e| Failure::Refused(format!("encoding the request: {e}")))?;
        self.post(path, token, &body)
    }

    /// Send CI's merge check result (ADR-153 decision 9) to
    /// [`CHECK_DIFF_PATH`] with the CI's own token, which is no machine's.
    /// Any `2xx` is done (Cloud answers `202`, a duplicate too): the body is
    /// not read.
    pub fn check_diff(&self, token: &str, report: &CheckDiffReport) -> Result<(), Failure> {
        self.exchange(CHECK_DIFF_PATH, Some(token), report)
            .map(|_| ())
    }

    /// Say what became of a team bundle (ADR-155 decision 7). Any `2xx` is
    /// done: the body is not read.
    pub fn team_report(
        &self,
        token: &MachineToken,
        report: &TeamApplyReport,
    ) -> Result<(), Failure> {
        self.exchange(TEAM_REPORTS_PATH, Some(token.as_str()), report)
            .map(|_| ())
    }

    /// POST `body` to `path`, with a token when given.
    fn post(
        &self,
        path: &str,
        token: Option<&str>,
        body: &[u8],
    ) -> Result<Option<Vec<u8>>, Failure> {
        let bearer = token.map(|t| format!("Bearer {t}"));
        let mut headers = vec![
            ("Content-Type", "application/json"),
            ("Accept", "application/json"),
        ];
        let agent = format!("openmoat/{}", env!("CARGO_PKG_VERSION"));
        headers.push(("User-Agent", agent.as_str()));
        if let Some(bearer) = &bearer {
            headers.push(("Authorization", bearer.as_str()));
        }
        let endpoint = super::at(&self.api, path);
        let answer = self
            .poster
            .post(&endpoint, &headers, body, STEP_TIMEOUT)
            .map_err(|e| match e {
                PostError::Address { .. }
                | PostError::PlainOffMachine { .. }
                | PostError::Url(_)
                | PostError::Header(_) => Failure::Refused(e.to_string()),
                other => Failure::Retry(other.to_string()),
            })?;
        if answer.retryable() {
            return Err(Failure::Retry(format!("HTTP {}", answer.status)));
        }
        if token.is_some() && answer.status == 401 {
            return Err(Failure::TokenRefused);
        }
        if !answer.accepted() {
            return Err(Failure::Refused(format!("HTTP {}", answer.status)));
        }
        Ok(answer.body)
    }

    /// POST `message` to `path` and read the answer as `A`.
    fn ask<T: Serialize, A: DeserializeOwned>(
        &self,
        path: &str,
        message: &T,
    ) -> Result<A, Failure> {
        let body = self
            .exchange(path, None, message)?
            .ok_or_else(|| Failure::Retry("the answer's body was not read whole".to_owned()))?;
        read(&body)
    }
}

/// Cloud's answer `bytes` as `A`: version first, then only `A`'s fields.
pub fn read<A: DeserializeOwned>(bytes: &[u8]) -> Result<A, Failure> {
    openmoat_protocol::read_message(bytes)
        .map_err(|e| Failure::Refused(format!("Cloud's answer: {e}")))
}

impl CloudEndpoint for HttpEndpoint {
    fn start(&self, message: &EnrolStart) -> Result<EnrolStarted, Failure> {
        self.ask("/v1/enrol/start", message)
    }

    fn poll(&self, message: &EnrolPoll) -> Result<EnrolPollResult, Failure> {
        self.ask("/v1/enrol/poll", message)
    }

    /// Any `2xx` is done: the body is not read.
    fn leave(&self, token: &MachineToken, message: &MachineLeave) -> Result<(), Failure> {
        self.exchange("/v1/machines/leave", Some(token.as_str()), message)
            .map(|_| ())
    }

    /// Any `2xx` is accepted: the body is not read, and none is sent.
    fn check(&self, token: &MachineToken) -> Result<(), Failure> {
        self.post("/v1/machines/check", Some(token.as_str()), &[])
            .map(|_| ())
    }
}
