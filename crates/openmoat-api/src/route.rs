//! What a request asks for: one of the console's files, or one API
//! endpoint with its parameters read and checked. An unknown path is 404,
//! and a parameter an endpoint does not take, a value out of its range, or
//! a token in the address is 400, before anything is read.

use crate::error::ApiError;
use crate::http::{Request, Response};
use crate::model::{FindingType, Protection, Range, Verdict};

/// Where the API is.
pub const API: &str = "/api/v1/";

/// The most decisions one page lists.
pub const MAX_LIMIT: usize = 200;

/// The longest search text.
const MAX_SEARCH: usize = 200;

/// What a request asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// A file of the console, by its path (`index.html` for the console's
    /// own addresses: `/`, `/sessions/…`).
    Asset(String),
    /// An API endpoint; needs the token.
    Api(Endpoint),
}

/// Which findings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingView {
    NeedsReview,
    Reviewed,
    All,
}

/// Which tools a decision list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolFilter {
    All,
    Shell,
    File,
    Fetch,
    Mcp,
}

/// Which decisions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionFilter {
    /// Empty: every verdict.
    pub verdicts: Vec<Verdict>,
    pub tools: ToolFilter,
}

/// One endpoint of the API, with its parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Endpoint {
    Shell,
    Inbox,
    Findings {
        view: FindingView,
        kind: Option<FindingType>,
    },
    Analytics(Range),
    Usage(Range),
    Machines {
        search: String,
        protection: Option<Protection>,
    },
    Machine(String),
    Fleet,
    Inventory,
    Sessions(Range),
    /// A session by its keyed hash.
    Session(String),
    Decisions {
        filter: DecisionFilter,
        /// The event id the page starts below; the newest when `None`.
        cursor: Option<i64>,
        limit: usize,
    },
    /// Decisions newer than an event, oldest first: what live activity polls.
    DecisionsAfter {
        filter: DecisionFilter,
        after: i64,
    },
    LiveSummary,
    Approvals,
    Policies,
    McpServers,
    PromptChecks,
    Secrets,
    Search(String),
    Enrolment,
}

/// The route of `req`.
pub fn route(req: &Request) -> Result<Route, Response> {
    if let Some(rest) = req.path.strip_prefix(API) {
        if req.param("token").is_some() {
            return Err(bad(
                "the token goes in the Authorization header, never in the address",
            ));
        }
        return endpoint(rest, req).map(Route::Api);
    }
    if req.path == "/api" || req.path.starts_with("/api/") {
        return Err(Response::error(ApiError::NotFound, "no such endpoint"));
    }
    asset(&req.path).map(Route::Asset)
}

/// The console file `path` names: a file with an extension by its path,
/// any other address the console's page (it routes in the browser).
fn asset(path: &str) -> Result<String, Response> {
    let rest = path.trim_start_matches('/');
    let last = rest.rsplit('/').next().unwrap_or_default();
    if !last.contains('.') {
        return Ok("index.html".to_owned());
    }
    let plain = rest.split('/').all(|part| {
        !part.is_empty()
            && !part.starts_with('.')
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    });
    if plain {
        Ok(rest.to_owned())
    } else {
        Err(Response::error(ApiError::NotFound, "no such file"))
    }
}

fn bad(message: &str) -> Response {
    Response::error(ApiError::BadRequest, message)
}

/// 400 unless every parameter of `req` is one of `allowed`.
fn only(req: &Request, allowed: &[&str]) -> Result<(), Response> {
    match req
        .query
        .iter()
        .find(|(name, _)| !allowed.contains(&name.as_str()))
    {
        Some(_) => Err(bad("this endpoint takes no such parameter")),
        None => Ok(()),
    }
}

