//! Which Hosted MCP server `openmoat cloud mcp connect` points the agents at
//! (ADR-170), in this order:
//!
//! 1. [`MCP_ENV`], when set: the person's own choice;
//! 2. else the Cloud the machine is enrolled with (else the one
//!    `OPENMOAT_CLOUD_API` names), asked with no token
//!    (`GET <api>/v1/discovery`, [`openmoat_protocol::discovery`]); its
//!    `null` means it runs none, which is an error, never a guess;
//! 3. [`DEFAULT_MCP`], only when no Cloud is named, or when OpenMoat's own
//!    Cloud cannot be asked. A self-hosted Cloud that cannot be asked is an
//!    error naming [`MCP_ENV`]: its address is never guessed.
//!
//! Every address is an https origin (no path, query or user), checked before
//! anything is written.
//!
//! The Cloud sink reads the same document ([`fetch`]) for the newest message
//! version its Cloud reads (ADR-173, `delivery/refresh.rs`).

use std::time::Duration;

use anyhow::{Result, bail};
use openmoat_protocol::discovery::Discovery;
use openmoat_proxy::{Endpoint, Poster, Roots, Scheme, SystemResolver};
/// OpenMoat's own Hosted MCP server.
pub const DEFAULT_MCP: &str = "https://mcp.openmoat.dev";

/// The environment variable naming another Hosted MCP server.
pub const MCP_ENV: &str = "OPENMOAT_CLOUD_MCP";

/// Each step of the discovery request gets this long, as Cloud's other
/// requests (`endpoint.rs`).
const STEP_TIMEOUT: Duration = Duration::from_secs(15);

/// Where the address in use came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Override,
    Cloud,
    Default,
}

impl Source {
    /// How a person reads it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Override => MCP_ENV,
            Self::Cloud => "your Cloud",
            Self::Default => "default",
        }
    }
}

/// What asking a Cloud found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// The address it named.
    Mcp(String),
    /// It runs no Hosted MCP server.
    None,
    /// It could not be asked, or its answer did not read.
    Failed(String),
}

/// `url` as an https origin (`https://host[:port]`, no trailing `/`), or why not.
pub fn origin(url: &str) -> Result<String> {
    let trimmed = url.trim().trim_end_matches('/');
    let why = match Endpoint::parse(trimmed) {
        Err(e) => e.to_string(),
        Ok(endpoint) if endpoint.scheme != Scheme::Https => "https only".to_owned(),
        // `Endpoint::parse` refuses user information; a query is part of the path.
        Ok(endpoint) if endpoint.path != "/" => {
            "an origin only, without a path, query or user".to_owned()
        }
        Ok(_) => return Ok(trimmed.to_owned()),
    };
    bail!("`{url}`: {why}; a Hosted MCP address looks like {DEFAULT_MCP}")
}

/// The address to use: [`MCP_ENV`]'s value `env`, else what `ask` learns from
/// the Cloud at `api`, else [`DEFAULT_MCP`] as the module says.
pub fn choose(
    env: Option<&str>,
    api: Option<&str>,
    ask: impl FnOnce(&str) -> Asked,
) -> Result<(String, Source)> {
    if let Some(env) = env.map(str::trim).filter(|v| !v.is_empty()) {
        return Ok((origin(env)?, Source::Override));
    }
    let Some(api) = api else {
        return Ok((DEFAULT_MCP.to_owned(), Source::Default));
    };
    match ask(api) {
        Asked::Mcp(url) => match origin(&url) {
            Ok(url) => Ok((url, Source::Cloud)),
            Err(e) => bail!(
                "the Cloud at {api} named a Hosted MCP address OpenMoat does not use ({e:#}); set {MCP_ENV}=https://… to the right one"
            ),
        },
        Asked::None => bail!(
            "the Cloud at {api} runs no Hosted MCP server; nothing was changed. Set {MCP_ENV}=https://… to use another one"
        ),
        Asked::Failed(_) if api.trim_end_matches('/') == super::DEFAULT_API => {
            Ok((DEFAULT_MCP.to_owned(), Source::Default))
        }
        Asked::Failed(why) => bail!(
            "cannot ask the Cloud at {api} where its Hosted MCP server is ({why}); nothing was \
             changed. Set {MCP_ENV}=https://… to its address (your Cloud's admin has it)"
        ),
    }
}

