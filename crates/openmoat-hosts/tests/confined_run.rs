//! The evidence a host spec records for a confined run of the real agent
//! (ADR-136), checked against the spec's other facts.

use openmoat_hosts::{Host, RunFacts, WeeklyRuns};

/// Every host, the installable ones and those that run another's hook.
const HOSTS: [Host; Host::EVERY.len()] = Host::EVERY;

/// The evidence that turns `init`'s sandboxed-start default to yes (ADR-136)
/// is a real run of the weekly job's confined step: only for a host `openmoat
/// run` is for (no sandbox of its own, its facts known, no port it serves,
/// which the step does not drive), only on runners a record of it runs on,
/// and always naming the run that passed.
#[test]
fn confined_run_evidence_names_a_run_on_the_hosts_own_runners() {
    for host in HOSTS {
        let spec = host.spec();
        let evidence = spec.weekly.confined_run_checked;
        if evidence.runners.is_empty() {
            assert!(evidence.run.is_none(), "{host:?}: a run with no runner");
            continue;
        }
        assert!(
            evidence.run.is_some_and(|r| r.contains("/actions/runs/")),
            "{host:?}: evidence names the run that passed"
        );
        assert!(spec.sandbox.is_none(), "{host:?}: has a sandbox of its own");
        assert!(spec.run_listen.is_none(), "{host:?}: serves a port");
        assert!(matches!(spec.run, RunFacts::Known { .. }), "{host:?}");
        let WeeklyRuns::Runs(runs) = spec.weekly.runs else {
            panic!("{host:?}: evidence without a weekly record");
        };
        for runner in evidence.runners {
            assert!(
                runs.iter().any(|r| r.runners.contains(runner)
                    && r.proves.contains(&openmoat_hosts::Proves::HookFailure)),
                "{host:?}: no record that drives a model call runs on {runner:?}"
            );
        }
    }
}
