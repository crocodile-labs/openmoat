//! Analytics, usage, sessions, the decision list and live activity, from
//! the audit log's events.

use std::collections::BTreeMap;

use openmoat_audit::{Event, Summary};
use openmoat_core::{Kind, rule_id};

use super::{PERSON, View};
use crate::facts::SourceError;
use crate::model::{
    Analytics, CiCount, DayBucket, Decision, DecisionsPage, FilesWritten, LiveSummary, Protection,
    Range, RuleActivity, SessionDetail, SessionRow, SessionsPage, SeverityRow, Taint,
    TimelineBucket, TokenCounts, UsageAgent, UsageReport, Verdict, VerdictCounts,
};
use crate::route::{DecisionFilter, ToolFilter};

const MINUTE_MS: i64 = 60 * 1000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;

/// A session with a call this recent is live.
const LIVE_MS: i64 = 10 * MINUTE_MS;

/// How far back a session is looked up by its hash.
const SESSION_LOOKBACK_MS: i64 = 90 * DAY_MS;

/// The most sessions listed, and events of one session shown.
const MAX_SESSIONS: usize = 500;
const MAX_SESSION_EVENTS: usize = 500;

/// How many rules "Top rules triggered" lists.
const TOP_RULES: usize = 10;

/// Events read per look when filling a page of decisions, and at most.
const BATCH: usize = 500;
const MAX_SCAN: usize = 5000;

/// Buckets of a session's timeline.
const TIMELINE: i64 = 12;

