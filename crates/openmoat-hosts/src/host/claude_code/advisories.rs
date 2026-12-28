//! Claude Code's published security advisories that name a fixed version
//! (anthropics/claude-code security advisories, read 2026-10-25), newest fix
//! first, after the fixes of its changelog (read 2026-11-06) without which
//! OpenMoat's hook can be passed: on Windows without Git for Windows or Git
//! Bash, a `PreToolUse` hook that sets no shell, as OpenMoat's does, could let
//! the call through, exit 2 included. The PowerShell fix of 2.1.316 (a
//! command that begins with a type cast) and the Monitor fix of 2.1.314
//! (hooks matching only `Bash`) do not touch OpenMoat's hook, whose command
//! is its binary and whose matcher names `Monitor`.

use crate::contract::{Advisories, Advisory, Platform};

/// The changelog, where the hook fixes are published.
const CHANGELOG: &str = "https://github.com/anthropics/claude-code/blob/main/CHANGELOG.md";

pub(super) const ADVISORIES: Advisories = Advisories {
    program: "claude",
    list: &[
        Advisory::new(
            "changelog 2.1.310",
            "a PreToolUse hook could let a call through on Windows without Git Bash",
            ((0, 0, 0), (2, 1, 310)),
            &[Platform::Windows],
            CHANGELOG,
        ),
        Advisory::new(
            "changelog 2.1.309",
            "a hook's exit 2 did not block a call on Windows without Git for Windows",
            ((0, 0, 0), (2, 1, 309)),
            &[Platform::Windows],
            CHANGELOG,
        ),
        Advisory::new(
            "changelog 2.1.299",
            "a PreToolUse hook that sets no shell failed open on Windows without Git for \
             Windows",
            ((0, 0, 0), (2, 1, 299)),
            &[Platform::Windows],
            CHANGELOG,
        ),
        Advisory::new(
            "GHSA-gfvf-j8jh-jxxw",
            "managed settings not applied when a stored API key was preferred",
            ((2, 0, 68), (2, 1, 260)),
            &[],
            "https://github.com/anthropics/claude-code/security/advisories/GHSA-gfvf-j8jh-jxxw",
        ),
        Advisory::new(
            "GHSA-pq7j-f95f-qfcv",
            "plugin commit pin bypass",
            ((0, 0, 0), (2, 1, 179)),
            &[],
            "https://github.com/advisories/GHSA-pq7j-f95f-qfcv",
        ),
        Advisory::new(
            "GHSA-fg94-h982-f3mm",
            "data sent out through a pre-approved WebFetch domain",
            ((0, 2, 54), (2, 1, 163)),
            &[],
            "https://github.com/advisories/GHSA-fg94-h982-f3mm",
        ),
        Advisory::new(
            "GHSA-5j29-h97v-84ch",
            "a symbolic link followed at write time writes any file",
            ((0, 0, 0), (2, 1, 129)),
            &[],
            "https://github.com/anthropics/claude-code/security/advisories/GHSA-5j29-h97v-84ch",
        ),
        Advisory::new(
            "GHSA-q5hj-mxqh-vv77",
            "trust dialog bypass through a spoofed git worktree",
            ((2, 1, 63), (2, 1, 84)),
            &[],
            "https://github.com/advisories/GHSA-q5hj-mxqh-vv77",
        ),
        Advisory::new(
            "GHSA-5cwg-9f6j-9jvx",
            "system-wide configuration loaded from a place other users can write",
            ((0, 0, 0), (2, 1, 75)),
            &[Platform::Windows],
            "https://github.com/advisories/GHSA-5cwg-9f6j-9jvx",
        ),
        Advisory::new(
            "GHSA-mmgp-wc2j-qcv7",
            "trust dialog bypass through a repository's settings file",
            ((0, 0, 0), (2, 1, 53)),
            &[],
            "https://github.com/advisories/GHSA-mmgp-wc2j-qcv7",
        ),
        Advisory::new(
            "GHSA-ff64-7w26-62rf",
            "sandbox escape through settings written into settings.json",
            ((0, 0, 0), (2, 1, 2)),
            &[],
            "https://github.com/advisories/GHSA-ff64-7w26-62rf",
        ),
        Advisory::new(
            "GHSA-jh7p-qr78-84p7",
            "a repository's environment settings used before trust",
            ((0, 0, 0), (2, 0, 65)),
            &[],
            "https://github.com/advisories/GHSA-jh7p-qr78-84p7",
        ),
        Advisory::new(
            "GHSA-4fgq-fpq9-mr3g",
            "commands run before the startup trust dialog",
            ((0, 0, 0), (1, 0, 111)),
            &[],
            "https://github.com/advisories/GHSA-4fgq-fpq9-mr3g",
        ),
        Advisory::new(
            "GHSA-5hhx-v7f6-x7gv",
            "commands run before the startup trust dialog",
            ((0, 0, 0), (1, 0, 39)),
            &[],
            "https://github.com/advisories/GHSA-5hhx-v7f6-x7gv",
        ),
        Advisory::new(
            "GHSA-x5gv-jw7f-j6xj",
            "a permissive default allowlist reads files and sends them out",
            ((0, 0, 0), (1, 0, 4)),
            &[],
            "https://github.com/advisories/GHSA-x5gv-jw7f-j6xj",
        ),
    ],
};

#[cfg(test)]
mod tests {
    use super::{ADVISORIES, Platform};
    use crate::FailState;

    /// On native Windows a hook's block holds without Git Bash only from the
    /// newest of the changelog's fixes, which strict mode waits for (ADR-176);
    /// the flag is written from the version that reads it, there too.
    #[test]
    fn windows_trusts_a_later_version_than_the_one_that_reads_the_flag() {
        let facts = &super::super::SPEC.hook_failure;
        let hook_fixes = ADVISORIES.list.iter().filter(|a| a.source == super::CHANGELOG);
        let fixed = hook_fixes.map(|a| a.fixed).max().unwrap();
        assert_eq!(facts.state(Platform::Windows), FailState::ClosedFrom(fixed));
        let flag = facts.flag_since().unwrap();
        assert_eq!(facts.state(Platform::Linux), FailState::ClosedFrom(flag));
        assert!(flag < fixed);
    }
}
