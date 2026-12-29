//! What a newer bundle no longer holds of the installed one (ADR-177
//! decision 6), told from the two bundles alone.
//!
//! Patterns are compared as text and rules one to one, so a rule rewritten to
//! mean the same counts as gone: the answer may be wrong only on the safe
//! side. Every type is taken apart without `..`: a field added to one does
//! not compile here until it is ranked.

use std::collections::BTreeSet;

use openmoat_core::{Kind, RepoPolicy, RequestEntry, Require, RequiredLevel, RuleGroup};
use openmoat_hosts::Host;

use crate::team::{Manifest, RuleFile};

/// A bundle: its manifest and rule files.
pub type Of<'a> = (&'a Manifest, &'a [RuleFile]);

/// What `was` holds and `now` does not, one line each; empty when `now` is at
/// least as strict.
pub fn lost(was: Of<'_>, now: Of<'_>) -> Vec<String> {
    let mut lost = manifest(was.0, now.0);
    let (old, new) = (Rules::of(was.1), Rules::of(now.1));
    let gone = |kind: &'static str, (file, group): &(&str, &RuleGroup)| {
        format!("{kind} rule `{file}:{}`", group.id)
    };
    for rule in &old.deny {
        if !new.deny.iter().any(|(_, by)| holds(by, rule.1)) {
            lost.push(gone("deny", rule));
        }
    }
    for rule in &old.review {
        if !(new.review.iter().chain(&new.deny)).any(|(_, by)| holds(by, rule.1)) {
            lost.push(gone("review", rule));
        }
    }
    for entry in &old.requests {
        lost.extend(requests(entry, &new.requests));
    }
    lost.extend(levels(&old.require, &new.require));
    lost
}

/// The rules of every file of a bundle, each with its file's name.
#[derive(Default)]
struct Rules<'a> {
    deny: Vec<(&'a str, &'a RuleGroup)>,
    review: Vec<(&'a str, &'a RuleGroup)>,
    requests: Vec<&'a RequestEntry>,
    require: Vec<&'a Require>,
}

impl<'a> Rules<'a> {
    fn of(files: &'a [RuleFile]) -> Self {
        let mut all = Self::default();
        for file in files {
            let RepoPolicy {
                version: _,
                deny,
                // A bundle has none (`bundle::parse_rules`).
                allow: _,
                review,
                require,
                requests,
            } = &file.rules;
            let named = |groups: &'a [RuleGroup]| groups.iter().map(|g| (file.name.as_str(), g));
            all.deny.extend(named(deny));
            all.review.extend(named(review));
            all.requests.extend(requests);
            all.require.extend(require);
        }
        all
    }
}

fn manifest(was: &Manifest, now: &Manifest) -> Vec<String> {
    let Manifest {
        format: _,
        name: _,
        serial: _,
        // The files' contents are compared, not where they are.
        policy: _,
        packs: _,
        settings,
        require_hooks,
    } = was;
    let settings = settings
        .lost_in(&now.settings)
        .into_iter()
        .map(|key| format!("setting `{key}`"));
    let hooks = require_hooks
        .iter()
        .filter(|id| !now.require_hooks.contains(id))
        .map(|id| format!("`require_hooks` for `{id}`"));
    settings.chain(hooks).collect()
}

/// Whether `by` matches every call `rule` matches, and in every layer.
fn holds(by: &RuleGroup, rule: &RuleGroup) -> bool {
    let RuleGroup {
        // Words for people.
        id: _,
        reason: _,
        title: _,
        why: _,
        // Read by kind, below.
        shell: _,
        fs_read: _,
        fs_write: _,
        net: _,
        fetch: _,
        env_read: _,
        env_set: _,
        mcp: _,
        hook_only,
        when,
    } = rule;
    (*hook_only || !by.hook_only)
        && (by.when.is_empty() || by.when == *when)
        && Kind::ALL
            .into_iter()
            .all(|kind| covers(by.patterns(kind), rule.patterns(kind)))
}

/// Whether `by` lists every pattern of `patterns` and no exception of its
/// own: any `!` pattern that matches takes a call out of a list, wherever it
/// stands in it.
fn covers(by: &[String], patterns: &[String]) -> bool {
    let (exceptions, positive): (BTreeSet<&String>, BTreeSet<&String>) =
        patterns.iter().partition(|p| p.starts_with('!'));
    // A list of exceptions alone matches nothing.
    positive.is_empty()
        || (positive.iter().all(|p| by.contains(p))
            && by
                .iter()
                .filter(|p| p.starts_with('!'))
                .all(|p| exceptions.contains(p)))
}

/// The requests `entry` refuses that no entry for its host in `now` does.
fn requests(entry: &RequestEntry, now: &[&RequestEntry]) -> Vec<String> {
    let RequestEntry {
        id: _,
        host,
        // A bundle has none (`RepoPolicy::parse`).
        allow: _,
        deny,
        hook_only,
    } = entry;
    deny.iter()
        .filter(|request| {
            !now.iter().any(|by| {
                by.host == *host && (*hook_only || !by.hook_only) && by.deny.contains(request)
            })
        })
        .map(|request| format!("request rule `{request}` for {host}"))
        .collect()
}

/// The agents, and programs that are none, whose least level is lower, and
/// whether `openmoat run` may start with less. By agent, not by line: an
/// agent's own level stands in place of its file's general one, so a line
/// more can ask for less.
fn levels(was: &[&Require], now: &[&Require]) -> Vec<String> {
    let least = |sections: &[&Require], agent: Option<&str>| -> Option<RequiredLevel> {
        sections.iter().filter_map(|r| r.for_agent(agent)).max()
    };
    let mut lost: Vec<String> = std::iter::once(None)
        .chain(Host::ALL.iter().map(|host| Some(host.id())))
        .filter_map(|agent| {
            let level = least(was, agent)?;
            (least(now, agent) < Some(level)).then(|| {
                format!(
                    "required level `{}` for {}",
                    level.as_str(),
                    agent.map_or("other programs".to_owned(), |id| format!("`{id}`"))
                )
            })
        })
        .collect();
    let runs = |sections: &[&Require]| {
        sections.iter().any(|section| {
            let Require {
                protection: _,
                run,
                agents: _,
            } = section;
            run.is_some()
        })
    };
    if runs(was) && !runs(now) {
        lost.push("`require.run: full-boundary`".to_owned());
    }
    lost
}

#[cfg(test)]
mod tests;
