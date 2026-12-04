//! Approvals, the policy, MCP servers, secrets, search and enrolment.

use openmoat_core::{Kind, RuleGroup, rule_id};

use super::{MACHINE_ID, PERSON, View, calls::groups};
use crate::facts::{HeldCall, SourceError};
use crate::model::{
    Approval, ApprovalContext, ApprovalsPage, Approvers, BrokeredSecret, BundleInfo, BundleRef,
    Enrolment, McpPage, McpPin, McpServer, McpServerRef, PinState, Policies, PolicyRule, SearchHit,
    SearchKind, SecretDenials, SecretsPage, ShownText, ToolKind, Verdict,
};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// The approval channel the console counts machines of (ADR-078's first).
const TELEGRAM: &str = "telegram";

/// The most patterns a rule lists, and search hits returned.
const MAX_PATTERNS: usize = 20;
const MAX_HITS: usize = 20;

impl View<'_> {
    pub fn approvals(&self) -> Result<ApprovalsPage, SourceError> {
        let midnight = self.now - self.now.rem_euclid(DAY_MS);
        let answered_today = self
            .source
            .since(midnight)?
            .iter()
            .filter(|e| {
                e.rules
                    .iter()
                    .any(|r| r == rule_id::REMOTE_APPROVED || r == rule_id::REMOTE_DENIED)
            })
            .count() as u64;
        Ok(ApprovalsPage {
            waiting: self.waiting().map(|h| self.approval(h)).collect(),
            answered: Vec::new(),
            answered_today,
            expired: self
                .facts
                .held
                .iter()
                .filter(|h| h.expires_ms <= self.now)
                .count() as u64,
            telegram_machines: u64::from(self.facts.approval_channel.as_deref() == Some(TELEGRAM)),
        })
    }

    fn approval(&self, held: &HeldCall) -> Approval {
        let full = self.api.full_text;
        Approval {
            id: held.id.clone(),
            digest: held.digest.clone(),
            machine: self.machine_name(),
            agent: Self::agent_name(&held.host),
            person: PERSON.to_owned(),
            // The signed request names the tool, not its kind.
            tool_kind: ToolKind(Kind::UnknownTool),
            rules: held.rules.clone(),
            created_at: held.created_ms,
            expires_at: held.expires_ms,
            text: full.then(|| ShownText {
                text: held.shown.clone(),
                cut: held.cut,
                redacted: held.redacted,
            }),
            reason: if full {
                held.rules.first().and_then(|r| self.rule_title(r))
            } else {
                None
            },
            approvers: Approvers {
                required: 1,
                given: Vec::new(),
            },
            context: ApprovalContext {
                call: Some(held.digest.clone()),
                session: Some(self.session_hash(&held.session)),
                session_calls: None,
                os: Some(self.facts.os.clone()),
                openmoat_version: Some(self.facts.openmoat_version.clone()),
                group: None,
                bundle: self.facts.team.as_ref().map(|t| BundleRef {
                    name: t.name.clone(),
                    serial: t.serial,
                }),
                history: None,
            },
        }
    }

    pub fn policies(&self) -> Result<Policies, SourceError> {
        let week = self.source.since(self.now - 7 * DAY_MS)?;
        let hits = |id: &str| {
            week.iter()
                .filter(|e| e.rules.iter().any(|r| r == id))
                .count()
        };
        let rule = |group: &RuleGroup| PolicyRule {
            id: group.id.clone(),
            title: group.title.clone().unwrap_or_else(|| group.id.clone()),
            r#match: patterns(group),
            why: group
                .why
                .clone()
                .or_else(|| group.reason.clone())
                .unwrap_or_default(),
            hits: Some(hits(&group.id) as u64),
            new_in_draft: false,
        };
        let (mut deny, mut review) = (Vec::new(), Vec::new());
        if let Some(policy) = &self.facts.policy {
            for (verdict, group) in groups(policy) {
                match verdict {
                    Verdict::Deny => deny.push(rule(group)),
                    Verdict::Review => review.push(rule(group)),
                    Verdict::Allow | Verdict::Defer => {}
                }
            }
        }
        Ok(Policies {
            bundle: self.facts.team.as_ref().map(|t| BundleInfo {
                name: t.name.clone(),
                serial: t.serial,
                signed_by: t.signer.clone(),
                key_hint: String::new(),
                current: 1,
                machines: 1,
                settings: Vec::new(),
            }),
            draft: None,
            deny,
            review,
        })
    }

    pub fn mcp_servers(&self) -> McpPage {
        let mut items: Vec<McpServer> = Vec::new();
        for server in &self.facts.mcp_servers {
            let id = self.server_hash(&server.name);
            if let Some(known) = items.iter_mut().find(|s| s.server.id == id) {
                known.machines = 1;
                continue;
            }
            items.push(McpServer {
                server: McpServerRef {
                    id,
                    name: self.api.full_text.then(|| server.name.clone()),
                },
                launch: None,
                machines: 1,
                pin: server.digest.as_ref().map(|d| McpPin {
                    definition: d.clone(),
                    tools: server.tools.unwrap_or(0),
                }),
                state: if !server.pinned {
                    PinState::NotPinned
                } else if server.held > 0 {
                    PinState::Changed
                } else {
                    PinState::Matches
                },
                change: None,
                added: None,
                reaches: None,
                team: None,
            });
        }
        McpPage {
            items,
            unknown_servers: None,
        }
    }

    pub fn secrets(&self) -> SecretsPage {
        let items: Vec<BrokeredSecret> = self
            .facts
            .policy
            .iter()
            .flat_map(|p| &p.secrets)
            .map(|s| BrokeredSecret {
                id: s.id.clone(),
                env: s.id.clone(),
                placeholder: s.placeholder(),
                host: s.host.clone(),
                scope: Vec::new(),
                machines: 1,
            })
            .collect();
        SecretsPage {
            machines_using: u64::from(!items.is_empty()),
            items,
            machines: 1,
            denied: SecretDenials {
                placeholder_egress: 0,
                token_egress: 0,
            },
        }
    }

    pub fn search(&self, query: &str) -> Result<Vec<SearchHit>, SourceError> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let mut hits = Vec::new();
        let name = self.machine_name();
        if name.to_lowercase().contains(&q) {
            hits.push(SearchHit {
                kind: SearchKind::Machine,
                title: name,
                detail: self.facts.os.clone(),
                to: format!("machines/{MACHINE_ID}"),
            });
        }
        if let Some(policy) = &self.facts.policy {
            for (verdict, group) in groups(policy) {
                let title = group.title.clone().unwrap_or_default();
                if group.id.to_lowercase().contains(&q) || title.to_lowercase().contains(&q) {
                    hits.push(SearchHit {
                        kind: SearchKind::Rule,
                        title: group.id.clone(),
                        detail: format!("{} · {title}", verdict.as_str()),
                        to: "policies".to_owned(),
                    });
                }
            }
        }
        if q.len() >= 6 && q.bytes().all(|b| b.is_ascii_hexdigit()) {
            let sessions = self.sessions(crate::model::Range::Quarter)?;
            for row in sessions.items.into_iter().filter(|s| s.id.starts_with(&q)) {
                hits.push(SearchHit {
                    kind: SearchKind::Session,
                    title: format!("{}…", &row.id[..12]),
                    detail: row.agent,
                    to: format!("sessions/{}", row.id),
                });
            }
        }
        hits.truncate(MAX_HITS);
        Ok(hits)
    }

    /// A machine is not enrolled from its own console; this says how.
    pub fn enrolment(&self) -> Enrolment {
        Enrolment {
            command: "openmoat cloud enrol <organisation>\nopenmoat doctor --accept".to_owned(),
            waiting_for: None,
            connected: None,
            first: Vec::new(),
        }
    }
}

/// A rule group's patterns as `<list>: <pattern>`, at most [`MAX_PATTERNS`].
fn patterns(group: &RuleGroup) -> Vec<String> {
    Kind::ALL
        .iter()
        .flat_map(|k| {
            group
                .patterns(*k)
                .iter()
                .map(move |p| format!("{}: {p}", k.as_str()))
        })
        .take(MAX_PATTERNS)
        .collect()
}
