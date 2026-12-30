//! `openmoat policy check-diff` (ADR-050): what a change (a pull request, a
//! branch, any unified diff) does that the policy protects, before it is merged.
//!
//! Exit codes follow `policy check` (ADR-004): 0 nothing found, 2 something
//! the policy denies, 3 something only for review, 64 the change or a policy
//! could not be read. `--deliver <file>` sends the result's counts to
//! OpenMoat Cloud from CI (`deliver.rs`, ADR-153 decision 9) and never changes
//! the exit code.

mod deliver;
pub(super) mod output;
pub(super) mod source;

use anyhow::Result;

use openmoat_check::diff::{gate, parse};

use crate::cli::{CheckDiffArgs, DiffFormat};
use crate::exit::Code;
use gate::{Finding, Gate, Level};
use output::Report;

pub fn run(args: &CheckDiffArgs) -> Result<Code> {
    let input = match &args.base {
        Some(base) => source::from_git(
            base,
            args.head.as_deref().unwrap_or("HEAD"),
            args.policy.as_deref(),
            args.deliver.as_deref(),
        )?,
        None => source::from_stdin(args.policy.as_deref())?,
    };
    let gate = Gate::new(&input.policy, &input.policy_files)?;
    let mut findings = gate.check(&input.files);
    findings.extend(input.unchecked);
    if let Some((path, report)) = &input.widened {
        findings.extend(gate::widenings(path, report));
    }
    let report = Report::new(
        &findings,
        input.files.len(),
        &input.policy_source,
        input.repo_policy.as_deref(),
    );
    // Provenance notes (ADR-056): shown beside the report, never a verdict.
    let provenance = crate::provenance::review::section(
        args.base.as_deref(),
        args.head.as_deref(),
        args.provenance.level,
    );
    let format = args.format.unwrap_or_else(default_format);
    crate::provenance::review::write(format, &report, provenance.as_ref(), output::write)?;
    // After the report, and whatever becomes of it: delivery never changes
    // the exit code (ADR-153 decision 9).
    if let Some(file) = &args.deliver {
        let line = deliver::run(file, input.delivery, &findings, &input.policy_sha256);
        eprintln!("{line}");
    }
    Ok(exit_code(&findings))
}

/// 2 for a deny, 3 for only review, 0 for nothing found.
pub(super) fn exit_code(findings: &[Finding]) -> Code {
    match output::worst(findings) {
        Some(Level::Deny) => Code::Deny,
        Some(Level::Review) => Code::Review,
        None => Code::Ok,
    }
}

/// Workflow annotations when GitHub Actions runs the check, text otherwise.
pub(super) fn default_format() -> DiffFormat {
    if std::env::var_os("GITHUB_ACTIONS").is_some_and(|v| v == "true") {
        DiffFormat::Github
    } else {
        DiffFormat::Text
    }
}

#[cfg(test)]
mod tests;
