//! The shell's badges, the Inbox and Findings.

use openmoat_audit::Event;
use openmoat_core::{Action, rule_id};

use super::{PERSON, View};
use crate::facts::SourceError;
use crate::model::{
    AgentOn, BundleRef, FindingCounts, FindingType, FindingsPage, FirstMachine, Inbox, InboxAgent,
    InboxCall, InboxItem, InboxPriority, InboxWhat, McpServerRef, Protection, SetupState, Severity,
    ShellInfo, Verdict, Week,
};
use crate::route::FindingView;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// How far back Findings looks.
const FINDINGS_DAYS: i64 = 30;

/// The most findings listed.
const MAX_FINDINGS: usize = 200;

impl View<'_> {
    pub fn shell(&self) -> Result<ShellInfo, SourceError> {
        Ok(ShellInfo {
            enrol_command: None,
            approvals_waiting: self.waiting().count() as u64,
            inbox: self.inbox_items().len() as u64,
        })
    }

    /// Held calls whose time has not run out.
    pub(super) fn waiting(&self) -> impl Iterator<Item = &crate::facts::HeldCall> {
        self.facts
            .held
            .iter()
            .filter(move |h| h.expires_ms > self.now)
    }

    fn inbox_items(&self) -> Vec<InboxItem> {
        let machine = self.machine_name();
        let mut items = Vec::new();
        let calls: Vec<InboxCall> = self
            .waiting()
            .map(|h| InboxCall {
                id: h.id.clone(),
                digest: h.digest.clone(),
                rule: h.rules.first().cloned().unwrap_or_default(),
                machine: machine.clone(),
                agent: Self::agent_name(&h.host),
                person: PERSON.to_owned(),
                call: h.digest.clone(),
                expires_at: h.expires_ms,
            })
            .collect();
        if !calls.is_empty() {
            items.push(item(
                "approvals",
                InboxPriority::P1,
                InboxWhat::Approvals { calls },
            ));
        }
        if self.facts.lock.drifted > 0 {
            items.push(item(
                "drift",
                InboxPriority::P1,
                InboxWhat::Drift {
                    machines: vec![machine.clone()],
                },
            ));
        }
        let unprotected: Vec<AgentOn> = self
            .facts
            .agents
            .iter()
            .filter(|a| a.present && a.protection == Protection::None)
            .map(|a| AgentOn {
                agent: a.name.clone(),
                machine: machine.clone(),
            })
            .collect();
        if !unprotected.is_empty() {
            items.push(item(
                "unprotected",
                InboxPriority::P2,
                InboxWhat::Unprotected {
                    agents: unprotected,
                },
            ));
        }
        for server in self.facts.mcp_servers.iter().filter(|s| !s.pinned) {
            let id = self.server_hash(&server.name);
            items.push(item(
                &format!("mcp-new-{id}"),
                InboxPriority::P2,
                InboxWhat::McpNew {
                    server: McpServerRef {
                        id,
                        name: self.api.full_text.then(|| server.name.clone()),
                    },
                    person: PERSON.to_owned(),
                    machine: machine.clone(),
                    agent: Self::agent_name(&server.agent),
                    tools: server.tools.unwrap_or(0),
                },
            ));
        }
        items
    }

    pub fn inbox(&self) -> Result<Inbox, SourceError> {
        let monday = monday(self.now);
        let week = self.source.since(monday)?;
        let stopped = week
            .iter()
            .filter(|e| matches!(Verdict::of(e.verdict), Verdict::Deny | Verdict::Review))
            .count() as u64;
        let answered = week.iter().filter(|e| answered(e)).count() as u64;
        let first = self.source.after(0, 1)?.into_iter().next();
        let name = self.machine_name();
        Ok(Inbox {
            workspace: "personal".to_owned(),
            setup: SetupState {
                machines: 1,
                installed_on: Some(name.clone()),
                first_machine: first.as_ref().map(|e| FirstMachine {
                    name: name.clone(),
                    at: e.ts_ms,
                }),
                first_decision_at: first.as_ref().map(|e| e.ts_ms),
                joined: None,
                slack_connected: false,
            },
            items: self.inbox_items(),
            week: Week {
                from: monday,
                stopped,
                answered,
                median_answer_ms: None,
                in_policy: u64::from(self.facts.policy.is_some()),
                machines: 1,
            },
            bundle: self.facts.team.as_ref().map(|t| BundleRef {
                name: t.name.clone(),
                serial: t.serial,
            }),
            agents: self
                .facts
                .agents
                .iter()
                .filter(|a| a.present)
                .map(|a| InboxAgent {
                    name: a.name.clone(),
                    machine: name.clone(),
                    protection: a.protection,
                })
                .collect(),
        })
    }

    pub fn findings(
        &self,
        which: FindingView,
        kind: Option<FindingType>,
    ) -> Result<FindingsPage, SourceError> {
        let events = self.source.since(self.now - FINDINGS_DAYS * DAY_MS)?;
        let last_event_at = events.last().map(|e| e.ts_ms);
        let mut all: Vec<_> = events
            .iter()
            .rev()
            .filter(|e| matches!(Verdict::of(e.verdict), Verdict::Deny | Verdict::Review))
            .map(|e| self.finding(e))
            .collect();
        let total = all.len() as u64;
        // The local console marks nothing: every finding is open.
        if which == FindingView::Reviewed {
            all.clear();
        }
        all.retain(|f| kind.is_none_or(|k| f.kind == k));
        all.truncate(MAX_FINDINGS);
        Ok(FindingsPage {
            items: all,
            counts: FindingCounts {
                needs_review: total,
                reviewed: 0,
                all: total,
            },
            last_event_at,
        })
    }

    fn finding(&self, event: &Event) -> crate::model::Finding {
        let decision = self.decision(event);
        let rule = event.rules.first().map_or("", String::as_str);
        crate::model::Finding {
            id: decision.id.clone(),
            severity: if decision.verdict == Verdict::Deny {
                Severity::High
            } else {
                Severity::Medium
            },
            title: decision.why.clone().unwrap_or_else(|| rule.to_owned()),
            kind: finding_type(rule, event.action.as_ref()),
            decision,
            status: "open".to_owned(),
        }
    }
}

