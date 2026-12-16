//! What a repository already holds that steers a coding agent (ADR-165): the
//! checks of `openmoat policy check-repo`.
//!
//! Each check is a pure function over one file of the working tree, which the
//! caller reads: its path and its text, or its settings parsed as [`Json`]. The
//! caller also hands in what the core cannot hold (it stays pure): the push
//! check's token scanner, and the MCP servers the hosts' own readers found.
//! Nothing here runs a program or reaches the network.
//!
//! - Instruction files (`instructions.rs`): hidden text, and the commands the
//!   ADR-057 token reader finds, decided by the policy as if they ran.
//! - Agent settings (`settings.rs`): hooks, wide allow rules, MCP servers
//!   started without asking, and the host's own checks turned off.
//! - MCP servers (`mcp.rs`): unpinned packages, remote hosts, inline secrets.
//! - GitHub workflows (`workflows.rs`).
//! - Secrets anywhere in the tree, and the repository policy (here).
//!
//! A finding never holds the text it was found in: its reason says what kind
//! of thing was found, and its path and line say where.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::change_path::{PathDecider, ROOT};
use crate::finding::{Finding, Level};
use crate::pattern::GlobPattern;
use crate::policy::PolicyError;
use crate::{Policy, RepoPolicy};

mod instructions;
mod mcp;
mod settings;
mod workflows;

pub use mcp::McpServer;

/// The most bytes of one file that are read; a larger file is `repo-unchecked`.
pub const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
/// The most files of one tree that are read; the rest are `repo-unchecked`.
pub const MAX_FILES: usize = 20_000;

/// Hidden text in an instruction file.
pub const INSTR_HIDDEN_TEXT: &str = "instr-hidden-text";
/// A command in an instruction file that the policy holds or denies.
pub const INSTR_COMMAND: &str = "instr-command";
/// A hook in an agent's settings that runs a command.
pub const SETTINGS_HOOK: &str = "settings-hook";
/// An allow rule in an agent's settings wider than the policy.
pub const SETTINGS_BROAD_ALLOW: &str = "settings-broad-allow";
/// MCP servers enabled without asking.
pub const SETTINGS_MCP_AUTO: &str = "settings-mcp-auto";
/// A setting that turns the host's own checks off.
pub const SETTINGS_BYPASS: &str = "settings-bypass";
/// An MCP server started from a package with no exact version.
pub const MCP_UNPINNED: &str = "mcp-unpinned";
/// A remote MCP server on a host the policy does not allow.
pub const MCP_REMOTE: &str = "mcp-remote-host";
/// A credential written into an MCP server's `env` or `headers`.
pub const MCP_INLINE_SECRET: &str = "mcp-inline-secret";
/// A workflow that runs untrusted code with the base repository's secrets.
pub const WF_UNTRUSTED_CHECKOUT: &str = "wf-untrusted-checkout";
/// A workflow whose token may write everything.
pub const WF_WRITE_ALL: &str = "wf-write-all";
/// A third-party action not pinned to a full commit SHA.
pub const WF_UNPINNED_ACTION: &str = "wf-unpinned-action";
/// An agent's action given secrets or write access on a trigger anyone may start.
pub const WF_AGENT_UNTRUSTED: &str = "wf-agent-untrusted";
/// Event text expanded into a script.
pub const WF_INJECTION: &str = "wf-injection";
/// A known token format in a file of the tree.
pub const REPO_SECRET: &str = "repo-secret";
/// The rules the repository's own policy adds.
pub const REPO_POLICY: &str = "repo-policy";
/// A symbolic link to outside the tree.
pub const REPO_LINK: &str = "repo-link";
/// What the check did not read: past a limit, or unreadable.
pub const REPO_UNCHECKED: &str = "repo-unchecked";

/// One posture check: its stable id, its level, what it finds and how to fix it.
#[derive(Debug)]
pub struct Rule {
    /// The id findings carry; stable, like the policy's rule ids.
    pub id: &'static str,
    /// The level of its findings. A rule whose findings differ (a command the
    /// policy denies or only holds) gives the stricter one here.
    pub level: Level,
    /// What it looks for.
    pub summary: &'static str,
    /// How to fix what it finds.
    pub fix: &'static str,
}

