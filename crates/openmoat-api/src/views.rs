//! Each endpoint's answer, built from a [`Source`] for one request. Every
//! builder reads; none writes, and none is handed anything that could.

mod activity;
mod calls;
mod control;
mod home;
mod machine;

#[cfg(test)]
pub(crate) mod tests;

use openmoat_protocol::OrgKey;

use crate::error::ApiError;
use crate::facts::{Facts, Source, SourceError};
use crate::http::Response;
use crate::route::Endpoint;

pub use calls::groups;

/// The person a machine's console names: one machine, one person.
const PERSON: &str = "You";

/// What the machine is called when no delivery configuration names it.
const THIS_MACHINE: &str = "This machine";

/// The id of the one machine.
pub const MACHINE_ID: &str = "local";

/// The API of one `openmoat serve` run.
pub struct Api {
    /// The key the run's keyed hashes are made under: random per run, so a
    /// hash means nothing outside it, and the same call within a run groups.
    key: OrgKey,
    /// Whether the person ran `openmoat serve --full-text`.
    full_text: bool,
}

impl std::fmt::Debug for Api {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Api")
            .field("full_text", &self.full_text)
            .finish_non_exhaustive()
    }
}

/// One request's view of the machine.
#[expect(
    missing_debug_implementations,
    reason = "holds the source, which need not be Debug"
)]
pub struct View<'a> {
    api: &'a Api,
    source: &'a dyn Source,
    facts: Facts,
    now: i64,
}

impl Api {
    /// The API of a run whose hashes are keyed by `key`, with the call text
    /// shown only when `full_text`.
    #[must_use]
    pub fn new(key: OrgKey, full_text: bool) -> Self {
        Self { key, full_text }
    }

    /// The answer to `endpoint`, read from `source`.
    pub fn answer(&self, endpoint: &Endpoint, source: &dyn Source) -> Response {
        match self.value(endpoint, source) {
            Ok(Some(value)) => Response::new(200, "application/json", value),
            Ok(None) => Response::error(ApiError::NotFound, "nothing by that id"),
            Err(error) => Response::error(ApiError::Server, &error.to_string()),
        }
    }

    /// The JSON of `endpoint`; `None` for an id that names nothing.
    pub fn value(
        &self,
        endpoint: &Endpoint,
        source: &dyn Source,
    ) -> Result<Option<Vec<u8>>, SourceError> {
        let view = View {
            api: self,
            source,
            facts: source.facts()?,
            now: source.now_ms(),
        };
        let json = |v: &dyn erased::Json| v.to_json();
        Ok(Some(match endpoint {
            Endpoint::Shell => json(&view.shell()?),
            Endpoint::Inbox => json(&view.inbox()?),
            Endpoint::Findings { view: which, kind } => json(&view.findings(*which, *kind)?),
            Endpoint::Analytics(range) => json(&view.analytics(*range)?),
            Endpoint::Usage(range) => json(&view.usage(*range)),
            Endpoint::Machines { search, protection } => json(&view.machines(search, *protection)?),
            Endpoint::Machine(id) => match view.machine_detail(id)? {
                Some(detail) => json(&detail),
                None => return Ok(None),
            },
            Endpoint::Fleet => json(&view.fleet()),
            Endpoint::Inventory => json(&view.inventory()),
            Endpoint::Sessions(range) => json(&view.sessions(*range)?),
            Endpoint::Session(id) => match view.session(id)? {
                Some(detail) => json(&detail),
                None => return Ok(None),
            },
            Endpoint::Decisions {
                filter,
                cursor,
                limit,
            } => json(&view.decisions(filter, *cursor, *limit)?),
            Endpoint::DecisionsAfter { filter, after } => {
                json(&view.decisions_after(filter, *after)?)
            }
            Endpoint::LiveSummary => json(&view.live_summary()?),
            Endpoint::Approvals => json(&view.approvals()?),
            Endpoint::Policies => json(&view.policies()?),
            Endpoint::McpServers => json(&view.mcp_servers()),
            Endpoint::PromptChecks => json(&crate::model::PromptCheckStatus {
                status: "planned".to_owned(),
            }),
            Endpoint::Secrets => json(&view.secrets()),
            Endpoint::Search(q) => json(&view.search(q)?),
            Endpoint::Enrolment => json(&view.enrolment()),
        }))
    }
}

impl View<'_> {
    /// The machine's name as the console shows it.
    fn machine_name(&self) -> String {
        self.facts
            .machine_name
            .clone()
            .unwrap_or_else(|| THIS_MACHINE.to_owned())
    }
}

/// Serialising any model type without naming it.
mod erased {
    pub trait Json {
        fn to_json(&self) -> Vec<u8>;
    }

    impl<T: serde::Serialize> Json for T {
        fn to_json(&self) -> Vec<u8> {
            // The model holds only strings, numbers and maps with string
            // keys, which always encode.
            serde_json::to_vec(self).unwrap_or_default()
        }
    }
}
