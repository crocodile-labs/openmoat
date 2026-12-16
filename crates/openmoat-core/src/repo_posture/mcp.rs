//! A project's MCP servers, as the hosts' own readers find them in the files
//! each host loads (the caller reads them). An agent starts them when the
//! repository is opened, often before anyone looks.

use super::{MCP_INLINE_SECRET, MCP_REMOTE, MCP_UNPINNED, Posture};
use crate::finding::{Finding, Level};
use crate::{Action, Verdict};

/// One server definition, in the host-neutral form the checks read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct McpServer {
    /// The program and its arguments; empty for a remote server.
    pub command: Vec<String>,
    /// The URL of a remote server.
    pub url: Option<String>,
    /// Every value of its `env` and `headers`.
    pub values: Vec<String>,
}

/// Runners that fetch a package from a registry and start it.
const NPM_RUNNERS: &[&str] = &["npx", "bunx"];
/// Package managers whose `dlx` subcommand does the same.
const DLX_RUNNERS: &[&str] = &["pnpm", "yarn"];
const DLX: &str = "dlx";
/// Python's runners: uv's, and pipx with its subcommand that fetches and starts a package.
const UVX: &str = "uvx";
const PIPX: &str = "pipx";
const PIPX_RUN: &str = "run";

impl Posture<'_> {
    /// The findings of `server`, defined in the file `path`.
    #[must_use]
    pub fn mcp_server(&self, path: &str, server: &McpServer) -> Vec<Finding> {
        let mut findings = Vec::new();
        if unpinned(&server.command) {
            findings.push(Finding::new(
                Level::Review,
                path,
                MCP_UNPINNED,
                "starts an MCP server from a package with no exact version: each start may run \
                 whatever the registry serves that day"
                    .to_owned(),
            ));
        }
        if let Some(url) = &server.url {
            let action = Action::Net { url: url.clone() };
            if self.paths.policy().decide(&action).verdict != Verdict::Allow {
                findings.push(Finding::new(
                    Level::Review,
                    path,
                    MCP_REMOTE,
                    "connects to a remote MCP server on a host the policy does not allow"
                        .to_owned(),
                ));
            }
        }
        if let Some(shape) = server.values.iter().find_map(|v| (self.tokens)(v)) {
            findings.push(Finding::new(
                Level::Deny,
                path,
                MCP_INLINE_SECRET,
                format!(
                    "writes {shape} into an MCP server's env or headers; whoever can read the \
                     repository has it, so revoke it"
                ),
            ));
        }
        findings
    }
}

/// Whether `command` fetches a package by name without an exact version.
fn unpinned(command: &[String]) -> bool {
    let Some((program, words)) = command.split_first() else {
        return false;
    };
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let name = name.strip_suffix(".cmd").unwrap_or(name);
    let args: Vec<&str> = words.iter().map(String::as_str).collect();
    let (args, python) = if NPM_RUNNERS.contains(&name) {
        (&args[..], false)
    } else if DLX_RUNNERS.contains(&name) && args.first() == Some(&DLX) {
        (&args[1..], false)
    } else if name == UVX {
        (&args[..], true)
    } else if name == PIPX && args.first() == Some(&PIPX_RUN) {
        (&args[1..], true)
    } else {
        return false;
    };
    let package = package_of(args);
    package.is_none_or(|p| {
        !if python {
            exact_python(p)
        } else {
            exact_npm(p)
        }
    })
}

/// The package a runner's arguments name: `--package`/`--from`'s value, or
/// the first word that is no option.
fn package_of<'a>(args: &[&'a str]) -> Option<&'a str> {
    let mut words = args.iter();
    while let Some(word) = words.next() {
        for flag in ["--package", "-p", "--from", "--spec"] {
            if *word == flag {
                return words.next().copied();
            }
            if let Some(value) = word.strip_prefix(flag).and_then(|r| r.strip_prefix('=')) {
                return Some(value);
            }
        }
        if !word.starts_with('-') {
            return Some(word);
        }
    }
    None
}

/// `name@1.2.3` (also `@scope/name@1.2.3`): an exact version.
fn exact_npm(spec: &str) -> bool {
    spec.get(1..)
        .and_then(|rest| rest.rsplit_once('@'))
        .is_some_and(|(_, version)| exact_version(version))
}

/// `name==1.2.3` or `name@1.2.3`: an exact version.
fn exact_python(spec: &str) -> bool {
    spec.split_once("==")
        .or_else(|| spec.split_once('@'))
        .is_some_and(|(_, version)| exact_version(version))
}

/// `1.2.3`, with an optional pre-release or build after `-`, `+` or a letter.
fn exact_version(version: &str) -> bool {
    let core = version.split(['-', '+']).next().unwrap_or_default();
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() >= 2
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric()))
        && parts
            .first()
            .is_some_and(|p| p.chars().all(|c| c.is_ascii_digit()))
}
