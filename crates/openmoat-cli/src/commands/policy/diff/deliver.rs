//! `openmoat policy check-diff --deliver <file>` (ADR-153 decision 9): the
//! merge check's result sent to OpenMoat Cloud from CI.
//!
//! A CI job is no enrolled machine: it has no state directory, no machine
//! token and no organisation key. It reads a delivery file of
//! `delivery.yaml`'s shape from the repository, which is reviewed as any
//! change to the workflow is (with `--base`, a relative path is read as the
//! base revision has it, so the change under review cannot turn sending on
//! or send the token elsewhere), and sends only when that file's Cloud sink
//! lists `check_diff` in `share:`. The token and the repository key come from
//! the CI's secret store as environment variables ([`TOKEN_ENV`],
//! [`REPOSITORY_KEY_ENV`]). The repository key makes the `RepositoryHash` a
//! machine makes for the same `origin` remote (`delivery/to_cloud.rs`), and
//! nothing else: CI never holds the organisation key.
//!
//! What is sent: the counts per verdict, the widenings, the rule ids and how
//! often each fired, the policy file's SHA-256 and the time. Never a file
//! name, a line or a reason. The request goes through the client every other
//! Cloud request uses (`cloud/endpoint.rs`): https only, plain http to this
//! machine only in a debug build, a timeout on every step. Whatever becomes
//! of it, check-diff's exit code stays its own.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context as _, Result, bail, ensure};
use openmoat_core::rule_id::DIFF_WIDENS;
use openmoat_protocol::Group;
use openmoat_protocol::ids::{RuleId, Sha256Hex};
use openmoat_protocol::report::{CheckDiffReport, RuleCount, Since};
use openmoat_protocol::repository::{RepositoryHash, RepositoryKey};
use openmoat_proxy::Endpoint;
use zeroize::Zeroizing;

use super::gate::{Finding, Level};
use crate::cloud::{Failure, HttpEndpoint};
use crate::home::Home;

/// The variable holding the token CI sends with: one the organisation made
/// for CI in Cloud, kept in the CI's secret store.
pub const TOKEN_ENV: &str = "OPENMOAT_CLOUD_TOKEN";

/// The variable holding the repository key (ADR-153 decision 6) as 64 hex
/// digits, kept in the CI's secret store next to the token.
pub const REPOSITORY_KEY_ENV: &str = "OPENMOAT_CLOUD_REPOSITORY_KEY";

/// At most this much of the delivery file is read.
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// Where the result goes and what it is sent and made with. `Debug` names
/// no secret.
pub struct Target {
    api: Endpoint,
    token: Zeroizing<String>,
    key: RepositoryKey,
}

impl std::fmt::Debug for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Target")
            .field("api", &self.api)
            .finish_non_exhaustive()
    }
}

/// Send `findings`, checked under the policy whose text has SHA-256
/// `policy_sha256`, as `file` says: the one line to print on stderr, whether
/// it was sent or not. `at_base` is the file as `--base` has it, when the
/// check read it there; otherwise the file is read from disk. Never an
/// error: delivery does not change the check.
pub fn run(
    file: &Path,
    at_base: Option<Result<String, String>>,
    findings: &[Finding],
    policy_sha256: &str,
) -> String {
    let env = |name: &str| std::env::var(name).ok();
    match deliver(file, at_base, findings, policy_sha256, &env) {
        Ok(()) => "openmoat: check-diff result sent to OpenMoat Cloud".to_owned(),
        Err(error) => {
            let why = format!("{error:#}").replace(['\r', '\n'], " ");
            format!("openmoat: check-diff result not sent to OpenMoat Cloud: {why}")
        }
    }
}

