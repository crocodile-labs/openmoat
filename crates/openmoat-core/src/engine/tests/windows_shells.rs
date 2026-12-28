//! `with_windows_shells`: a line whose shell the host does not name, decided
//! by the shipped default policy in a Windows home.

use super::*;

/// The verdict of each of `lines` read as a POSIX line alone, and as every
/// Windows shell reads it.
fn verdicts<'l>(lines: &[&'l str]) -> Vec<(&'l str, Verdict, Decision)> {
    let policy = policy(crate::DEFAULT_POLICY);
    let ctx = EvalContext {
        home: "C:/Users/me".into(),
        project: Some("C:/Users/me/app".into()),
        cwd: "C:/Users/me/app".into(),
        case_insensitive_paths: true,
        ..ctx()
    };
    let posix = CompiledPolicy::compile(&policy, &ctx).unwrap();
    let every = CompiledPolicy::compile(&policy, &ctx)
        .unwrap()
        .with_windows_shells(true);
    lines
        .iter()
        .map(|line| {
            let action = shell(line);
            (*line, posix.decide(&action).verdict, every.decide(&action))
        })
        .collect()
}

#[test]
fn a_secret_or_a_home_named_as_any_windows_shell_names_it_is_denied() {
    for (rule, lines) in [
        (
            "secrets-paths",
            &[
                r"type C:\Users\me\.ssh\id_rsa",
                r"copy C:\Users\me\.ssh\id_rsa x.txt",
                r"findstr . C:\Users\me\.ssh\id_rsa",
                r"Get-Content $env:USERPROFILE\.ssh\id_rsa",
                r"Get-Content .\.env",
                r"type %USERPROFILE%\.ssh\id_rsa",
                r"type %HOMEDRIVE%%HOMEPATH%\.ssh\id_rsa",
                r"cmd /c type C:\Users\me\.ssh\id_rsa",
                r"type %USERPROFILE:~0%\.ssh\id_rsa",
                r"cd C:\Users\me&type .ssh\id_rsa",
                "cat ~/.ssh/id_rsa",
                "cat C:/Users/me/.ssh/id_rsa",
            ][..],
        ),
        (
            "destructive",
            &[
                r"del /s /q C:\Users\me",
                r"rmdir /s /q %USERPROFILE%",
                "Remove-Item -Recurse -Force ~",
                "rm -rf ~",
            ],
        ),
        (
            "env-secrets",
            &[
                "echo %GITHUB_TOKEN%",
                "echo $env:GITHUB_TOKEN",
                "echo $GITHUB_TOKEN",
            ],
        ),
    ] {
        for (line, _, every) in verdicts(lines) {
            assert_eq!(every.verdict, Verdict::Deny, "{line}: {every:?}");
            assert!(every.rules.iter().any(|r| r == rule), "{line}: {every:?}");
        }
    }
}

/// Daily work that reads the same in every shell keeps its verdict.
#[test]
fn a_line_every_shell_reads_alike_stays_allowed() {
    for (line, posix, every) in verdicts(&[
        "git status",
        "git diff --stat",
        r"git add src\main.rs",
        "git commit -m \"fix: 100% done\"",
        "git log --format=%h%n%an%ae%s",
        "npm test",
        "npm test 2>&1 | tail -20",
        "cargo test --workspace",
        "python -m pytest -q",
        "dotnet build",
        r"type src\main.rs",
        "cat README.md",
        "rg \"fn main\" src",
        "cd src && npm test",
        "cd src & npm test",
    ]) {
        assert_eq!(
            (posix, every.verdict),
            (Verdict::Allow, Verdict::Allow),
            "{line}: {every:?}"
        );
    }
}

/// A line only one of the shells reads is left to the agent, never allowed.
#[test]
fn a_line_one_shell_cannot_read_is_not_allowed() {
    for (line, posix, every) in verdicts(&[
        "ls -la",
        "find . -name \"*.ts\"",
        "rm -rf build",
        "Get-Content README.md",
    ]) {
        assert!(posix <= Verdict::Defer, "{line}");
        assert_eq!(every.verdict, Verdict::Defer, "{line}: {every:?}");
    }
}

/// After a `cd` to a variable the directory is not known: held, never allowed.
#[test]
fn a_secret_named_after_a_cmd_cd_to_a_variable_is_held() {
    for (line, _, every) in verdicts(&[r"cd %USERPROFILE% & type .ssh\id_rsa"]) {
        assert_eq!(every.verdict, Verdict::Review, "{line}: {every:?}");
    }
}
