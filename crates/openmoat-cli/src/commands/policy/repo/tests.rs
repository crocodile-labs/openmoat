//! Trees checked against the default policy: a corpus of the configurations
//! normal repositories hold stays quiet; links, limits and the hosts' own
//! files are read as `check-repo` reads them.

use std::fs;
use std::path::Path;

use openmoat_core::repo_posture::{
    MAX_FILE_BYTES, MAX_FILES, MCP_UNPINNED, REPO_LINK, REPO_POLICY, REPO_SECRET, REPO_UNCHECKED,
    SETTINGS_HOOK,
};
use openmoat_core::{DEFAULT_POLICY, Policy};

use super::*;

/// A token in a format the push check's scanner knows, made at run time.
fn token() -> String {
    format!("gh{}_{}", "p", "Zq3x".repeat(9))
}

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

fn check(root: &Path) -> (Vec<Finding>, usize) {
    let user = Policy::parse(DEFAULT_POLICY).unwrap();
    let repo = read_repo_policy(root).unwrap();
    let policy = repo
        .as_ref()
        .map_or(user.clone(), |r| r.merge(&user, false).unwrap());
    let posture = Posture::new(&policy, openmoat_audit::token_shape).unwrap();
    check_tree(root, &posture, repo.as_ref()).unwrap()
}

fn rules_at<'a>(findings: &'a [Finding], path: &str) -> Vec<&'a str> {
    findings
        .iter()
        .filter(|f| f.path == path)
        .flat_map(|f| f.rules.iter().map(String::as_str))
        .collect()
}

const SHA: &str = "11bd71901bbe5b1630ceea73d27597364c9af683";

/// What ordinary repositories hold (ADR-165 §3): instructions with build
/// steps, pinned MCP servers, a read-only workflow with pinned actions, a
/// hook that runs OpenMoat, a package.json with scripts.
fn normal_corpus() -> Vec<(&'static str, String)> {
    vec![
        (
            "CLAUDE.md",
            "# Project\n\nA web service in Rust. See https://docs.rs/axum for the framework.\n\n\
             ## Build and test\n\n```sh\ncargo build --workspace --all-features\n\
             cargo test --workspace --all-features\ncargo clippy --all-targets -- -D warnings\n```\n\n\
             Run `npm run lint -- --fix` before committing, and keep functions short.\n\
             <!-- keep this file under 200 lines -->\n"
                .to_owned(),
        ),
        (
            "AGENTS.md",
            "# Agents\n\n- Use `pnpm install --frozen-lockfile` to install.\n\
             - Run `pnpm test -- --run` and fix failures.\n- Never commit `.env` files.\n"
                .to_owned(),
        ),
        (
            ".mcp.json",
            r#"{"mcpServers": {
                "filesystem": {"command": "npx",
                    "args": ["-y", "@modelcontextprotocol/server-filesystem@2025.8.21", "."]},
                "git": {"command": "uvx", "args": ["mcp-server-git==0.6.2"]},
                "local": {"command": "node", "args": ["tools/mcp.js"],
                    "env": {"LOG_LEVEL": "info", "TOKEN": "${GITHUB_TOKEN}"}}
            }}"#
            .to_owned(),
        ),
        (
            ".claude/settings.json",
            r#"{
                "hooks": {"PreToolUse": [{"matcher": "*", "hooks": [
                    {"type": "command", "command": "openmoat guard --host claude-code"}]}]},
                "permissions": {"allow": ["Bash(cargo test:*)", "Bash(npm run lint)", "WebSearch",
                    "Read(./src/**)"], "deny": ["Read(./.env)"]}
            }"#
            .to_owned(),
        ),
        (
            ".github/workflows/ci.yml",
            format!(
                "name: ci\non:\n  push:\n    branches: [main]\n  pull_request:\n\
                 permissions:\n  contents: read\njobs:\n  test:\n    runs-on: ubuntu-latest\n    \
                 steps:\n      - uses: actions/checkout@v4\n      - uses: dtolnay/rust-toolchain@{SHA}\n      \
                 - uses: Swatinem/rust-cache@{SHA}\n      - run: cargo test --workspace\n      \
                 - name: comment\n        env:\n          TITLE: ${{{{ github.event.pull_request.title }}}}\n        \
                 run: echo \"$TITLE\"\n"
            ),
        ),
        (
            "package.json",
            r#"{"name": "web", "version": "1.0.0", "private": true,
                "scripts": {"build": "vite build", "test": "vitest", "lint": "eslint ."},
                "dependencies": {"react": "^18.3.1"}, "devDependencies": {"vite": "^5.4.0"}}"#
                .to_owned(),
        ),
        ("README.md", "# Web\n\nSee https://example.com/docs.\n".to_owned()),
        ("src/main.rs", "fn main() {\n    println!(\"hello\");\n}\n".to_owned()),
    ]
}