fn item(id: &str, priority: InboxPriority, what: InboxWhat) -> InboxItem {
    InboxItem {
        id: id.to_owned(),
        priority,
        mine: true,
        what,
    }
}

/// Whether `event` records a remote answer (ADR-078).
fn answered(event: &Event) -> bool {
    event
        .rules
        .iter()
        .any(|r| r == rule_id::REMOTE_APPROVED || r == rule_id::REMOTE_DENIED)
}

/// The start of the week `now_ms` is in: Monday 00:00 UTC.
pub(super) fn monday(now_ms: i64) -> i64 {
    let day = now_ms.div_euclid(DAY_MS);
    // 1970-01-01 was a Thursday: day 0 is 3 days after a Monday.
    let since_monday = (day + 3).rem_euclid(7);
    (day - since_monday) * DAY_MS
}

/// The family of the rule that decided a call, by the core's rule ids;
/// a policy's own group by what the call touched.
fn finding_type(rule: &str, action: Option<&Action>) -> FindingType {
    let injected = [
        rule_id::INJECTED_INPUT,
        rule_id::LETHAL_TRIFECTA,
        rule_id::SESSION_TAINT,
        rule_id::MCP_SERVER_TEXT,
    ];
    let integrity = [
        rule_id::KERNEL_INTEGRITY,
        rule_id::SETTINGS_DRIFT,
        rule_id::FOREIGN_HOOK,
        rule_id::CONFIG_CHANGE,
        rule_id::PROJECT_SETTINGS,
        rule_id::CANARY,
        rule_id::PROTECTION_REQUIRED,
    ];
    if injected.contains(&rule) {
        FindingType::InjectedInput
    } else if rule.starts_with("mcp-") {
        FindingType::Mcp
    } else if rule == rule_id::LOCKFILE_INSTALL || rule.starts_with("diff-") {
        FindingType::SupplyChain
    } else if integrity.contains(&rule) {
        FindingType::Integrity
    } else if rule == rule_id::PUSH_SECRET
        || action.is_some_and(|a| {
            matches!(
                a.kind(),
                openmoat_core::Kind::FsRead | openmoat_core::Kind::EnvRead
            )
        })
    {
        FindingType::Secrets
    } else if action.is_some_and(|a| a.kind() == openmoat_core::Kind::Mcp) {
        FindingType::Mcp
    } else {
        FindingType::Integrity
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_week_starts_on_monday_utc() {
        // 1970-01-01 was a Thursday; 1970-01-05 a Monday.
        let first_monday = 4 * DAY_MS;
        assert_eq!(monday(first_monday + 5 * 60 * 60 * 1000), first_monday);
        assert_eq!(monday(first_monday + 7 * DAY_MS - 1), first_monday);
        assert_eq!(monday(first_monday), first_monday);
        assert_eq!(monday(first_monday - 1), first_monday - 7 * DAY_MS);
        assert_eq!(monday(0), -3 * DAY_MS);
    }
}
