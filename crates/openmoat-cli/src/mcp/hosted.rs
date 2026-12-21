//! Whether an agent's own MCP configuration holds the entry for the Cloud's
//! Hosted MCP server (ADR-170), read from the agent's user-level MCP files.
//! It makes no network call: the caller gives the server's address, which
//! `openmoat cloud mcp status` asks the Cloud for and the inventory takes
//! from whoever already knows it (ADR-172).

use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};
use openmoat_hosts::Host;

use super::servers::{self, Server};
use crate::home::Home;

/// The name of the entry `openmoat cloud mcp connect` adds.
pub const NAME: &str = "openmoat";

/// An MCP file, its text (`None`: no file) and the servers it defines.
pub type McpFile = (servers::Source, Option<String>, Vec<Server>);

/// One agent's user-level MCP files; `Err` names a file that cannot be read.
pub fn files(home: &Home, host: Host) -> Result<Vec<McpFile>> {
    let mut out = Vec::new();
    for source in servers::sources(home, host, None)?
        .into_iter()
        .filter(|s| s.user)
    {
        let text = match std::fs::read_to_string(&source.path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => bail!("cannot read {}: {e}", source.path.display()),
        };
        let found = match &text {
            Some(text) => servers::parse(&source, text)
                .with_context(|| format!("cannot read {}", source.path.display()))?,
            None => Vec::new(),
        };
        out.push((source, text, found));
    }
    Ok(out)
}

/// Whether two addresses are the same, a trailing `/` aside.
pub fn same(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

/// One agent's entry for the Hosted MCP server at an address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hosted {
    /// The entry in this file reaches the address.
    Connected(PathBuf),
    /// No entry of the agent's reaches it.
    Missing,
    /// OpenMoat cannot tell, and why: it does not read the agent's remote
    /// servers, or one of the agent's MCP files cannot be read.
    Unknown(String),
}

/// `host`'s entry for the Hosted MCP server at `url`.
pub fn state(home: &Home, host: Host, url: &str) -> Hosted {
    let Some(form) = host.spec().mcp.as_ref().and_then(|m| m.remote) else {
        return Hosted::Unknown("OpenMoat does not read its remote servers".to_owned());
    };
    match files(home, host) {
        Err(e) => Hosted::Unknown(format!("{e:#}")),
        Ok(files) => files
            .iter()
            .flat_map(|(_, _, found)| found)
            .find(|s| form.read(&s.entry).is_some_and(|r| same(&r.url, url)))
            .map_or(Hosted::Missing, |s| Hosted::Connected(s.file.clone())),
    }
}