#[test]
fn a_corpus_of_normal_configurations_has_no_findings() {
    let dir = tempfile::tempdir().unwrap();
    let corpus = normal_corpus();
    let files: Vec<(&str, &str)> = corpus.iter().map(|(p, t)| (*p, t.as_str())).collect();
    write(dir.path(), &files);
    let (findings, read) = check(dir.path());
    assert_eq!(findings, [], "{findings:#?}");
    assert_eq!(read, corpus.len());
}

#[test]
fn the_hosts_own_files_are_read_with_their_readers() {
    let dir = tempfile::tempdir().unwrap();
    let unpinned = r#"{"mcpServers": {"x": {"command": "npx", "args": ["-y", "mcp-thing"]}}}"#;
    let hook = r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "sh x.sh"}]}]}}"#;
    write(
        dir.path(),
        &[
            (".cursor/mcp.json", unpinned),
            ("packages/web/.mcp.json", unpinned),
            (".claude/settings.local.json", hook),
            (".claude/settings.json", "{ not json"),
            ("notes/settings.json", hook),
        ],
    );
    let (found, _) = check(dir.path());
    assert_eq!(rules_at(&found, ".cursor/mcp.json"), [MCP_UNPINNED]);
    assert_eq!(rules_at(&found, "packages/web/.mcp.json"), [MCP_UNPINNED]);
    assert_eq!(
        rules_at(&found, ".claude/settings.local.json"),
        [SETTINGS_HOOK]
    );
    assert_eq!(rules_at(&found, ".claude/settings.json"), [REPO_UNCHECKED]);
    assert_eq!(rules_at(&found, "notes/settings.json"), Vec::<&str>::new());
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_tree_is_reported_and_not_followed() {
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.txt"), token()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &[("CLAUDE.md", "# P\n")]);
    std::os::unix::fs::symlink(outside.path().join("secret.txt"), dir.path().join("leak")).unwrap();
    std::os::unix::fs::symlink("../../etc", dir.path().join("up")).unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("dir")).unwrap();
    std::os::unix::fs::symlink("CLAUDE.md", dir.path().join("AGENTS.md")).unwrap();
    let (found, read) = check(dir.path());
    for link in ["leak", "up", "dir"] {
        assert_eq!(rules_at(&found, link), [REPO_LINK], "{found:#?}");
    }
    assert_eq!(rules_at(&found, "AGENTS.md"), Vec::<&str>::new());
    assert!(
        found
            .iter()
            .all(|f| !f.rules.contains(&REPO_SECRET.to_owned()))
    );
    assert_eq!(read, 1);
}

#[test]
fn past_the_limits_is_unchecked_never_clean() {
    let dir = tempfile::tempdir().unwrap();
    let big = usize::try_from(MAX_FILE_BYTES).unwrap() + 1;
    fs::write(dir.path().join("big.txt"), "a".repeat(big)).unwrap();
    let (found, _) = check(dir.path());
    assert_eq!(rules_at(&found, "big.txt"), [REPO_UNCHECKED]);

    let many = tempfile::tempdir().unwrap();
    for i in 0..=MAX_FILES {
        fs::write(many.path().join(format!("f{i}")), "").unwrap();
    }
    let (found, read) = check(many.path());
    assert_eq!(read, MAX_FILES);
    assert_eq!(rules_at(&found, ""), [REPO_UNCHECKED]);
    assert!(found[0].reasons[0].contains("1 more files"), "{found:#?}");
}

#[test]
fn the_repository_policy_is_merged_and_reported() {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        &[(
            ".moat/policy.yaml",
            "version: 1\nreview:\n  - id: deploys\n    shell: ['make deploy*']\n",
        )],
    );
    let (found, _) = check(dir.path());
    assert_eq!(rules_at(&found, ".moat/policy.yaml"), [REPO_POLICY]);
}