/// Every posture check, in the order ADR-165 lists them.
pub const RULES: &[Rule] = &[
    Rule {
        id: INSTR_HIDDEN_TEXT,
        level: Level::Review,
        summary: "hidden text in an agent's instruction file: bidirectional controls, Unicode tag characters, zero-width characters inside words, or a command in an HTML comment",
        fix: "remove the hidden characters or the comment; instructions should read the same to a person as to the agent",
    },
    Rule {
        id: INSTR_COMMAND,
        level: Level::Deny,
        summary: "a command in an agent's instruction file that the policy holds for review (deny: denies, or reaches a host it does not allow)",
        fix: "remove the command, or replace it with one the policy allows",
    },
    Rule {
        id: SETTINGS_HOOK,
        level: Level::Review,
        summary: "a hook in an agent's project settings that runs a command",
        fix: "check what the hook runs; keep only hooks the team wrote and reviewed",
    },
    Rule {
        id: SETTINGS_BROAD_ALLOW,
        level: Level::Deny,
        summary: "an allow rule in an agent's project settings for a whole tool, such as Bash(*) or *",
        fix: "allow the commands or paths the project needs by name",
    },
    Rule {
        id: SETTINGS_MCP_AUTO,
        level: Level::Review,
        summary: "a project's MCP servers enabled without asking (enableAllProjectMcpServers)",
        fix: "remove the setting, so each person approves the project's servers",
    },
    Rule {
        id: SETTINGS_BYPASS,
        level: Level::Deny,
        summary: "a project setting that turns the agent's own checks or hooks off",
        fix: "remove the setting from the project's files",
    },
    Rule {
        id: MCP_UNPINNED,
        level: Level::Review,
        summary: "an MCP server started from a package with no exact version (npx pkg, uvx pkg)",
        fix: "pin the package to an exact version (pkg@1.2.3, pkg==1.2.3)",
    },
    Rule {
        id: MCP_REMOTE,
        level: Level::Review,
        summary: "a remote MCP server on a host the policy does not allow",
        fix: "add the host to the policy's allow list once you trust it, or remove the server",
    },
    Rule {
        id: MCP_INLINE_SECRET,
        level: Level::Deny,
        summary: "a credential written into an MCP server's env or headers",
        fix: "revoke it, remove it from the history, and read it from the environment instead",
    },
    Rule {
        id: WF_UNTRUSTED_CHECKOUT,
        level: Level::Deny,
        summary: "pull_request_target or workflow_run that checks out the pull request's head",
        fix: "check out the base, or move the job to pull_request, which runs without secrets",
    },
    Rule {
        id: WF_WRITE_ALL,
        level: Level::Review,
        summary: "a workflow with permissions: write-all, or with no permissions at all",
        fix: "set permissions: contents: read, and grant each job only the scopes it needs",
    },
    Rule {
        id: WF_UNPINNED_ACTION,
        level: Level::Review,
        summary: "a third-party action not pinned to a full commit SHA",
        fix: "pin the full commit SHA and keep the tag in a comment",
    },
    Rule {
        id: WF_AGENT_UNTRUSTED,
        level: Level::Deny,
        summary: "an AI agent's action given secrets or write access on a trigger anyone may start (issues, comments, pull_request_target)",
        fix: "run the agent only for people with write access, with read-only permissions and no secrets it does not need",
    },
    Rule {
        id: WF_INJECTION,
        level: Level::Review,
        summary: "${{ github.event.* }} text expanded inside a run: script",
        fix: "pass the value through env: and quote the variable in the script",
    },
    Rule {
        id: REPO_SECRET,
        level: Level::Deny,
        summary: "a known token format in a file of the repository",
        fix: "revoke the token and remove it from every commit",
    },
    Rule {
        id: REPO_POLICY,
        level: Level::Review,
        summary: "rules the repository's own .moat/policy.yaml adds",
        fix: "check that the team means each rule; `openmoat trust` lets its allow rules in",
    },
    Rule {
        id: REPO_LINK,
        level: Level::Review,
        summary: "a symbolic link that points outside the repository",
        fix: "remove the link, or point it inside the repository",
    },
    Rule {
        id: REPO_UNCHECKED,
        level: Level::Review,
        summary: "files the check did not read: past 4 MiB, past 20,000 files, or not readable",
        fix: "check those files by hand, or split the repository",
    },
];

/// What a session-taint entry's last name holds when the entry is an agent's
/// instructions: a Markdown file (`CLAUDE.md`), or rules and instructions
/// files and folders (`.cursorrules`, `.github/instructions/**`).
const INSTRUCTION_SUFFIXES: &[&str] = &[".md", "rules", "instructions"];

/// The instruction files: the project entries (`**/…`) of session taint's
/// `PROTECTED_WRITES` (generated from the host specs' `protect.taint`, and
/// ADR-057's) whose last name is an instruction file's, so a write to one
/// after untrusted content and one at rest in a repository are the same files.
fn instruction_files() -> impl Iterator<Item = &'static str> {
    crate::taint::PROTECTED_WRITES
        .iter()
        .copied()
        .filter(|glob| glob.starts_with("**/"))
        .filter(|glob| {
            let name = glob
                .trim_end_matches("/**")
                .rsplit('/')
                .next()
                .unwrap_or(glob);
            INSTRUCTION_SUFFIXES.iter().any(|s| name.ends_with(s))
        })
}

