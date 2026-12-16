//! What a change touches that the policy protects (ADR-050).
//!
//! Every path a change writes (added, edited, deleted, renamed from or to) is
//! decided by the core engine as an `fs.write` inside a project, with session
//! taint set as after reading untrusted content: a pull request is content
//! nobody on this machine wrote. So the default policy's `deny` rules
//! (`kernel-self`, `secrets-paths`) give `deny`, and its `review` rules and the
//! files session taint protects (CI, hooks, build and package files, agent
//! settings) give `review`. No path list lives here.
//!
//! On top of the engine, what only a diff shows: a path that leaves the
//! repository, a symbolic link and where it points, a submodule, a change to
//! the policy files the check itself read, and added lines holding a known
//! token shape (`openmoat_audit::token_shape`, the push check's scanner).
//!
//! And what the added lines do (ADR-055, `content.rs`): the core's content
//! checks, at the levels the policy's `check_diff.levels` sets.

use anyhow::Result;
use openmoat_core::change_path::{PathDecider, Placed, place};
use openmoat_core::diffscan::Settings;
use openmoat_core::rule_id::{
    DIFF_LINK, DIFF_PATH, DIFF_POLICY, DIFF_SECRET, DIFF_SUBMODULE, DIFF_UNCHECKED, DIFF_WIDENS,
};
use openmoat_core::{CompiledPolicy, Policy};

pub use openmoat_core::finding::{Finding, Level};

use super::parse::FileChange;

mod content;

/// git's modes for a symbolic link and a submodule.
const LINK_MODE: &str = "120000";
const SUBMODULE_MODE: &str = "160000";

/// The policy compiled for checking changes, and the repository paths of the
/// policy files the check read, whose change it reports.
pub struct Gate<'p> {
    paths: PathDecider<'p>,
    policy_files: Vec<String>,
    /// The policy's `check_diff:` section.
    settings: Option<&'p Settings>,
}

impl<'p> Gate<'p> {
    pub fn new(policy: &'p Policy, policy_files: &[String]) -> Result<Self> {
        let policy_files = policy_files
            .iter()
            .filter_map(|p| match place(p, "") {
                Placed::Inside(p) => Some(p.to_lowercase()),
                Placed::Outside => None,
            })
            .collect();
        Ok(Self {
            paths: PathDecider::new(policy)?,
            policy_files,
            settings: policy.check_diff.as_ref(),
        })
    }

    /// Every finding of `files`, one per path and one per added line a check
    /// finds something on, in the order of the diff; new hosts last.
    pub fn check(&self, files: &[FileChange]) -> Vec<Finding> {
        let mut findings: Vec<Finding> = Vec::new();
        let mut add = |finding: Finding| openmoat_core::finding::add(&mut findings, finding);
        for file in files {
            for path in file.paths() {
                self.path_findings(path).into_iter().for_each(&mut add);
            }
            self.mode_findings(file).into_iter().for_each(&mut add);
            secret_findings(file).into_iter().for_each(&mut add);
            content::findings(self.settings, file)
                .into_iter()
                .for_each(&mut add);
        }
        content::host_findings(self.policy(), self.settings, files)
            .into_iter()
            .for_each(&mut add);
        findings
    }

    fn path_findings(&self, raw: &str) -> Vec<Finding> {
        let path = match place(raw, "") {
            Placed::Inside(path) if !path.is_empty() && !path.contains('\0') => path,
            _ => {
                return vec![Finding::new(
                    Level::Deny,
                    raw,
                    DIFF_PATH,
                    "the path leaves the repository or is not a file name git checks out"
                        .to_owned(),
                )];
            }
        };
        let mut findings = Vec::new();
        if let Some(finding) = self.paths.decided(raw, &path, None) {
            findings.push(finding);
        }
        if self.policy_files.contains(&path.to_lowercase()) {
            findings.push(Finding::new(
                Level::Review,
                raw,
                DIFF_POLICY,
                "changes a policy file this check reads; checked from git, the check reads \
                 the base revision's copy, so the change applies only once it is merged"
                    .to_owned(),
            ));
        }
        findings
    }