/// `GET <api>/v1/discovery`, with no token, through the client audit delivery uses.
pub fn ask(api: &str) -> Asked {
    match super::api(api)
        .map_err(|e| format!("{e:#}"))
        .and_then(|api| fetch(&api))
    {
        Err(why) => Asked::Failed(why),
        Ok(found) => found.mcp.map_or(Asked::None, Asked::Mcp),
    }
}

/// The discovery document of the Cloud at `api` (`GET <api>/v1/discovery`),
/// asked with no token and no cookie, or why it could not be read. The Cloud
/// sink asks it too, for the newest version Cloud reads (ADR-173).
pub fn fetch(api: &Endpoint) -> Result<Discovery, String> {
    let poster =
        Poster::new(&Roots::System, Box::new(SystemResolver)).map_err(|e| e.to_string())?;
    let agent = format!("openmoat/{}", env!("CARGO_PKG_VERSION"));
    let headers = [
        ("Accept", "application/json"),
        ("User-Agent", agent.as_str()),
    ];
    let answer = poster
        .get(&super::at(api, "/v1/discovery"), &headers, STEP_TIMEOUT)
        .map_err(|e| e.to_string())?;
    if !answer.accepted() {
        return Err(format!("HTTP {}", answer.status));
    }
    match answer.body.as_deref().map(Discovery::read) {
        Some(Ok(found)) => Ok(found),
        Some(Err(e)) => Err(format!("its answer: {e}")),
        None => Err("the answer's body was not read whole".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::{Asked, DEFAULT_MCP, Source, choose, origin};

    const SELF_HOSTED: &str = "https://openmoat.acme.internal/api";

    #[test]
    fn only_an_https_origin_is_a_hosted_mcp_address() {
        assert_eq!(
            origin("https://mcp.acme.example/").unwrap(),
            "https://mcp.acme.example"
        );
        assert_eq!(
            origin("https://mcp.acme.example:8443").unwrap(),
            "https://mcp.acme.example:8443"
        );
        for bad in [
            "http://mcp.acme.example",
            "http://127.0.0.1:9",
            "https://mcp.acme.example/mcp",
            "https://mcp.acme.example?x=1",
            "https://user@mcp.acme.example",
            "mcp.acme.example",
            "https://mcp.acme .example",
        ] {
            assert!(origin(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_override_wins_then_the_cloud_then_the_default_only_for_openmoats_own() {
        let never = |_: &str| -> Asked { panic!("asked") };
        let named = choose(Some("https://mcp.mine.example"), Some(SELF_HOSTED), never).unwrap();
        assert_eq!(
            named,
            ("https://mcp.mine.example".to_owned(), Source::Override)
        );
        assert!(choose(Some("http://mcp.mine.example"), None, never).is_err());
        assert_eq!(choose(Some(" "), None, never).unwrap().1, Source::Default);

        let cloud = choose(None, Some(SELF_HOSTED), |api| {
            assert_eq!(api, SELF_HOSTED);
            Asked::Mcp("https://mcp.acme.internal/".to_owned())
        });
        assert_eq!(
            cloud.unwrap(),
            ("https://mcp.acme.internal".to_owned(), Source::Cloud)
        );
        let path = choose(None, Some(SELF_HOSTED), |_| {
            Asked::Mcp("https://x.example/mcp".into())
        });
        assert!(path.is_err());

        let none = choose(None, Some(SELF_HOSTED), |_| Asked::None).unwrap_err();
        assert!(
            format!("{none:#}").contains("OPENMOAT_CLOUD_MCP"),
            "{none:#}"
        );
        let unreachable = choose(None, Some(SELF_HOSTED), |_| Asked::Failed("down".into()));
        let unreachable = format!("{:#}", unreachable.unwrap_err());
        assert!(unreachable.contains("OPENMOAT_CLOUD_MCP") && unreachable.contains("down"));

        let own = choose(None, Some("https://api.openmoat.dev/"), |_| {
            Asked::Failed("down".into())
        });
        assert_eq!(own.unwrap(), (DEFAULT_MCP.to_owned(), Source::Default));
        assert_eq!(choose(None, None, never).unwrap().1, Source::Default);
    }
}
