//! This machine, its fleet issues and its agents' inventory, from the
//! inventory `openmoat inventory` reads.

use super::{MACHINE_ID, PERSON, View};
use crate::facts::SourceError;
use crate::model::{
    FleetHealth, FleetIssue, FleetIssueKind, HookState, InventoryCounts, InventoryPage,
    InventoryRow, IssueTarget, Machine, MachineAgent, MachineCounts, MachineDetail, MachineStatus,
    MachinesPage, McpCount, Protection, TeamRef, TokenHint,
};

impl View<'_> {
    /// The weakest protection of the agents on this machine.
    fn weakest(&self) -> Protection {
        let present = || self.facts.agents.iter().filter(|a| a.present);
        let rank = |p: Protection| Protection::ALL.iter().position(|q| *q == p).unwrap_or(0);
        present()
            .map(|a| a.protection)
            .max_by_key(|p| rank(*p))
            .unwrap_or(Protection::None)
    }

    fn machine(&self) -> Result<Machine, SourceError> {
        let last = self.source.before(None, 1)?.into_iter().next();
        Ok(Machine {
            id: MACHINE_ID.to_owned(),
            name: self.machine_name(),
            person: PERSON.to_owned(),
            os: self.facts.os.clone(),
            agents: self
                .facts
                .agents
                .iter()
                .filter(|a| a.present)
                .map(|a| MachineAgent {
                    name: a.name.clone(),
                    unattended: false,
                })
                .collect(),
            protection: self.weakest(),
            team: self.facts.team.as_ref().map(|t| TeamRef {
                name: t.name.clone(),
                serial: t.serial,
                behind: 0,
            }),
            version: self.facts.openmoat_version.clone(),
            last_report_at: last.map_or(self.facts.read_ms, |e| e.ts_ms),
            status: if self.facts.lock.drifted > 0 {
                MachineStatus::LockDrift
            } else {
                MachineStatus::Reporting
            },
            full_text: self.api.full_text,
        })
    }

    pub fn machines(
        &self,
        search: &str,
        protection: Option<Protection>,
    ) -> Result<MachinesPage, SourceError> {
        let machine = self.machine()?;
        let counts = MachineCounts {
            total: 1,
            reporting: 1,
            silent: 0,
            off_policy: u64::from(self.facts.policy.is_none()),
            revoked: 0,
        };
        let shown = machine.name.to_lowercase().contains(&search.to_lowercase())
            && protection.is_none_or(|p| p == machine.protection);
        Ok(MachinesPage {
            items: if shown { vec![machine] } else { Vec::new() },
            counts,
        })
    }

    /// This machine's detail; `None` for any other id.
    pub fn machine_detail(&self, id: &str) -> Result<Option<MachineDetail>, SourceError> {
        if id != MACHINE_ID {
            return Ok(None);
        }
        let machine = self.machine()?;
        let last = self.source.before(None, 1)?.into_iter().next();
        Ok(Some(MachineDetail {
            machine,
            last_event_at: last.map(|e| e.ts_ms),
            last_inventory_at: Some(self.facts.read_ms),
            token: TokenHint {
                hint: String::new(),
                valid: true,
            },
        }))
    }

    pub fn fleet(&self) -> FleetHealth {
        let machine = self.machine_name();
        let target = |agent: Option<&str>| IssueTarget {
            machine: machine.clone(),
            agent: agent.map(str::to_owned),
        };
        let mut issues = Vec::new();
        let present = || self.facts.agents.iter().filter(|a| a.present);
        let unprotected: Vec<IssueTarget> = present()
            .filter(|a| a.hook == HookState::Missing)
            .map(|a| target(Some(&a.name)))
            .collect();
        if !unprotected.is_empty() {
            issues.push(FleetIssue {
                kind: FleetIssueKind::Unprotected,
                targets: unprotected,
            });
        }
        let not_trusted: Vec<IssueTarget> = present()
            .filter(|a| a.hook == HookState::NotTrusted)
            .map(|a| target(Some(&a.name)))
            .collect();
        if !not_trusted.is_empty() {
            issues.push(FleetIssue {
                kind: FleetIssueKind::NotTrusted,
                targets: not_trusted,
            });
        }
        if self.facts.lock.drifted > 0 {
            issues.push(FleetIssue {
                kind: FleetIssueKind::Drift,
                targets: vec![target(None)],
            });
        }
        FleetHealth {
            machines: 1,
            groups: Vec::new(),
            issues,
        }
    }

    pub fn inventory(&self) -> InventoryPage {
        let machine = self.machine_name();
        let rows: Vec<InventoryRow> = self
            .facts
            .agents
            .iter()
            .filter(|a| a.present)
            .map(|a| {
                let servers = self.facts.mcp_servers.iter().filter(|s| s.agent == a.id);
                InventoryRow {
                    id: a.id.clone(),
                    machine: machine.clone(),
                    agent: a.name.clone(),
                    version: a.version.clone(),
                    config: None,
                    protection: a.protection,
                    score: a.score,
                    hook: a.hook,
                    other_hooks: 0,
                    mcp: McpCount {
                        servers: servers.clone().count() as u64,
                        pinned: servers.filter(|s| s.pinned).count() as u64,
                    },
                    manifest: None,
                }
            })
            .collect();
        let count = |f: &dyn Fn(&InventoryRow) -> bool| rows.iter().filter(|r| f(r)).count() as u64;
        InventoryPage {
            counts: InventoryCounts {
                installs: rows.len() as u64,
                machines: 1,
                sandboxed: count(&|r| {
                    matches!(
                        r.protection,
                        Protection::HookAndOsSandbox | Protection::OpenmoatRun
                    )
                }),
                unprotected: count(&|r| r.protection == Protection::None),
                drift: count(&|r| r.hook == HookState::Drift),
                mcp_servers: self.facts.mcp_servers.len() as u64,
                hooks: self.facts.foreign_hooks,
            },
            items: rows,
            latest_inventory_at: Some(self.facts.read_ms),
        }
    }
}