impl View<'_> {
    pub fn analytics(&self, range: Range) -> Result<Analytics, SourceError> {
        let start = self.now - range.millis();
        let both = self.source.since(start - range.millis())?;
        let (prev, cur): (Vec<&Event>, Vec<&Event>) = both.iter().partition(|e| e.ts_ms < start);
        let verdicts: Vec<Verdict> = cur.iter().map(|e| Verdict::of(e.verdict)).collect();
        let denied = verdicts.iter().filter(|v| **v == Verdict::Deny).count() as u64;
        let held = verdicts.iter().filter(|v| **v == Verdict::Review).count() as u64;
        let mut deny_rules: Vec<&str> = Vec::new();
        let mut review_rules: Vec<&str> = Vec::new();
        let mut rules: BTreeMap<&str, (Verdict, u64, BTreeMap<String, u64>)> = BTreeMap::new();
        let mut agents: BTreeMap<String, u64> = BTreeMap::new();
        for (event, verdict) in cur.iter().zip(&verdicts) {
            *agents.entry(Self::agent_name(&event.host)).or_default() += 1;
            if !matches!(verdict, Verdict::Deny | Verdict::Review) {
                continue;
            }
            for rule in &event.rules {
                let list = if *verdict == Verdict::Deny {
                    &mut deny_rules
                } else {
                    &mut review_rules
                };
                if !list.contains(&rule.as_str()) {
                    list.push(rule);
                }
                let entry = rules.entry(rule).or_insert((*verdict, 0, BTreeMap::new()));
                if *verdict == Verdict::Deny {
                    entry.0 = Verdict::Deny;
                }
                entry.1 += 1;
                *entry.2.entry(Self::agent_name(&event.host)).or_default() += 1;
            }
        }
        let mut top: Vec<RuleActivity> = rules
            .into_iter()
            .map(|(rule, (verdict, hits, by_agent))| RuleActivity {
                rule: rule.to_owned(),
                verdict,
                hits,
                by: BTreeMap::from([
                    ("agent".to_owned(), by_agent),
                    (
                        "person".to_owned(),
                        BTreeMap::from([(PERSON.to_owned(), hits)]),
                    ),
                    ("model".to_owned(), BTreeMap::new()),
                    ("repository".to_owned(), BTreeMap::new()),
                ]),
            })
            .collect();
        top.sort_by(|a, b| b.hits.cmp(&a.hits).then_with(|| a.rule.cmp(&b.rule)));
        top.truncate(TOP_RULES);
        let mut agent_columns: Vec<(String, u64)> = agents.into_iter().collect();
        agent_columns.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let owned: Vec<Event> = cur.iter().map(|e| (*e).clone()).collect();
        let summary = Summary::of(start, &owned);
        #[expect(clippy::cast_precision_loss, reason = "counts far below 2^52")]
        let change =
            (!prev.is_empty()).then(|| (cur.len() as f64 - prev.len() as f64) / prev.len() as f64);
        #[expect(clippy::cast_precision_loss, reason = "counts far below 2^52")]
        let per_hour = (summary.active_hours > 0)
            .then(|| summary.reviews_per_active_hour_centi() as f64 / 100.0);
        Ok(Analytics {
            range,
            checked: cur.len() as u64,
            checked_change: change,
            denied,
            denied_rules: deny_rules.len() as u64,
            held,
            median_answer_ms: None,
            median_answer_change_ms: None,
            reviews_per_active_hour: per_hour,
            in_policy: u64::from(self.facts.policy.is_some()),
            machines: 1,
            days: buckets(range, self.now, &cur),
            columns: BTreeMap::from([
                (
                    "agent".to_owned(),
                    agent_columns.into_iter().map(|(n, _)| n).collect(),
                ),
                ("person".to_owned(), vec![PERSON.to_owned()]),
                ("model".to_owned(), Vec::new()),
                ("repository".to_owned(), Vec::new()),
            ]),
            rules: top,
            severity: vec![
                SeverityRow {
                    level: "high".to_owned(),
                    count: denied,
                    rules: deny_rules.iter().map(|r| (*r).to_owned()).collect(),
                },
                SeverityRow {
                    level: "medium".to_owned(),
                    count: held,
                    rules: review_rules.iter().map(|r| (*r).to_owned()).collect(),
                },
            ],
        })
    }

    /// No agent here reports usage to OpenMoat: every count is "not
    /// reported", never 0.
    pub fn usage(&self, range: Range) -> UsageReport {
        UsageReport {
            range,
            agents: self
                .facts
                .agents
                .iter()
                .filter(|a| a.present)
                .map(|a| UsageAgent {
                    agent: a.name.clone(),
                    model: false,
                    tokens: false,
                    machines: 1,
                })
                .collect(),
            totals: TokenCounts::default(),
            days: Vec::new(),
            by: ["model", "person", "agent", "ci"]
                .into_iter()
                .map(|k| (k.to_owned(), Vec::new()))
                .collect(),
            ci: CiCount {
                runners: 0,
                runs: 0,
            },
        }
    }

    pub fn sessions(&self, range: Range) -> Result<SessionsPage, SourceError> {
        let events = self.source.since(self.now - range.millis())?;
        let mut rows: Vec<SessionRow> = group(&events)
            .into_iter()
            .map(|events| self.session_row(&events))
            .collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.last_call_at));
        rows.truncate(MAX_SESSIONS);
        Ok(SessionsPage { items: rows })
    }

    fn session_row(&self, events: &[&Event]) -> SessionRow {
        let first = events.first().map_or(0, |e| e.ts_ms);
        let last = events.last().map_or(0, |e| e.ts_ms);
        let mut verdicts = VerdictCounts::default();
        let (mut private, mut untrusted) = (false, false);
        for event in events {
            verdicts.add(Verdict::of(event.verdict));
            private |= event.rules.iter().any(|r| r == rule_id::SESSION_TAINT);
            untrusted |= event
                .rules
                .iter()
                .any(|r| r == rule_id::INJECTED_INPUT || r == rule_id::LETHAL_TRIFECTA);
        }
        let host = events.first().map_or("", |e| e.host.as_str());
        let session = events.first().map_or("", |e| e.session_id.as_str());
        SessionRow {
            id: self.session_hash(session),
            agent: Self::agent_name(host),
            model: None,
            machine: self.machine_name(),
            person: PERSON.to_owned(),
            started_at: first,
            last_call_at: last,
            live: self.now - last < LIVE_MS,
            calls: events.len() as u64,
            verdicts,
            taint: match (private, untrusted) {
                (false, false) => Taint::Clean,
                (false, true) => Taint::Untrusted,
                (true, false) => Taint::Private,
                (true, true) => Taint::PrivateUntrusted,
            },
        }
    }

    /// The session whose keyed hash is `id`; `None` when none of the last
    /// 90 days has it.
    pub fn session(&self, id: &str) -> Result<Option<SessionDetail>, SourceError> {
        let events = self.source.since(self.now - SESSION_LOOKBACK_MS)?;
        let Some(events) = group(&events).into_iter().find(|g| {
            g.first()
                .is_some_and(|e| self.session_hash(&e.session_id) == id)
        }) else {
            return Ok(None);
        };
        let row = self.session_row(&events);
        let agent = events
            .first()
            .and_then(|e| self.facts.agents.iter().find(|a| a.id == e.host));
        let writes: Vec<String> = events
            .iter()
            .filter_map(|e| e.action.as_ref())
            .filter(|a| a.kind() == Kind::FsWrite)
            .map(|a| self.action_hash(a))
            .collect();
        Ok(Some(SessionDetail {
            agent_version: agent.and_then(|a| a.version.clone()).unwrap_or_default(),
            protection: agent.map_or(Protection::None, |a| a.protection),
            os: self.facts.os.clone(),
            full_text: self.api.full_text,
            repository: None,
            timeline: timeline(row.started_at, row.last_call_at, &events),
            events: events
                .iter()
                .rev()
                .take(MAX_SESSION_EVENTS)
                .map(|e| self.decision(e))
                .collect(),
            taint: None,
            files: FilesWritten {
                written: writes.len() as u64,
                hashes: writes,
            },
            usage: None,
            session: row,
        }))
    }

    pub fn decisions(
        &self,
        filter: &DecisionFilter,
        cursor: Option<i64>,
        limit: usize,
    ) -> Result<DecisionsPage, SourceError> {
        let mut items: Vec<Decision> = Vec::new();
        let mut at = cursor;
        let mut scanned = 0;
        loop {
            let batch = self.source.before(at, BATCH)?;
            let Some(oldest) = batch.last().map(|e| e.id.0) else {
                return Ok(DecisionsPage { items, next: None });
            };
            for event in &batch {
                if matches(filter, event) {
                    items.push(self.decision(event));
                    if items.len() == limit {
                        return Ok(DecisionsPage {
                            items,
                            next: Some(event.id.0.to_string()),
                        });
                    }
                }
            }
            scanned += batch.len();
            at = Some(oldest);
            if batch.len() < BATCH {
                return Ok(DecisionsPage { items, next: None });
            }
            if scanned >= MAX_SCAN {
                return Ok(DecisionsPage {
                    items,
                    next: Some(oldest.to_string()),
                });
            }
        }
    }

    /// Decisions newer than event `after`, oldest first; `next` is the id
    /// to ask after next time.
    pub fn decisions_after(
        &self,
        filter: &DecisionFilter,
        after: i64,
    ) -> Result<DecisionsPage, SourceError> {
        let batch = self.source.after(after, BATCH)?;
        let next = batch.last().map_or(after, |e| e.id.0);
        Ok(DecisionsPage {
            items: batch
                .iter()
                // The ledger's rows (policy changes) are not agents' calls.
                .filter(|e| !openmoat_audit::is_ledger(e) && matches(filter, e))
                .map(|e| self.decision(e))
                .collect(),
            next: Some(next.to_string()),
        })
    }

    pub fn live_summary(&self) -> Result<LiveSummary, SourceError> {
        let midnight = self.now - self.now.rem_euclid(DAY_MS);
        let today = self.source.since(midnight.min(self.now - 10 * MINUTE_MS))?;
        let mut counts = VerdictCounts::default();
        for event in today.iter().filter(|e| e.ts_ms >= midnight) {
            counts.add(Verdict::of(event.verdict));
        }
        let recent = today
            .iter()
            .filter(|e| e.ts_ms >= self.now - 10 * MINUTE_MS)
            .count();
        #[expect(clippy::cast_precision_loss, reason = "counts far below 2^52")]
        let per_minute = recent as f64 / 10.0;
        Ok(LiveSummary {
            today: counts,
            per_minute,
        })
    }
}