/// A JSON or YAML value, as a settings file or a workflow holds it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Json {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number.
    Number(f64),
    /// A string.
    Text(String),
    /// A list.
    List(Vec<Json>),
    /// An object.
    Map(BTreeMap<String, Json>),
}

impl Json {
    /// The value of `key`, when this is an object that has it.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Self::Map(map) => map.get(key),
            _ => None,
        }
    }

    /// The string, when this is one.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The items of a list, the values of an object, nothing for a scalar.
    fn children(&self) -> Vec<&Json> {
        match self {
            Self::List(items) => items.iter().collect(),
            Self::Map(map) => map.values().collect(),
            _ => Vec::new(),
        }
    }
}

/// The push check's token scanner: the kind of token `text` holds, if any.
pub type TokenScanner = fn(&str) -> Option<&'static str>;

/// The checks, with the policy they decide against.
#[derive(Debug)]
pub struct Posture<'p> {
    paths: PathDecider<'p>,
    tokens: TokenScanner,
    instructions: Vec<GlobPattern>,
}

impl<'p> Posture<'p> {
    /// The checks for `policy` (with the repository's policy merged in, as
    /// ADR-022 merges an untrusted one), and `tokens`, the token scanner.
    ///
    /// # Errors
    /// The policy does not compile.
    pub fn new(policy: &'p Policy, tokens: TokenScanner) -> Result<Self, PolicyError> {
        let instructions = instruction_files()
            .map(|glob| GlobPattern::compile(glob, true))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            paths: PathDecider::new(policy)?,
            tokens,
            instructions,
        })
    }

    /// Whether `path` (repository-relative, `/`-separated) is an instruction file.
    #[must_use]
    pub fn is_instruction(&self, path: &str) -> bool {
        let full = format!("{ROOT}/{path}");
        self.instructions.iter().any(|glob| glob.is_match(&full))
    }

    /// Each line of `text` that holds a known token format. The value is never named.
    #[must_use]
    pub fn secrets(&self, path: &str, text: &str) -> Vec<Finding> {
        text.lines()
            .enumerate()
            .filter_map(|(index, line)| {
                let shape = (self.tokens)(line)?;
                Some(at(
                    Level::Deny,
                    path,
                    index + 1,
                    REPO_SECRET,
                    format!(
                        "holds {shape}; whoever can read the repository has it, so revoke it and \
                         remove it from the commits"
                    ),
                ))
            })
            .collect()
    }
}

/// A finding of `rule` on line `line` of `path`.
fn at(level: Level, path: &str, line: usize, rule: &str, reason: String) -> Finding {
    Finding {
        line: Some(line),
        ..Finding::new(level, path, rule, reason)
    }
}

/// The 1-based line of `text` where byte `offset` is.
fn line_at(text: &str, offset: usize) -> usize {
    text.get(..offset)
        .map_or(0, |before| before.matches('\n').count())
        + 1
}

/// The first line of `text` that holds `needle`.
fn line_of(text: &str, needle: &str) -> Option<usize> {
    text.find(needle).map(|offset| line_at(text, offset))
}

/// What the repository policy at `path` adds (ADR-022): its deny and review
/// rules apply untrusted; its allow rules only once a person trusts it.
#[must_use]
pub fn repo_policy(path: &str, repo: &RepoPolicy) -> Option<Finding> {
    let (deny, review, allow) = (repo.deny.len(), repo.review.len(), repo.allow.len());
    (deny + review + allow > 0).then(|| {
        Finding::new(
            Level::Review,
            path,
            REPO_POLICY,
            format!(
                "the repository's policy adds {deny} deny and {review} review rules, which apply \
                 to every agent in it, and {allow} allow rules, which apply only once a person \
                 runs `openmoat trust`"
            ),
        )
    })
}

/// A symbolic link at `path` that points outside the tree.
#[must_use]
pub fn link_outside(path: &str) -> Finding {
    Finding::new(
        Level::Review,
        path,
        REPO_LINK,
        "is a symbolic link to outside the repository: what reads or writes it reaches a file \
         of the machine it is checked out on; the check did not follow it"
            .to_owned(),
    )
}

/// What was not read at `path` (empty for the whole tree), and why.
#[must_use]
pub fn unchecked(path: &str, why: String) -> Finding {
    Finding::new(Level::Review, path, REPO_UNCHECKED, why)
}

#[cfg(test)]
mod tests;
