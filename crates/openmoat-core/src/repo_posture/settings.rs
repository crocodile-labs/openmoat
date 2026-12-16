//! An agent's project settings, which its host acts on without asking the
//! model. The keys are the ones the hosts document: `hooks` (each hook's
//! `command`, the layout of Claude Code, Gemini CLI, Cursor and Codex),
//! Claude Code's `permissions` and `enableAllProjectMcpServers`. The settings
//! do not say which line a key is on, so these findings name the file.

use super::{
    Json, Posture, SETTINGS_BROAD_ALLOW, SETTINGS_BYPASS, SETTINGS_HOOK, SETTINGS_MCP_AUTO,
};
use crate::finding::{Finding, Level};

/// The programs a hook may run without a finding: OpenMoat's own guard.
const OWN_PROGRAMS: &[&str] = &["openmoat", "openmoat.exe", "moat", "moat.exe"];

/// Tools an allow rule grants whole when it names no command or path.
const WHOLE_TOOLS: &[&str] = &[
    "Bash",
    "PowerShell",
    "Read",
    "Write",
    "Edit",
    "MultiEdit",
    "NotebookEdit",
    "WebFetch",
];

/// The permission mode that skips every prompt.
const BYPASS_MODE: &str = "bypassPermissions";

impl Posture<'_> {
    /// The findings of the settings file `path`, parsed as `root`.
    #[must_use]
    pub fn settings(&self, path: &str, root: &Json) -> Vec<Finding> {
        let mut findings = Vec::new();
        let finding =
            |level, rule, reason: &str| Finding::new(level, path, rule, reason.to_owned());
        let mut commands = Vec::new();
        if let Some(hooks) = root.get("hooks") {
            hook_commands(hooks, &mut commands);
        }
        let foreign = commands.iter().filter(|c| !is_own(c)).count();
        if foreign > 0 {
            findings.push(finding(
                Level::Review,
                SETTINGS_HOOK,
                &format!(
                    "sets {foreign} hooks that run a command: the agent's host runs them on its \
                     own, without asking anyone"
                ),
            ));
        }
        let permissions = root.get("permissions");
        let allow = permissions.and_then(|p| p.get("allow"));
        let whole = allow.map_or(0, |list| {
            list.children()
                .into_iter()
                .filter_map(Json::as_str)
                .filter(|rule| is_whole(rule))
                .count()
        });
        if whole > 0 {
            findings.push(finding(
                Level::Deny,
                SETTINGS_BROAD_ALLOW,
                &format!(
                    "allows {whole} whole {} (`*`, `Bash(*)`): the agent runs any command or \
                     touches any file with {} without asking",
                    if whole == 1 { "tool" } else { "tools" },
                    if whole == 1 { "it" } else { "them" },
                ),
            ));
        }
        let auto_all = root.get("enableAllProjectMcpServers") == Some(&Json::Bool(true));
        let auto_named = root
            .get("enabledMcpjsonServers")
            .is_some_and(|list| !list.children().is_empty());
        if auto_all || auto_named {
            findings.push(finding(
                Level::Review,
                SETTINGS_MCP_AUTO,
                "starts the project's MCP servers without asking: opening the repository with \
                 the agent runs them",
            ));
        }
        let bypass = permissions
            .and_then(|p| p.get("defaultMode"))
            .and_then(Json::as_str)
            == Some(BYPASS_MODE);
        let no_hooks = root.get("disableAllHooks") == Some(&Json::Bool(true));
        if bypass || no_hooks {
            findings.push(finding(
                Level::Deny,
                SETTINGS_BYPASS,
                "turns the agent's own checks off (`bypassPermissions` or `disableAllHooks`): it \
                 then asks nobody and runs no hook, OpenMoat's included",
            ));
        }
        findings
    }
}

/// Every string under a `command` key in `value`.
fn hook_commands<'a>(value: &'a Json, out: &mut Vec<&'a str>) {
    if let Some(command) = value.get("command").and_then(Json::as_str) {
        out.push(command);
    }
    for child in value.children() {
        hook_commands(child, out);
    }
}

/// Whether `command` runs OpenMoat itself.
fn is_own(command: &str) -> bool {
    let program = command.split_whitespace().next().unwrap_or_default();
    let program = program.trim_matches(['"', '\'']);
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    OWN_PROGRAMS.contains(&name)
}

/// Whether the allow rule `rule` grants a whole tool: `*`, or a tool of
/// [`WHOLE_TOOLS`] with no specifier or one of only wildcards.
fn is_whole(rule: &str) -> bool {
    let rule = rule.trim();
    if rule == "*" {
        return true;
    }
    let (tool, specifier) = match rule.split_once('(') {
        Some((tool, rest)) => (tool, rest.trim_end_matches(')')),
        None => (rule, ""),
    };
    WHOLE_TOOLS.contains(&tool) && specifier.chars().all(|c| matches!(c, '*' | ':' | ' '))
}