/// Whether `event` passes `filter`.
fn matches(filter: &DecisionFilter, event: &Event) -> bool {
    if !filter.verdicts.is_empty() && !filter.verdicts.contains(&Verdict::of(event.verdict)) {
        return false;
    }
    let kind = event.action.as_ref().map(openmoat_core::Action::kind);
    match filter.tools {
        ToolFilter::All => true,
        ToolFilter::Shell => kind == Some(Kind::Shell),
        ToolFilter::File => matches!(kind, Some(Kind::FsRead | Kind::FsWrite)),
        ToolFilter::Fetch => matches!(kind, Some(Kind::Fetch | Kind::Net | Kind::WebSearch)),
        ToolFilter::Mcp => kind == Some(Kind::Mcp),
    }
}

/// `events` grouped by agent and session, each oldest first.
fn group(events: &[Event]) -> Vec<Vec<&Event>> {
    let mut groups: BTreeMap<(&str, &str), Vec<&Event>> = BTreeMap::new();
    for event in events {
        groups
            .entry((event.host.as_str(), event.session_id.as_str()))
            .or_default()
            .push(event);
    }
    groups.into_values().collect()
}

/// The chart's buckets: hours for a day, days otherwise.
fn buckets(range: Range, now: i64, events: &[&Event]) -> Vec<DayBucket> {
    let size = if range == Range::Day { HOUR_MS } else { DAY_MS };
    let count = range.millis() / size;
    let end = now - now.rem_euclid(size) + size;
    let start = end - count * size;
    let mut out: Vec<DayBucket> = (0..count)
        .map(|i| DayBucket {
            start: start + i * size,
            allow: 0,
            review: 0,
            deny: 0,
        })
        .collect();
    for event in events {
        let Ok(i) = usize::try_from((event.ts_ms - start).div_euclid(size)) else {
            continue;
        };
        if let Some(bucket) = out.get_mut(i) {
            match Verdict::of(event.verdict) {
                Verdict::Allow | Verdict::Defer => bucket.allow += 1,
                Verdict::Review => bucket.review += 1,
                Verdict::Deny => bucket.deny += 1,
            }
        }
    }
    out
}

/// A session's verdicts over its time, in [`TIMELINE`] equal buckets.
fn timeline(first: i64, last: i64, events: &[&Event]) -> Vec<TimelineBucket> {
    let size = ((last - first) / TIMELINE).max(1);
    let mut out: Vec<TimelineBucket> = (0..TIMELINE)
        .map(|i| TimelineBucket {
            start: first + i * size,
            allow: 0,
            review: 0,
            deny: 0,
        })
        .collect();
    for event in events {
        let i = usize::try_from(((event.ts_ms - first) / size).min(TIMELINE - 1)).unwrap_or(0);
        if let Some(bucket) = out.get_mut(i) {
            match Verdict::of(event.verdict) {
                Verdict::Allow | Verdict::Defer => bucket.allow += 1,
                Verdict::Review => bucket.review += 1,
                Verdict::Deny => bucket.deny += 1,
            }
        }
    }
    out
}
