use openmoat_core::rule_id::PROTECTION_REQUIRED;
use openmoat_core::{Policy, RequiredBy, RequiredLevel, Verdict};
use openmoat_hosts::Host;

use super::*;

/// A host OpenMoat writes no OS sandbox for, on every OS.
fn hook_only_host() -> Host {
    Host::ALL
        .into_iter()
        .find(|h| h.spec().sandbox.is_none())
        .unwrap()
}

#[test]
fn levels_meet_what_they_include() {
    use RequiredLevel::{HookAndOsSandbox, HookOnly, OpenmoatRun};
    assert!(Level::HookAndOsSandbox.meets(HookAndOsSandbox));
    assert!(Level::HookAndOsSandbox.meets(HookOnly));
    assert!(Level::HookOnly.meets(HookOnly));
    assert!(!Level::HookOnly.meets(HookAndOsSandbox));
    for none in [Level::NotProtected, Level::NotSetUp, Level::NotFound] {
        assert!(!none.meets(HookOnly), "{none:?}");
        assert!(!none.meets(HookAndOsSandbox), "{none:?}");
    }
    // No level an agent has outside a run is being inside one.
    assert!(!Level::HookAndOsSandbox.meets(OpenmoatRun));
    assert!(!Level::HookOnly.meets(OpenmoatRun));
}

/// `openmoat-run` names `openmoat run` for each agent one can start, with the
/// agent's own sandbox off where it has one, and the policy's change for the rest.
#[test]
fn openmoat_run_asks_for_a_run_and_nothing_else() {
    let run_only = asked(RequiredLevel::OpenmoatRun, RequiredBy::Policy);
    for host in Host::EVERY {
        for level in [Level::HookOnly, Level::HookAndOsSandbox] {
            let (what, fix) = missing(host, level, &run_only).unwrap();
            assert!(what.contains("inside `openmoat run`"), "{host:?}: {what}");
            let startable = os_sandbox::run_refuses(host).is_none();
            assert_eq!(fix.starts_with("start "), startable, "{host:?}: {fix}");
            let own = startable && host.spec().sandbox.is_some();
            assert_eq!(fix.contains("its own sandbox off"), own, "{host:?}: {fix}");
        }
    }
}

#[test]
fn nothing_required_reads_no_level_and_keeps_the_decision() {
    let policy = Policy::parse("version: 1\n").unwrap();
    let got = unmet(&policy, hook_only_host(), || {
        panic!("the level is read only when a level is required")
    });
    assert_eq!(got, None);
}

#[test]
fn below_the_level_is_a_deny_that_names_what_is_missing_and_the_fix() {
    let host = hook_only_host();
    let policy =
        Policy::parse("version: 1\nrequire:\n  protection: hook-and-os-sandbox\n").unwrap();
    let d = unmet(&policy, host, || Level::HookOnly).unwrap();
    assert_eq!(d.verdict, Verdict::Deny);
    assert_eq!(d.rules, [PROTECTION_REQUIRED]);
    let reason = &d.reasons[0];
    for part in [
        "your policy requires hook + OS sandbox for ",
        host.display_name(),
        "this call has hook only: ",
        "to meet it, ",
    ] {
        assert!(reason.contains(part), "{part:?} in {reason}");
    }
    // The hook alone meets a `hook-only` requirement.
    let policy = Policy::parse("version: 1\nrequire:\n  protection: hook-only\n").unwrap();
    assert_eq!(unmet(&policy, host, || Level::HookOnly), None);
    // and the sandbox meets both
    let policy =
        Policy::parse("version: 1\nrequire:\n  protection: hook-and-os-sandbox\n").unwrap();
    assert_eq!(unmet(&policy, host, || Level::HookAndOsSandbox), None);
}

#[test]
fn an_agents_own_level_is_the_one_its_calls_are_held_to() {
    let host = hook_only_host();
    let yaml = format!(
        "version: 1\nrequire:\n  protection: hook-and-os-sandbox\n  agents:\n    {}: hook-only\n",
        host.id()
    );
    let policy = Policy::parse(&yaml).unwrap();
    assert_eq!(unmet(&policy, host, || Level::HookOnly), None);
    let other = Host::ALL.into_iter().find(|h| *h != host).unwrap();
    assert!(unmet(&policy, other, || Level::HookOnly).is_some());
}

/// `level`, asked for by `by`.
fn asked(level: RequiredLevel, by: RequiredBy) -> Requirement {
    Requirement { level, by }
}

