//! Which calls of a batch made their session stricter (ADR-153 decision 3,
//! ADR-167), as rule id and kind only: the same classification the guard's
//! session fold uses (`CompiledPolicy::exposure`), under the policy in force
//! in each call's directory now.
//!
//! - A call that ran and read what the `secrets-paths` group names is a
//!   `secret_read`, named by that group.
//! - A call that ran and read untrusted content (a fetch, a search, an MCP
//!   result, an unknown tool) is `untrusted_content`, named by the first rule
//!   that decided it.
//! - `injected_input` is not sent: which call brought in text a later one
//!   repeats is known only when the later one is decided.
//!
//! A call recorded without a directory, or in one whose policy cannot be
//! compiled now (a folder since deleted), gets no step: this is a report, and
//! a missing step costs a stricter view of the session, never a delivery.

use std::collections::HashMap;
use std::path::Path;

use openmoat_audit::EventId;
use openmoat_audit::delivery::Delivered;
use openmoat_core::rule_id::SECRETS_PATHS;
use openmoat_core::{Action, CompiledPolicy, Verdict};
use openmoat_hosts::Host;
use openmoat_protocol::ids::RuleId;
use openmoat_protocol::session::{TaintKind, TaintStep};

use crate::context;
use crate::home::Home;
use crate::realpath::FsPathResolver;

/// The taint steps of `records`, by event; an event with none is absent.
pub fn steps(home: &Home, records: &[Delivered]) -> HashMap<EventId, Vec<TaintStep>> {
    let mut policies: HashMap<String, Option<CompiledPolicy<'static>>> = HashMap::new();
    let mut out = HashMap::new();
    for record in records {
        let Some(host) = Host::ALL.iter().find(|h| h.id() == record.host) else {
            continue;
        };
        let ran = record
            .verdict
            .parse::<Verdict>()
            .is_ok_and(|v| crate::taint::ran(*host, v));
        let (Some(cwd), true) = (record.cwd.as_deref(), ran) else {
            continue;
        };
        let Ok(action) = serde_json::from_value::<Action>(record.action.clone()) else {
            continue;
        };
        let cwd = context::path_string(Path::new(cwd));
        let compiled = policies.entry(cwd.clone()).or_insert_with(|| {
            let ctx = context::eval_context(home, Some(Path::new(&cwd)), None).ok()?;
            let policy = crate::repo::effective_policy(home, &ctx).ok()?;
            CompiledPolicy::compile_owned(policy, &ctx).ok()
        });
        let Some(compiled) = compiled else {
            continue;
        };
        let exposure = compiled.exposure(&action, &cwd, &FsPathResolver);
        let mut found = Vec::new();
        if !exposure.secrets.is_empty()
            && let Ok(rule) = RuleId::new(SECRETS_PATHS)
        {
            found.push(TaintStep {
                kind: TaintKind::SecretRead,
                rule,
            });
        }
        if exposure.untrusted.is_some()
            && let Some(rule) = record.rules.iter().find_map(|r| RuleId::new(r).ok())
        {
            found.push(TaintStep {
                kind: TaintKind::UntrustedContent,
                rule,
            });
        }
        if !found.is_empty() {
            out.insert(record.id, found);
        }
    }
    out
}

#[cfg(test)]
mod tests;
