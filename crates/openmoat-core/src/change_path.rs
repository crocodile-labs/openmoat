//! What the policy says about writing a path of a repository (ADR-050): the
//! path decisions `openmoat policy check-diff` and `openmoat policy
//! check-repo` share.
//!
//! Every path is decided by the engine as an `fs.write` inside a project,
//! with session taint set as after reading untrusted content: a change or a
//! repository under review is content nobody on this machine wrote. So the
//! default policy's `deny` rules (`kernel-self`, `secrets-paths`) give `deny`,
//! and its `review` rules and the files session taint protects (CI, hooks,
//! build and package files, agent settings) give `review`. No path list lives
//! here.

use crate::finding::{Finding, Level};
use crate::policy::PolicyError;
use crate::rule_id::SESSION_TAINT;
use crate::{Action, CompiledPolicy, Decision, EvalContext, NoResolver, Policy, Taint};

/// Where the repository is placed for the engine. Not a real directory: no
/// file is read, and it is outside any home so no `~/` rule meets it.
pub const ROOT: &str = "/openmoat-diff/repo";
const HOME: &str = "/openmoat-diff/home";

/// What the untrusted content of every change is, in the engine's taint.
const UNTRUSTED: &str = "the change under review";

/// Where a path of the repository lands.
#[derive(Debug, PartialEq, Eq)]
pub enum Placed {
    /// Inside the repository, `/`-separated with `.` and `..` collapsed.
    Inside(String),
    /// Absolute, or above the repository root.
    Outside,
}

/// `raw` taken from the directory `dir` of the repository (`""` for the
/// root). `\` counts as a separator too, as on Windows.
#[must_use]
pub fn place(raw: &str, dir: &str) -> Placed {
    let unified = raw.replace('\\', "/");
    let drive = unified.as_bytes().get(1) == Some(&b':');
    if unified.starts_with('/') || drive {
        return Placed::Outside;
    }
    let mut segments: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    for segment in unified.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                if segments.pop().is_none() {
                    return Placed::Outside;
                }
            }
            name => segments.push(name),
        }
    }
    Placed::Inside(segments.join("/"))
}

/// `path` as Windows opens it: each name without trailing dots and spaces,
/// which NTFS drops (`.github./workflows` is `.github/workflows`).
fn windows_spelling(path: &str) -> String {
    path.split('/')
        .map(|s| s.trim_end_matches(['.', ' ']))
        .map(|s| if s.is_empty() { "_" } else { s })
        .collect::<Vec<_>>()
        .join("/")
}

/// The policy compiled for deciding the paths of a repository.
#[derive(Debug)]
pub struct PathDecider<'p> {
    policy: CompiledPolicy<'p>,
}

impl<'p> PathDecider<'p> {
    /// File paths compare without letter case: a change merged here may be
    /// checked out on macOS or Windows, where `.Claude/Settings.json` is
    /// `.claude/settings.json`.
    ///
    /// # Errors
    /// The policy does not compile.
    pub fn new(policy: &'p Policy) -> Result<Self, PolicyError> {
        let ctx = EvalContext {
            home: HOME.to_owned(),
            project: Some(ROOT.to_owned()),
            real_home: None,
            real_project: None,
            moved_dirs: Vec::new(),
            cwd: ROOT.to_owned(),
            case_insensitive_paths: true,
        };
        Ok(Self {
            policy: CompiledPolicy::compile(policy, &ctx)?,
        })
    }

    /// The compiled policy, placed at [`ROOT`].
    #[must_use]
    pub fn policy(&self) -> &CompiledPolicy<'p> {
        &self.policy
    }

    /// The engine's decision for writing `path` (and its Windows spelling), as
    /// a finding on `shown`; `via` names the link it is reached through.
    #[must_use]
    pub fn decided(&self, shown: &str, path: &str, via: Option<&str>) -> Option<Finding> {
        let mut decision = self.write(path);
        let windows = windows_spelling(path);
        if windows != path {
            let other = self.write(&windows);
            if other.verdict > decision.verdict {
                decision = other;
            }
        }
        let level = Level::of(decision.verdict)?;
        // Session taint's reason speaks of a session; for a change, say what it means.
        let tainted = decision.rules.iter().any(|r| r == SESSION_TAINT);
        let reasons = decision
            .reasons
            .iter()
            .map(|reason| {
                let reason = if tainted && reason.contains(UNTRUSTED) {
                    "CI, a build or test tool, a commit hook or an AI agent runs or reads this \
                     file later"
                        .to_owned()
                } else {
                    reason.replace(&format!("{ROOT}/"), "")
                };
                match via {
                    Some(target) => format!("through the link to {target}: {reason}"),
                    None => reason,
                }
            })
            .collect();
        Some(Finding {
            level,
            path: shown.to_owned(),
            line: None,
            rules: decision.rules,
            reasons,
        })
    }

    fn write(&self, path: &str) -> Decision {
        let action = Action::FsWrite {
            path: format!("{ROOT}/{path}"),
        };
        let taint = Taint {
            secrets: Vec::new(),
            untrusted: Some(UNTRUSTED.to_owned()),
            ..Taint::default()
        };
        let decision = self.policy.decide(&action);
        self.policy
            .with_taint(decision, &action, &NoResolver, &taint)
    }
}
