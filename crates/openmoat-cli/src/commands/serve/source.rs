//! What the local console's API reads on this machine (ADR-157): the audit
//! log opened read-only for each request, and the machine's state from the
//! readers `openmoat inventory` uses, kept for [`FACTS_TTL_MS`] so a page
//! that asks several endpoints at once does not start the agents'
//! `--version` probes several times.

use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::Result;
use openmoat_api::facts::{AgentFacts, Facts, HeldCall, LockFacts, McpFacts, TeamFacts};
use openmoat_api::model::{HookState, Protection};
use openmoat_api::{Source, SourceError};
use openmoat_audit::{Event, EventId};

use super::super::inventory::collect;
use crate::heartbeat::Loaded;
use crate::home::Home;

/// How long the machine's state is reused.
const FACTS_TTL_MS: i64 = 30_000;

/// This machine, as the API reads it.
pub struct LocalSource {
    home: Home,
    binary: PathBuf,
    cache: Mutex<Option<Facts>>,
}

impl std::fmt::Debug for LocalSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalSource").finish_non_exhaustive()
    }
}

fn error(e: impl std::fmt::Display) -> SourceError {
    SourceError(crate::render::clean_lines(&format!("{e:#}")))
}

impl LocalSource {
    pub fn new(home: Home, binary: PathBuf) -> Self {
        Self {
            home,
            binary,
            cache: Mutex::new(None),
        }
    }

    fn store(&self) -> Result<openmoat_audit::Store, SourceError> {
        self.home.open_audit().map_err(error)
    }

    fn read(&self, now: i64) -> Result<Facts> {
        let inv = collect::collect(&self.home, &self.binary, now, None)?;
        let proxied = |name: &str| inv.mcp_proxied.iter().find(|p| p.server == name);
        let (channel, held) = crate::remote::pending::pending(&self.home);
        let policy = self.home.load_policy();
        Ok(Facts {
            machine_name: inv.machine.name.clone(),
            os: inv.machine.os.to_owned(),
            openmoat_version: inv.openmoat_version.to_owned(),
            read_ms: now,
            agents: inv
                .agents
                .iter()
                .map(|a| AgentFacts {
                    id: a.id.to_owned(),
                    name: a.name.to_owned(),
                    present: a.present,
                    version: a.version.clone(),
                    hook: if !a.hook_installed {
                        HookState::Missing
                    } else if matches!(
                        a.hook_liveness,
                        Some(Loaded::Missing { .. } | Loaded::Unchecked { .. })
                    ) {
                        HookState::NotTrusted
                    } else {
                        HookState::Pinned
                    },
                    protection: Protection::parse(a.protection.tier).unwrap_or(Protection::None),
                    score: a.protection.score,
                })
                .collect(),
            mcp_servers: inv
                .mcp_servers
                .iter()
                .map(|s| McpFacts {
                    agent: s.host.clone(),
                    name: s.name.clone(),
                    pinned: s.pinned,
                    digest: s.digest.clone(),
                    tools: proxied(&s.name).map(|p| p.tools as u64),
                    held: proxied(&s.name).map_or(0, |p| p.held as u64),
                })
                .collect(),
            lock: LockFacts {
                present: inv.lock.present,
                intact: inv.lock.intact,
                drifted: inv.lock.drifted as u64,
            },
            policy_error: policy.as_ref().err().map(|e| format!("{e:#}")),
            policy: policy.ok(),
            team: inv.policy.team.as_ref().map(|t| TeamFacts {
                name: t.name.clone(),
                serial: t.serial,
                signer: t.signer.clone(),
            }),
            held: held
                .into_iter()
                .map(|p| HeldCall {
                    id: p.id,
                    digest: p.digest,
                    host: p.host,
                    session: p.session,
                    tool: p.tool,
                    rules: p.rules,
                    shown: p.shown,
                    cut: p.cut,
                    redacted: p.redacted,
                    created_ms: p.created_ms,
                    expires_ms: p.expires_ms,
                })
                .collect(),
            approval_channel: channel,
            foreign_hooks: inv.foreign_hooks.recorded as u64,
        })
    }
}

impl Source for LocalSource {
    fn now_ms(&self) -> i64 {
        crate::time::now_ms()
    }

    fn facts(&self) -> Result<Facts, SourceError> {
        let now = self.now_ms();
        let mut cache = self
            .cache
            .lock()
            .map_err(|_| SourceError("the state cache is poisoned".to_owned()))?;
        if let Some(facts) = cache.as_ref()
            && now - facts.read_ms < FACTS_TTL_MS
        {
            return Ok(facts.clone());
        }
        let facts = self.read(now).map_err(error)?;
        *cache = Some(facts.clone());
        Ok(facts)
    }

    fn since(&self, since_ms: i64) -> Result<Vec<Event>, SourceError> {
        self.store()?.since(since_ms, None).map_err(error)
    }

    fn before(&self, before: Option<i64>, limit: usize) -> Result<Vec<Event>, SourceError> {
        self.store()?
            .before(before.map(EventId), limit)
            .map_err(error)
    }

    fn after(&self, after: i64, limit: usize) -> Result<Vec<Event>, SourceError> {
        self.store()?
            .after(Some(EventId(after)), limit)
            .map_err(error)
    }
}