fn deliver(
    file: &Path,
    at_base: Option<Result<String, String>>,
    findings: &[Finding],
    policy_sha256: &str,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<()> {
    let text = match at_base {
        Some(Ok(text)) => {
            ensure!(
                u64::try_from(text.len()).is_ok_and(|n| n <= MAX_FILE_BYTES),
                "{} is larger than {} KiB",
                file.display(),
                MAX_FILE_BYTES / 1024
            );
            text
        }
        Some(Err(why)) => bail!(why),
        None => read_file(file)?,
    };
    let user_home = crate::home::user_home()?;
    // File sources resolve as they would on a machine of this account; a
    // Cloud sink takes none.
    let target =
        target(&text, &Home::under(&user_home), env).with_context(|| file.display().to_string())?;
    let cwd = std::env::current_dir().context("reading the working directory")?;
    let remote = crate::project_settings::git_config::origin_url(&cwd, &user_home).context(
        "this repository has no `origin` remote, which is what its repository hash is made of",
    )?;
    let repository = RepositoryHash::of_remote(&target.key, &remote)
        .map_err(|_| anyhow::Error::msg("the `origin` remote names no host and path to hash"))?;
    let report = report(findings, repository, policy_sha256, crate::time::now_ms())?;
    let endpoint = HttpEndpoint::new(target.api)?;
    endpoint
        .check_diff(&target.token, &report)
        .map_err(|failure| match failure {
            Failure::TokenRefused => anyhow::Error::msg(format!(
                "HTTP 401: Cloud does not accept the token in {TOKEN_ENV}"
            )),
            other => anyhow::Error::msg(other.to_string()),
        })
}

/// The delivery file's text: a regular file, at most [`MAX_FILE_BYTES`].
fn read_file(file: &Path) -> Result<String> {
    let meta = std::fs::metadata(file).with_context(|| format!("reading {}", file.display()))?;
    ensure!(meta.is_file(), "{} is not a regular file", file.display());
    ensure!(
        meta.len() <= MAX_FILE_BYTES,
        "{} is larger than {} KiB",
        file.display(),
        MAX_FILE_BYTES / 1024
    );
    let bytes = std::fs::read(file).with_context(|| format!("reading {}", file.display()))?;
    String::from_utf8(bytes).with_context(|| format!("reading {} (must be UTF-8)", file.display()))
}

/// The Cloud sink of the delivery file `text` that lists `check_diff`, with
/// the token and the repository key from `env`. The file is checked first:
/// one that does not list `check_diff` reads no variable and sends nothing.
fn target(text: &str, home: &Home, env: &dyn Fn(&str) -> Option<String>) -> Result<Target> {
    let config = crate::delivery::config_parse(text, home)?;
    let mut listing = config.sinks.iter().filter(|sink| {
        sink.cloud
            .as_ref()
            .is_some_and(|cloud| cloud.share.has(Group::CheckDiff))
    });
    let Some(sink) = listing.next() else {
        bail!("no Cloud sink in it lists `check_diff` in `share:`, so nothing is sent");
    };
    ensure!(
        listing.next().is_none(),
        "more than one Cloud sink lists `check_diff`; CI sends to one, with one token"
    );
    let token = Zeroizing::new(env(TOKEN_ENV).unwrap_or_default().trim().to_owned());
    ensure!(
        !token.is_empty(),
        "{TOKEN_ENV} is not set: give it the CI token from your CI's secret store"
    );
    ensure!(
        token.bytes().all(|b| b.is_ascii_graphic()),
        "{TOKEN_ENV} holds a space or a character a header cannot carry"
    );
    let key_hex = Zeroizing::new(env(REPOSITORY_KEY_ENV).unwrap_or_default());
    ensure!(
        !key_hex.trim().is_empty(),
        "{REPOSITORY_KEY_ENV} is not set: give it the repository key from your CI's secret store"
    );
    // The value is never repeated in the message: it is a secret.
    let key = RepositoryKey::from_hex(&key_hex).map_err(|_| {
        anyhow::Error::msg(format!(
            "{REPOSITORY_KEY_ENV} is not a repository key: 64 hex digits"
        ))
    })?;
    Ok(Target {
        api: sink.endpoint.clone(),
        token,
        key,
    })
}

/// The result of `findings` as Cloud is sent it: the count per verdict, the
/// count of widenings, each rule id with the number of findings it is on,
/// and nothing else of a finding. A rule id the protocol's shape refuses is
/// left out, never sent changed.
pub fn report(
    findings: &[Finding],
    repository: RepositoryHash,
    policy_sha256: &str,
    ts_ms: i64,
) -> Result<CheckDiffReport> {
    let (mut deny, mut review, mut widens) = (0u32, 0u32, 0u32);
    let mut rules: BTreeMap<&str, u32> = BTreeMap::new();
    for finding in findings {
        match finding.level {
            Level::Deny => deny = deny.saturating_add(1),
            Level::Review => review = review.saturating_add(1),
        }
        if finding.rules.iter().any(|rule| rule == DIFF_WIDENS) {
            widens = widens.saturating_add(1);
        }
        let named: BTreeSet<&str> = finding.rules.iter().map(String::as_str).collect();
        for rule in named {
            let count = rules.entry(rule).or_insert(0);
            *count = count.saturating_add(1);
        }
    }
    let rules = rules
        .into_iter()
        .filter_map(|(rule, count)| {
            Some(RuleCount {
                rule: RuleId::new(rule).ok()?,
                count,
            })
        })
        .collect();
    Ok(CheckDiffReport {
        v: <CheckDiffReport as Since>::SINCE,
        repository,
        ts_ms,
        policy_sha256: Sha256Hex::new(policy_sha256).map_err(anyhow::Error::msg)?,
        deny,
        review,
        widens,
        rules,
    })
}

#[cfg(test)]
mod tests;
