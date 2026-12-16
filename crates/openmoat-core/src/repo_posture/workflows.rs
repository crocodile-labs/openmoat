//! GitHub workflows (`.github/workflows/*.yml`): what lets someone outside
//! the repository run code, or steer an agent, with its secrets. The file is
//! read whole, as YAML; a line is named by where its value first appears.

use super::{
    Json, Posture, WF_AGENT_UNTRUSTED, WF_INJECTION, WF_UNPINNED_ACTION, WF_UNTRUSTED_CHECKOUT,
    WF_WRITE_ALL, at, line_of, unchecked,
};
use crate::finding::{Finding, Level};

/// Triggers that run the base repository's workflow, with its secrets, for
/// code or text from someone else.
const PRIVILEGED_TRIGGERS: &[&str] = &["pull_request_target", "workflow_run"];
/// Triggers anyone who can open an issue or comment may start.
const ANYONE_TRIGGERS: &[&str] = &[
    "issues",
    "issue_comment",
    "pull_request_review",
    "pull_request_review_comment",
    "discussion",
    "discussion_comment",
    "pull_request_target",
];
/// What names the pull request's own code in a checkout.
const HEAD_MARKERS: &[&str] = &[
    "github.event.pull_request.head.",
    "github.event.workflow_run.head_",
    "github.head_ref",
    "refs/pull/",
];
/// Commands that check out a pull request's code.
const HEAD_CHECKOUTS: &[&str] = &["gh pr checkout"];
const GIT_FETCH: &str = "git fetch";
/// The checkout action, whose `ref` input picks the code.
const CHECKOUT_ACTION: &str = "actions/checkout";
/// GitHub's own action owners: not third parties.
const FIRST_PARTY_OWNERS: &[&str] = &["actions", "github"];
/// Actions that run an AI coding agent.
const AGENT_ACTIONS: &[&str] = &[
    "anthropics/claude-code-action",
    "anthropics/claude-code-base-action",
    "openai/codex-action",
    "google-github-actions/run-gemini-cli",
];
const WRITE_ALL: &str = "write-all";
const WRITE: &str = "write";
const SECRETS: &str = "secrets.";
const EXPRESSION_OPEN: &str = "${{";
const EXPRESSION_CLOSE: &str = "}}";
const EVENT_FIELD: &str = "github.event.";

impl Posture<'_> {
    /// The findings of the workflow `path`, whose text is `text`.
    #[must_use]
    pub fn workflow(&self, path: &str, text: &str) -> Vec<Finding> {
        let Ok(root) = crate::yaml::from_str::<Json>(text) else {
            return vec![unchecked(
                path,
                "is not a workflow the check can read as YAML; it was not checked".to_owned(),
            )];
        };
        let triggers = triggers(root.get("on"));
        let on = |list: &[&str]| triggers.iter().any(|t| list.contains(&t.as_str()));
        let top = root.get("permissions");
        let jobs: Vec<&Json> = root.get("jobs").map(Json::children).unwrap_or_default();
        let found = |level, rule, needle: Option<&str>, reason: &str| match needle
            .and_then(|n| line_of(text, n))
        {
            Some(line) => at(level, path, line, rule, reason.to_owned()),
            None => Finding::new(level, path, rule, reason.to_owned()),
        };
        let mut findings = Vec::new();
        let all = |p: Option<&Json>| p.and_then(Json::as_str) == Some(WRITE_ALL);
        let write_all = all(top) || jobs.iter().any(|j| all(j.get("permissions")));
        let unset = top.is_none() && jobs.iter().any(|j| j.get("permissions").is_none());
        if write_all || unset {
            findings.push(found(
                Level::Review,
                WF_WRITE_ALL,
                write_all.then_some(WRITE_ALL),
                "gives the workflow's token write access to everything, or sets no permissions \
                 and takes the repository's default, which may be that",
            ));
        }
        for job in &jobs {
            let steps = job.get("steps").map(Json::children).unwrap_or_default();
            let writes = has_write(job.get("permissions").or(top));
            for uses in std::iter::once(*job)
                .chain(steps.iter().copied())
                .filter_map(uses_of)
            {
                if !third_party_pinned(uses) {
                    findings.push(found(
                        Level::Review,
                        WF_UNPINNED_ACTION,
                        Some(uses),
                        "uses a third-party action at a tag or branch its owner can move to \
                         other code",
                    ));
                }
            }
            for step in &steps {
                if on(PRIVILEGED_TRIGGERS)
                    && let Some(needle) = head_checkout(step)
                {
                    findings.push(found(
                        Level::Deny,
                        WF_UNTRUSTED_CHECKOUT,
                        Some(needle),
                        "checks out the pull request's code on a trigger that runs with the base \
                         repository's secrets and write token",
                    ));
                }
                let agent = uses_of(step).is_some_and(|u| AGENT_ACTIONS.contains(&repo_of(u)));
                if agent && on(ANYONE_TRIGGERS) && (writes || holds_secrets(step, job, &root)) {
                    findings.push(found(
                        Level::Deny,
                        WF_AGENT_UNTRUSTED,
                        uses_of(step),
                        "gives an AI agent secrets or write access on a trigger anyone may start: \
                         an issue or comment can steer it",
                    ));
                }
                if let Some(run) = step.get("run").and_then(Json::as_str) {
                    for expression in event_expressions(run) {
                        findings.push(found(
                            Level::Review,
                            WF_INJECTION,
                            Some(expression),
                            "expands event text into a script: whoever wrote the issue, comment \
                             or branch name writes part of the command",
                        ));
                    }
                }
            }
        }
        findings
    }
}

