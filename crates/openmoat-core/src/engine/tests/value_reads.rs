//! Paths and command lines only the look of an MCP argument names (`value_reads`).

use super::*;

/// A path only a value under an unknown MCP key looks like is checked against
/// deny rules and nothing else: a deny wins (through a symlink too), while a
/// review, defer or allow rule naming it leaves the verdict as before, and it
/// is never a write (a bare `~` would hit a rule on destroying the home).
#[test]
fn value_reads_are_checked_against_deny_rules_only() {
    let p = policy(
        "version: 1\ndefaults: defer\n\
         deny:\n  - id: keys\n    fs.read: ['~/.ssh/**']\n  - id: home-wipe\n    fs.write: ['~']\n\
         review:\n  - id: notes\n    fs.read: ['~/notes/**']\n\
         allow:\n  - id: tool\n    mcp: ['mcp__s__run']\n",
    );
    let compiled = CompiledPolicy::compile(&p, &ctx()).unwrap();
    let mcp = |values: &[&str]| {
        let mut action = Action::mcp("mcp__s__run");
        if let Action::McpTool { value_reads, .. } = &mut action {
            value_reads.extend(values.iter().map(|v| (*v).to_owned()));
        }
        action
    };
    let verdict = |action: &Action| {
        let d = compiled.decide(action);
        (d.verdict, d.rules)
    };
    let allowed = (Verdict::Allow, vec!["tool".to_owned()]);
    assert_eq!(verdict(&mcp(&[])), allowed);
    assert_eq!(
        verdict(&mcp(&["~/notes/plan.md", "/h/other", "~", "/"])),
        allowed
    );
    assert_eq!(
        verdict(&mcp(&["~/notes/plan.md", "/h/.ssh/id_rsa"])),
        (Verdict::Deny, vec!["keys".to_owned()])
    );
    let links = crate::MapPathResolver {
        links: [("/h/link".to_owned(), "/h/.ssh".to_owned())].into(),
        files: Vec::new(),
    };
    let d = compiled.decide_with(&mcp(&["/h/link/id_rsa"]), &NoResolver, &links);
    assert_eq!(
        (d.verdict, d.rules),
        (Verdict::Deny, vec!["keys".to_owned()])
    );
    let shown_in_part = Action::unchecked(mcp(&["~/.ssh/id_rsa"]), "why");
    assert_eq!(compiled.decide(&shown_in_part).verdict, Verdict::Deny);
}

/// A command line among the values gets the denies it gets in a shell, and
/// nothing else: a command that needs review or has no rule leaves the verdict.
#[test]
fn a_command_line_in_a_value_is_checked_against_deny_rules_only() {
    let p = policy(
        "version: 1\ndefaults: defer\n\
         deny:\n  - id: keys\n    fs.read: ['~/.ssh/**']\n  - id: env-dump\n    shell: ['env $', '*/env $']\n\
         review:\n  - id: push\n    shell: ['git push *']\n\
         allow:\n  - id: tool\n    mcp: ['mcp__s__run']\n",
    );
    let compiled = CompiledPolicy::compile(&p, &ctx()).unwrap();
    let verdict = |value: &str| {
        let mut action = Action::mcp("mcp__s__run");
        if let Action::McpTool { value_reads, .. } = &mut action {
            value_reads.push(value.to_owned());
        }
        compiled.decide(&action).verdict
    };
    for denied in ["cat ~/.ssh/id_rsa", "ls; cat </h/.ssh/id_rsa", "env"] {
        assert_eq!(verdict(denied), Verdict::Deny, "{denied}");
    }
    for allowed in [
        "git push origin",
        "ls -la",
        "echo 'unclosed",
        "/usr/bin/env",
    ] {
        assert_eq!(verdict(allowed), Verdict::Allow, "{allowed}");
    }
}
