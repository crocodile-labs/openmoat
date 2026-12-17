//! The tools of `openmoat mcp serve` (ADR-166): `check_call`, `list_rules`
//! and `explain_rule`, each read-only, over the policy that decides calls in
//! the server's working directory, read again for every call.

use clap::ValueEnum as _;
use openmoat_core::{Kind, Policy, RuleGroup};
use serde_json::{Value, json};

use crate::cli::ActionKind;
use crate::commands::policy::{self, Effective};

const CHECK_CALL: &str = "check_call";
const LIST_RULES: &str = "list_rules";
const EXPLAIN_RULE: &str = "explain_rule";

/// What `check_call` cannot see, said with every answer it gives.
const POLICY_ONLY: &str = "Decided on the policy alone, as `openmoat policy check` decides: the \
    session's taint, approvals and decoys are not consulted, so the call itself can still be \
    held or denied when you make it.";

/// The tools, as `tools/list` gives them.
pub fn list() -> Value {
    let kinds: Vec<String> = ActionKind::value_variants()
        .iter()
        .filter_map(clap::ValueEnum::to_possible_value)
        .map(|value| value.get_name().to_owned())
        .collect();
    let read_only = json!({"readOnlyHint": true, "destructiveHint": false,
        "idempotentHint": true, "openWorldHint": false});
    json!([
        {"name": CHECK_CALL, "title": "Check a call against the policy",
            "description": "What OpenMoat's policy decides for one call before you make it: \
                allow, review, defer or deny, the rules that decided and why.",
            "inputSchema": {"type": "object", "required": ["kind", "action"],
                "additionalProperties": false,
                "properties": {
                    "kind": {"type": "string", "enum": kinds},
                    "action": {"type": "string", "description": "The command, path, URL or MCP tool name."}}},
            "annotations": read_only},
        {"name": LIST_RULES, "title": "List the policy's rules",
            "description": "Every rule of the policy in force here, with its list (deny, allow, \
                review, defer), title and the kinds of call it matches.",
            "inputSchema": {"type": "object", "additionalProperties": false},
            "annotations": read_only},
        {"name": EXPLAIN_RULE, "title": "Explain one rule",
            "description": "One rule of the policy in force here, whole: its list, title, why, \
                reason, patterns and conditions.",
            "inputSchema": {"type": "object", "required": ["id"], "additionalProperties": false,
                "properties": {"id": {"type": "string", "description": "The rule's id, as \
                    `list_rules` or a decision names it."}}},
            "annotations": read_only},
    ])
}

/// The result of a `tools/call` with `params`; an error is why its params
/// are not ones a tool takes.
pub fn call(params: Option<&Value>) -> Result<Value, String> {
    let name = params
        .and_then(|p| p.get("name"))
        .and_then(Value::as_str)
        .ok_or("a `tools/call` names its tool in `name`")?;
    let arguments = params.and_then(|p| p.get("arguments"));
    let text = |key: &str| {
        arguments
            .and_then(|a| a.get(key))
            .and_then(Value::as_str)
            .ok_or_else(|| format!("`{name}` takes a string `{key}`"))
    };
    let answer = match name {
        CHECK_CALL => {
            let kind = text("kind")?;
            let kind = ActionKind::from_str(kind, false)
                .map_err(|_| format!("`{kind}` is not a kind `{CHECK_CALL}` checks"))?;
            check_call(kind, text("action")?)
        }
        LIST_RULES => with_policy(|policy| Ok(list_rules(policy))),
        EXPLAIN_RULE => {
            let id = text("id")?;
            with_policy(|policy| explain_rule(policy, id))
        }
        _ => return Err(format!("no tool `{name}`")),
    };
    Ok(match answer {
        Ok(value) => json!({"content": [{"type": "text", "text": value.to_string()}],
            "structuredContent": value, "isError": false}),
        Err(why) => json!({"content": [{"type": "text", "text": why}], "isError": true}),
    })
}

fn check_call(kind: ActionKind, action: &str) -> Result<Value, String> {
    let decision = match policy::effective(None, None, None).map_err(|e| failed(&e))? {
        // While the lock is broken, `guard` answers this deny to every call.
        Effective::Broken(deny) => deny,
        Effective::Policy(effective) => effective
            .decide(&policy::to_action(kind, action))
            .map_err(|e| failed(&e))?,
    };
    let mut answer = serde_json::to_value(&decision).map_err(|e| failed(&e.into()))?;
    if let Value::Object(fields) = &mut answer {
        fields.insert("note".to_owned(), json!(POLICY_ONLY));
    }
    Ok(answer)
}

/// `then` on the policy in force here; while the lock is broken that policy
/// decides nothing, and the answer is why.
fn with_policy(then: impl FnOnce(&Policy) -> Result<Value, String>) -> Result<Value, String> {
    match policy::effective(None, None, None).map_err(|e| failed(&e))? {
        Effective::Broken(deny) => Err(deny.reasons.join("; ")),
        Effective::Policy(effective) => then(&effective.policy),
    }
}

fn list_rules(policy: &Policy) -> Value {
    let rules: Vec<Value> = lists(policy)
        .flat_map(|(list, groups)| {
            groups.iter().map(move |group| {
                let kinds: Vec<&str> = Kind::ALL
                    .into_iter()
                    .filter(|kind| !group.patterns(*kind).is_empty())
                    .map(Kind::as_str)
                    .collect();
                json!({"id": group.id, "list": list, "title": group.title, "kinds": kinds})
            })
        })
        .collect();
    json!({"rules": rules})
}

fn explain_rule(policy: &Policy, id: &str) -> Result<Value, String> {
    let (list, group) = lists(policy)
        .find_map(|(list, groups)| groups.iter().find(|g| g.id == id).map(|g| (list, g)))
        .ok_or_else(|| format!("the policy has no rule `{id}`; `{LIST_RULES}` names them"))?;
    Ok(json!({"list": list, "rule": group}))
}

/// The policy's rule lists, in the order they are evaluated.
fn lists(policy: &Policy) -> impl Iterator<Item = (&'static str, &[RuleGroup])> {
    [
        ("deny", policy.deny.as_slice()),
        ("allow", policy.allow.as_slice()),
        ("review", policy.review.as_slice()),
        ("defer", policy.defer.as_slice()),
    ]
    .into_iter()
}

fn failed(error: &anyhow::Error) -> String {
    format!("OpenMoat could not read the policy: {error:#}")
}