/// The names of the events in `on`.
fn triggers(on: Option<&Json>) -> Vec<String> {
    match on {
        Some(Json::Text(one)) => vec![one.clone()],
        Some(Json::List(list)) => list
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_owned)
            .collect(),
        Some(Json::Map(map)) => map.keys().cloned().collect(),
        _ => Vec::new(),
    }
}

/// Whether `permissions` grants any write scope.
fn has_write(permissions: Option<&Json>) -> bool {
    match permissions {
        Some(Json::Text(all)) => all == WRITE_ALL,
        Some(Json::Map(scopes)) => scopes.values().any(|v| v.as_str() == Some(WRITE)),
        _ => false,
    }
}

fn uses_of(step: &Json) -> Option<&str> {
    step.get("uses").and_then(Json::as_str)
}

/// `owner/repo` of a `uses:` value, without its path and ref.
fn repo_of(uses: &str) -> &str {
    let name = uses.split('@').next().unwrap_or(uses);
    let mut parts = name.splitn(3, '/');
    match (parts.next(), parts.next()) {
        (Some(owner), Some(repo)) => name.get(..owner.len() + 1 + repo.len()).unwrap_or(name),
        _ => name,
    }
}

/// Whether `uses` is first-party, local or pinned.
fn third_party_pinned(uses: &str) -> bool {
    let owner = uses.split('/').next().unwrap_or_default();
    FIRST_PARTY_OWNERS.contains(&owner) || crate::diffscan::pinned(uses)
}

/// What in `step` checks out the pull request's head, if anything does.
fn head_checkout(step: &Json) -> Option<&str> {
    let names_head = |text: &str| HEAD_MARKERS.iter().any(|m| text.contains(m));
    if uses_of(step).is_some_and(|u| repo_of(u) == CHECKOUT_ACTION) {
        let reference = step
            .get("with")
            .and_then(|w| w.get("ref"))
            .and_then(Json::as_str);
        if let Some(reference) = reference.filter(|r| names_head(r)) {
            return Some(reference);
        }
    }
    let run = step.get("run").and_then(Json::as_str)?;
    run.lines().find(|line| {
        HEAD_CHECKOUTS.iter().any(|c| line.contains(c))
            || (line.contains(GIT_FETCH) && names_head(line))
    })
}

/// Whether the step reads a secret: in its inputs, or in the environment
/// its job or the workflow gives it.
fn holds_secrets(step: &Json, job: &Json, root: &Json) -> bool {
    let named = |value: Option<&Json>| value.is_some_and(|v| mentions(v, SECRETS));
    named(step.get("with"))
        || named(step.get("env"))
        || named(job.get("env"))
        || named(root.get("env"))
}

/// Whether a string in `value` holds `needle`.
fn mentions(value: &Json, needle: &str) -> bool {
    value.as_str().is_some_and(|s| s.contains(needle))
        || value
            .children()
            .into_iter()
            .any(|child| mentions(child, needle))
}

/// Each `${{ … }}` in `run` that reads an event field.
fn event_expressions(run: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = run;
    while let Some(open) = rest.find(EXPRESSION_OPEN) {
        let tail = rest.get(open..).unwrap_or_default();
        let end = tail
            .find(EXPRESSION_CLOSE)
            .map_or(tail.len(), |c| c + EXPRESSION_CLOSE.len());
        let expression = tail.get(..end).unwrap_or_default();
        if expression.contains(EVENT_FIELD) {
            found.push(expression);
        }
        rest = tail.get(end..).unwrap_or_default();
    }
    found
}