/// The step fits the host: `openmoat run` only where it can start the host,
/// and otherwise the change of whoever set the level.
#[test]
fn the_fix_fits_why_the_sandbox_is_missing() {
    let sources = [
        (RequiredBy::Policy, "`openmoat policy edit`"),
        (
            RequiredBy::Repository,
            "whoever maintains the repository policy",
        ),
        (
            RequiredBy::Pack("cloud".into()),
            "whoever maintains the policy pack `cloud`",
        ),
        (
            RequiredBy::Pack("team:acme".into()),
            "whoever maintains the team bundle `acme`",
        ),
    ];
    for host in Host::EVERY {
        if super::super::writes_sandbox(host) {
            continue;
        }
        let startable = os_sandbox::run_refuses(host).is_none();
        for (by, changed_by) in &sources {
            let required = asked(RequiredLevel::HookAndOsSandbox, by.clone());
            let (what, fix) = missing(host, Level::HookOnly, &required).unwrap();
            assert_eq!(
                fix.contains("with `openmoat run"),
                startable,
                "{host:?}: {fix}"
            );
            assert_eq!(fix.contains(changed_by), !startable, "{host:?}: {fix}");
            if let openmoat_hosts::RunFacts::Unknown { why } = host.spec().run
                && host.spec().sandbox.is_none()
            {
                assert!(!startable, "{host:?}");
                let no_system = crate::commands::run_unavailable().is_some();
                assert!(no_system || what.contains(why), "{host:?}: {what}");
            }
        }
    }
    let host = hook_only_host();
    let sandbox = asked(RequiredLevel::HookAndOsSandbox, RequiredBy::Policy);
    let hook = asked(RequiredLevel::HookOnly, RequiredBy::Policy);
    if let Some(sandboxed) = Host::ALL
        .into_iter()
        .find(|h| super::super::writes_sandbox(*h))
    {
        let (_, fix) = missing(sandboxed, Level::HookOnly, &sandbox).unwrap();
        assert_eq!(fix, "run `openmoat sandbox sync` in your terminal");
    }
    let (_, fix) = missing(host, Level::NotSetUp, &hook).unwrap();
    assert_eq!(fix, format!("run `openmoat init --hosts {}`", host.id()));
    assert_eq!(missing(host, Level::HookOnly, &hook), None);
}

#[test]
fn the_shown_requirement_names_its_source() {
    let host = hook_only_host();
    let requirement = Requirement {
        level: RequiredLevel::HookAndOsSandbox,
        by: RequiredBy::Pack("team".into()),
    };
    let never = || -> bool { panic!("the shim is read only when the level is not met") };
    let shown = Required::of(host, Level::HookOnly, &requirement, || false);
    assert!(!shown.met);
    assert_eq!(shown.by, "the policy pack `team`");
    assert_eq!(shown.label(), "hook + OS sandbox");
    assert!(shown.missing.is_some() && shown.fix.is_some());
    let met = Required::of(host, Level::HookAndOsSandbox, &requirement, never);
    assert!(met.met && met.missing.is_none() && met.fix.is_none());
    assert_eq!(by(&RequiredBy::Repository), "the repository policy");
}

/// A typo in an agent id would leave that agent's level out unseen.
#[test]
fn unknown_agent_ids_are_refused() {
    let typo = Policy::parse("version: 1\nrequire:\n  agents:\n    claude: hook-only\n").unwrap();
    let error = check_policy(&typo).unwrap_err().to_string();
    assert!(
        error.contains("`claude` is not an agent OpenMoat knows"),
        "{error}"
    );
    assert!(error.contains("claude-code"), "{error}");
    let known = format!(
        "version: 1\nrequire:\n  agents:\n    {}: hook-only\n",
        hook_only_host().id()
    );
    check_policy(&Policy::parse(&known).unwrap()).unwrap();
    // in a requirement merged in too
    let mut merged = Policy::parse("version: 1\n").unwrap();
    merged.add_requirement(RequiredBy::Repository, typo.require.as_ref().unwrap());
    assert!(check_policy(&merged).is_err());
}

/// Every deny names a step that is not one the block message never suggests.
#[test]
fn the_reason_suggests_no_way_past_the_check() {
    let policy =
        Policy::parse("version: 1\nrequire:\n  protection: hook-and-os-sandbox\n").unwrap();
    for host in Host::ALL {
        for level in [Level::HookOnly, Level::NotProtected, Level::NotSetUp] {
            let Some(d) = unmet(&policy, host, || level) else {
                continue;
            };
            // The agent's name is no suggestion (`encode` is in `OpenCode`).
            let lower = d.reasons[0]
                .replace(host.display_name(), "<agent>")
                .replace(host.id(), "<id>")
                .to_lowercase();
            assert!(!lower.contains("without `openmoat run`"), "{lower}");
            for hint in openmoat_hosts::NEVER_SUGGESTED {
                assert!(!lower.contains(hint), "`{hint}` in {lower}");
            }
        }
    }
}

/// A shim meets a level the hook alone does not, and only for an agent whose
/// hook runs: `openmoat run` starts no other. The guard's answer for a call
/// outside a run stays the deny.
#[test]
fn a_shim_meets_the_level_in_reports_and_changes_no_call() {
    let host = hook_only_host();
    for level in [RequiredLevel::HookAndOsSandbox, RequiredLevel::OpenmoatRun] {
        let required = asked(level, RequiredBy::Policy);
        let shown = Required::of(host, Level::HookOnly, &required, || true);
        assert!(
            shown.met && shown.by_shim && shown.fix.is_none(),
            "{shown:?}"
        );
        assert!(shown.met_words().contains("through its shim"));
        let off = Required::of(host, Level::NotProtected, &required, || true);
        assert!(!off.met && !off.by_shim, "{off:?}");

        let yaml = format!("version: 1\nrequire:\n  protection: {}\n", level.as_str());
        let policy = Policy::parse(&yaml).unwrap();
        let denied = unmet(&policy, host, || Level::HookOnly).unwrap();
        assert_eq!(denied.verdict, Verdict::Deny);
    }
}