fn endpoint(rest: &str, req: &Request) -> Result<Endpoint, Response> {
    let (name, id) = match rest.split_once('/') {
        Some((name, id)) => (name, Some(id)),
        None => (rest, None),
    };
    let allowed: &[&str] = match (name, id) {
        ("findings", None) => &["view", "type"],
        ("analytics" | "usage" | "sessions", None) => &["range"],
        ("machines", None) => &["search", "protection"],
        ("decisions", None) => &["verdicts", "tools", "cursor", "limit", "after"],
        ("search", None) => &["q"],
        _ => &[],
    };
    only(req, allowed)?;
    Ok(match (name, id) {
        ("shell", None) => Endpoint::Shell,
        ("inbox", None) => Endpoint::Inbox,
        ("findings", None) => findings(req)?,
        ("analytics", None) => Endpoint::Analytics(range(req)?),
        ("usage", None) => Endpoint::Usage(range(req)?),
        ("machines", None) => Endpoint::Machines {
            search: text(req, "search")?,
            protection: match req.param("protection") {
                None | Some("all") => None,
                Some(p) => Some(Protection::parse(p).ok_or_else(|| bad("no such protection"))?),
            },
        },
        ("machines", Some(id)) if plain_id(id) => Endpoint::Machine(id.to_owned()),
        ("fleet", None) => Endpoint::Fleet,
        ("inventory", None) => Endpoint::Inventory,
        ("sessions", None) => Endpoint::Sessions(range(req)?),
        ("sessions", Some(id)) if hash(id) => Endpoint::Session(id.to_owned()),
        ("decisions", None) => decisions(req)?,
        ("live-summary", None) => Endpoint::LiveSummary,
        ("approvals", None) => Endpoint::Approvals,
        ("policies", None) => Endpoint::Policies,
        ("mcp-servers", None) => Endpoint::McpServers,
        ("prompt-checks", None) => Endpoint::PromptChecks,
        ("secrets", None) => Endpoint::Secrets,
        ("search", None) => Endpoint::Search(text(req, "q")?),
        ("enrolment", None) => Endpoint::Enrolment,
        _ => return Err(Response::error(ApiError::NotFound, "no such endpoint")),
    })
}

/// A machine id: up to 64 lowercase letters, digits and `-`.
fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A keyed hash: 64 lowercase hex digits.
fn hash(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn text(req: &Request, name: &str) -> Result<String, Response> {
    let value = req.param(name).unwrap_or_default();
    if value.chars().count() > MAX_SEARCH {
        return Err(bad("the text is too long"));
    }
    Ok(value.to_owned())
}

fn range(req: &Request) -> Result<Range, Response> {
    match req.param("range") {
        None => Ok(Range::Week),
        Some(r) => Range::parse(r).ok_or_else(|| bad("range is 24h, 7d, 30d or 90d")),
    }
}

fn findings(req: &Request) -> Result<Endpoint, Response> {
    let view = match req.param("view") {
        None | Some("needs-review") => FindingView::NeedsReview,
        Some("reviewed") => FindingView::Reviewed,
        Some("all") => FindingView::All,
        Some(_) => return Err(bad("view is needs-review, reviewed or all")),
    };
    let kind = match req.param("type") {
        None | Some("all") => None,
        Some(t) => Some(FindingType::parse(t).ok_or_else(|| bad("no such finding type"))?),
    };
    Ok(Endpoint::Findings { view, kind })
}

/// A non-negative event id.
fn event_id(text: &str) -> Result<i64, Response> {
    text.parse::<i64>()
        .ok()
        .filter(|n| *n >= 0)
        .ok_or_else(|| bad("an event id is a number"))
}

fn decisions(req: &Request) -> Result<Endpoint, Response> {
    let mut verdicts = Vec::new();
    for v in req
        .param("verdicts")
        .unwrap_or_default()
        .split(',')
        .filter(|v| !v.is_empty())
    {
        let v = Verdict::parse(v).ok_or_else(|| bad("no such verdict"))?;
        if !verdicts.contains(&v) {
            verdicts.push(v);
        }
    }
    let tools = match req.param("tools") {
        None | Some("all") => ToolFilter::All,
        Some("shell") => ToolFilter::Shell,
        Some("file") => ToolFilter::File,
        Some("fetch") => ToolFilter::Fetch,
        Some("mcp") => ToolFilter::Mcp,
        Some(_) => return Err(bad("tools is all, shell, file, fetch or mcp")),
    };
    let filter = DecisionFilter { verdicts, tools };
    if let Some(after) = req.param("after") {
        if req.param("cursor").is_some() || req.param("limit").is_some() {
            return Err(bad("after is given alone"));
        }
        return Ok(Endpoint::DecisionsAfter {
            filter,
            after: event_id(after)?,
        });
    }
    let cursor = req.param("cursor").map(event_id).transpose()?;
    let limit = match req.param("limit") {
        None => 50,
        Some(n) => n
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=MAX_LIMIT).contains(n))
            .ok_or_else(|| bad("limit is a number from 1 to 200"))?,
    };
    Ok(Endpoint::Decisions {
        filter,
        cursor,
        limit,
    })
}