    fn policy(&self) -> &CompiledPolicy<'p> {
        self.paths.policy()
    }

    /// A symbolic link (and what it points to) or a submodule the change adds or changes.
    fn mode_findings(&self, file: &FileChange) -> Vec<Finding> {
        let mut findings = Vec::new();
        let Some(shown) = file.new.as_deref().or(file.old.as_deref()) else {
            return findings;
        };
        let modes = [file.old_mode.as_deref(), file.new_mode.as_deref()];
        if modes.contains(&Some(SUBMODULE_MODE)) {
            findings.push(Finding::new(
                Level::Review,
                shown,
                DIFF_SUBMODULE,
                "changes a submodule: the commit it points to is not in this diff, and its \
                 code was not checked"
                    .to_owned(),
            ));
        }
        let Some(new) = file.new.as_deref() else {
            return findings;
        };
        if file.new_mode.as_deref() != Some(LINK_MODE) {
            return findings;
        }
        let Some((_, target)) = file.added.first() else {
            findings.push(Finding::new(
                Level::Review,
                new,
                DIFF_LINK,
                "makes a symbolic link whose target the diff does not show".to_owned(),
            ));
            return findings;
        };
        let dir = new.rsplit_once('/').map_or("", |(dir, _)| dir);
        let reason = match place(target, dir) {
            Placed::Inside(inside) => {
                findings.extend(self.paths.decided(new, &inside, Some(target)));
                format!(
                    "makes a symbolic link to {target}: what later reads or writes {new} \
                     reaches that file instead"
                )
            }
            Placed::Outside => format!(
                "makes a symbolic link to {target}, outside the repository: what later reads \
                 or writes {new} reaches a file of the machine it is checked out on"
            ),
        };
        findings.push(Finding::new(Level::Review, new, DIFF_LINK, reason));
        findings
    }
}

/// Each added line of `file` that holds a known token shape. The value is never named.
fn secret_findings(file: &FileChange) -> Vec<Finding> {
    let Some(path) = file.new.as_deref() else {
        return Vec::new();
    };
    file.added
        .iter()
        .filter_map(|(line, text)| {
            let shape = openmoat_audit::token_shape(text)?;
            Some(Finding {
                line: Some(*line),
                ..Finding::new(
                    Level::Deny,
                    path,
                    DIFF_SECRET,
                    format!(
                        "adds {shape}; the change already published it to whoever can read it, \
                         so revoke it and remove it from the commits"
                    ),
                )
            })
        })
        .collect()
}

/// The finding for a diff that was not read in full.
pub fn unchecked(why: String) -> Finding {
    Finding::new(Level::Review, "", DIFF_UNCHECKED, why)
}

/// Most widenings listed as findings of their own; the rest are counted.
const WIDENINGS_LISTED: usize = 20;

/// What a change to the policy files at `path` widens (ADR-111): a `deny`
/// finding per case that moves toward allow and per setting that widens, a
/// `review` one per setting changed in a way the check does not rank.
pub fn widenings(path: &str, report: &openmoat_core::widen::Report) -> Vec<Finding> {
    use openmoat_core::widen::Effect;
    let rules = |r: &[String]| {
        if r.is_empty() {
            String::new()
        } else {
            format!(" ({})", r.join(", "))
        }
    };
    let mut out: Vec<Finding> = report
        .widenings
        .iter()
        .take(WIDENINGS_LISTED)
        .map(|w| {
            let why = format!(
                "the changed policy widens {}: {}{} → {}{}",
                w.case,
                w.before.as_str(),
                rules(&w.before_rules),
                w.after.as_str(),
                rules(&w.after_rules)
            );
            Finding::new(Level::Deny, path, DIFF_WIDENS, why)
        })
        .collect();
    if let Some(more) = report
        .widenings
        .len()
        .checked_sub(WIDENINGS_LISTED)
        .filter(|n| *n > 0)
    {
        let why = format!(
            "the changed policy widens {more} more cases; `openmoat policy diff OLD NEW --widen` \
             lists them"
        );
        out.push(Finding::new(Level::Deny, path, DIFF_WIDENS, why));
    }
    for change in &report.settings {
        let level = match change.effect {
            Effect::Widens => Level::Deny,
            Effect::Unchecked => Level::Review,
            Effect::Narrows => continue,
        };
        let why = format!(
            "the changed policy changes {}: {}",
            change.setting, change.what
        );
        out.push(Finding::new(level, path, DIFF_WIDENS, why));
    }
    out
}

#[cfg(test)]
pub(super) fn placed_inside(raw: &str, dir: &str) -> Option<String> {
    match place(raw, dir) {
        Placed::Inside(p) => Some(p),
        Placed::Outside => None,
    }
}
