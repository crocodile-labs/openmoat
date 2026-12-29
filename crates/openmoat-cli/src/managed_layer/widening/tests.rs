use std::fmt::Write as _;

use openmoat_core::Policy;

use super::*;
use crate::managed_layer::RULE_PREFIX;
use crate::team::{self, bundle};

const NOTHING: [&str; 0] = [];

/// A bundle of one rule file per text of `rules`, with `extra` manifest lines.
fn bundle(rules: &[&str], extra: &str) -> (Manifest, Vec<RuleFile>) {
    let sha = "0".repeat(64);
    let mut text = "format: openmoat-team-bundle-v1\nname: acme\nserial: 1\npacks:\n".to_owned();
    let mut files = Vec::new();
    for (n, rules) in rules.iter().enumerate() {
        let name = format!("f{n}");
        writeln!(
            text,
            "  - {{ name: {name}, path: {name}.yaml, sha256: '{sha}' }}"
        )
        .unwrap();
        let body = format!("version: 1\n{rules}\n");
        files.push(RuleFile {
            rules: bundle::parse_rules(&name, &body).unwrap(),
            text: body,
            name,
        });
    }
    let manifest = Manifest::parse(&format!("{text}{extra}")).unwrap();
    (manifest, files)
}

fn lost_between(was: &(Manifest, Vec<RuleFile>), now: &(Manifest, Vec<RuleFile>)) -> Vec<String> {
    lost((&was.0, &was.1), (&now.0, &now.1))
}

/// What going from the rule file `was` to `now` loses.
fn rules(was: &str, now: &str) -> Vec<String> {
    lost_between(&bundle(&[was], ""), &bundle(&[now], ""))
}

/// `now` holds all of `was`.
fn held(was: &str, now: &str) {
    assert_eq!(rules(was, now), NOTHING, "{was} -> {now}");
}

/// `now` lacks one thing of `was`, named with `what`.
fn gone(was: &str, now: &str, what: &str) {
    let lost = rules(was, now);
    assert!(
        lost.len() == 1 && lost[0].contains(what),
        "{was} -> {now}: {lost:?}"
    );
}

#[test]
fn a_deny_rule() {
    let was = "deny: [{ id: d, shell: ['make a', 'make b', '!make b x'] }]";
    held(was, was);
    // Another id, order, words and more patterns; an exception less.
    held(
        was,
        "deny: [{ id: e, why: w, title: t, reason: r, net: ['*'], shell: ['make c', 'make b', 'make a'] }]",
    );
    for (now, what) in [
        ("", "deny rule `f0:d`"),
        ("deny: [{ id: d, shell: ['make a'] }]", "deny rule `f0:d`"),
        // An exception more, before or after the pattern it takes from.
        (
            "deny: [{ id: d, shell: ['!make a z', 'make a', 'make b', '!make b x'] }]",
            "deny rule",
        ),
        // Split in two: the answer errs on the safe side.
        (
            "deny: [{ id: d, shell: ['make a'] }, { id: e, shell: ['make b', '!make b x'] }]",
            "deny rule",
        ),
        // A review is less than a deny.
        (
            "review: [{ id: d, shell: ['make a', 'make b', '!make b x'] }]",
            "deny rule",
        ),
        // The same text for another kind.
        (
            "deny: [{ id: d, mcp: ['make a', 'make b', '!make b x'] }]",
            "deny rule",
        ),
    ] {
        gone(was, now, what);
    }
}

/// An exception of one kind takes nothing from another, and one where the
/// installed rule listed nothing takes nothing from it.
#[test]
fn an_exception_counts_for_its_own_kind() {
    let was = "deny: [{ id: d, fs.read: ['/a/**', '!/a/b'], fs.write: ['/a/**'] }]";
    gone(
        was,
        "deny: [{ id: d, fs.read: ['/a/**', '!/a/b'], fs.write: ['/a/**', '!/a/b'] }]",
        "deny rule",
    );
    held(
        was,
        "deny: [{ id: d, fs.read: ['/a/**'], fs.write: ['/a/**'], net: ['*', '!x.test'] }]",
    );
}

#[test]
fn a_rule_the_hook_alone_applies() {
    let plain = "deny: [{ id: d, fs.read: ['/a'] }]";
    let hook_only = "deny: [{ id: d, fs.read: ['/a'], hook_only: true }]";
    gone(plain, hook_only, "deny rule");
    held(hook_only, plain);
    held(hook_only, hook_only);
}

#[test]
fn a_rule_with_conditions() {
    let when = |hosts: &str| {
        format!("deny: [{{ id: d, mcp: ['m__*'], when: [{{ arg: url, host_in: [{hosts}] }}] }}]")
    };
    let none = "deny: [{ id: d, mcp: ['m__*'] }]";
    held(&when("a.test"), none);
    held(&when("a.test"), &when("a.test"));
    gone(none, &when("a.test"), "deny rule");
    gone(&when("a.test"), &when("a.test, b.test"), "deny rule");
}

#[test]
fn a_review_rule() {
    let was = "review: [{ id: r, shell: ['make a'] }]";
    held(was, "review: [{ id: s, shell: ['make a', 'make b'] }]");
    held(was, "deny: [{ id: s, shell: ['make a'] }]");
    gone(was, "", "review rule `f0:r`");
    gone(
        was,
        "review: [{ id: r, shell: ['make a', '!make a x'] }]",
        "review rule",
    );
}

#[test]
fn a_request_rule() {
    let entry = |id: &str, host: &str, deny: &str, more: &str| {
        format!("requests: [{{ id: {id}, host: {host}, deny: [{deny}]{more} }}]")
    };
    let was = entry("a", "api.test", "'POST /x', 'PUT /x'", "");
    held(
        &was,
        &entry("b", "api.test", "'PUT /x', 'POST /x', 'GET /'", ""),
    );
    // Two entries for the host refuse what either does.
    held(
        &was,
        "requests: [{ id: a, host: api.test, deny: ['POST /x'] }, \
         { id: b, host: api.test, deny: ['PUT /x'] }]",
    );
    gone(&was, &entry("a", "api.test", "'POST /x'", ""), "`PUT /x`");
    assert_eq!(
        rules(&was, &entry("a", "b.test", "'POST /x', 'PUT /x'", "")).len(),
        2
    );
    let hook_only = entry("a", "api.test", "'POST /x', 'PUT /x'", ", hook_only: true");
    assert_eq!(rules(&was, &hook_only).len(), 2);
    held(&hook_only, &was);
}

#[test]
fn a_required_level() {
    let agent = Host::ALL[0].id();
    let all = "require: { protection: hook-and-os-sandbox }";
    held(all, "require: { protection: openmoat-run }");
    let others = Host::ALL.len() + 1;
    assert_eq!(
        rules(all, "require: { protection: hook-only }").len(),
        others
    );
    assert_eq!(rules(all, "").len(), others);
    // A line more asks less of its agent: its own level replaces the general.
    let lowered =
        format!("require: {{ protection: hook-and-os-sandbox, agents: {{ {agent}: hook-only }} }}");
    gone(all, &lowered, &format!("for `{agent}`"));
    held(&lowered, all);
    // Each agent's level spelled out leaves programs that are no agent.
    let each: Vec<String> = Host::ALL
        .iter()
        .map(|host| format!("{}: hook-and-os-sandbox", host.id()))
        .collect();
    gone(
        all,
        &format!("require: {{ agents: {{ {} }} }}", each.join(", ")),
        "for other programs",
    );
    gone("require: { run: full-boundary }", "", "require.run");

    // The strictest of every file counts.
    let was = bundle(&[all], "");
    assert_eq!(lost_between(&was, &bundle(&[&lowered, all], "")), NOTHING);
    assert_eq!(lost_between(&was, &bundle(&[&lowered, ""], "")).len(), 1);
}

/// A rule may move to another file of the bundle.
#[test]
fn a_rule_in_another_file() {
    let deny = "deny: [{ id: d, shell: ['make a'] }]";
    let moved = bundle(&["", deny], "");
    assert_eq!(lost_between(&bundle(&[deny], ""), &moved), NOTHING);
}

#[test]
fn a_setting_and_a_hook() {
    let settings = [
        ("sandbox.strict", "true"),
        ("sandbox.package_min_release_age_days", "7"),
        ("hooks.foreign", "hold"),
        ("unattended", "review"),
        ("mcp.trust_first_sight", "false"),
        ("mcp.allow_sampling", "false"),
    ];
    let lines = |without: Option<&str>| {
        settings
            .iter()
            .filter(|(key, _)| Some(*key) != without)
            .fold("settings:\n".to_owned(), |mut text, (key, value)| {
                writeln!(text, "  {key}: {value}").unwrap();
                text
            })
    };
    let all = bundle(&[""], &lines(None));
    assert_eq!(lost_between(&all, &all), NOTHING);
    for (key, _) in settings {
        let lost = lost_between(&all, &bundle(&[""], &lines(Some(key))));
        assert_eq!(lost, [format!("setting `{key}`")]);
    }
    let days = |n: u16| {
        let text = format!("settings: {{ sandbox.package_min_release_age_days: {n} }}\n");
        bundle(&[""], &text)
    };
    assert_eq!(lost_between(&days(7), &days(8)), NOTHING);
    assert_eq!(lost_between(&days(7), &days(6)).len(), 1);

    let (a, b) = (Host::ALL[0].id(), Host::ALL[1].id());
    let hooks = |ids: &str| bundle(&[""], &format!("require_hooks: [{ids}]\n"));
    assert_eq!(
        lost_between(&hooks(a), &hooks(&format!("{b}, {a}"))),
        NOTHING
    );
    let lost = lost_between(&hooks(&format!("{a}, {b}")), &hooks(b));
    assert_eq!(lost, [format!("`require_hooks` for `{a}`")]);
}

/// A fixed-seed xorshift, so a failure reproduces.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).unwrap()
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    fn some<'a>(&mut self, from: &[&'a str]) -> Vec<&'a str> {
        let picked: Vec<&str> = from.iter().copied().filter(|_| self.one_in(3)).collect();
        if picked.is_empty() {
            vec![from[self.below(from.len())]]
        } else {
            picked
        }
    }
}

/// Each kind's patterns, first the ones that match by themselves.
const VOCABULARY: [(&str, &[&str]); 5] = [
    (
        "shell",
        &[
            "make *",
            "make a",
            "git push *",
            "!make a",
            "!git push origin",
        ],
    ),
    (
        "fs.read",
        &["/a/**", "/a/b/*", "~/.ssh/**", "!/a/b/c", "!/a/x"],
    ),
    ("fs.write", &["/a/**", "/etc/*", "!/a/b/c", "!/etc/hosts"]),
    ("net", &["*.test", "a.test", "!b.test"]),
    ("mcp", &["m__*", "m__get", "!m__get"]),
];
const REQUESTS: &[&str] = &["POST /x", "GET /**", "DELETE /x/*"];

/// A rule group as its parts, so that one can be changed.
#[derive(Clone)]
struct Group {
    deny: bool,
    hook_only: bool,
    kind: usize,
    patterns: Vec<&'static str>,
}

#[derive(Clone)]
struct Generated {
    groups: Vec<Group>,
    requests: Vec<(&'static str, Vec<&'static str>)>,
}

impl Generated {
    fn new(rng: &mut Rng) -> Self {
        let groups = (0..=rng.below(4)).map(|_| Self::group(rng)).collect();
        let requests = (0..rng.below(3))
            .map(|n| (["a.test", "b.test"][n], rng.some(REQUESTS)))
            .collect();
        Self { groups, requests }
    }

    fn group(rng: &mut Rng) -> Group {
        let kind = rng.below(VOCABULARY.len());
        let deny = !rng.one_in(3);
        Group {
            deny,
            hook_only: deny && VOCABULARY[kind].0.starts_with("fs") && rng.one_in(4),
            kind,
            patterns: rng.some(VOCABULARY[kind].1),
        }
    }

    /// One change a team might make, toward stricter or looser.
    fn change(&mut self, rng: &mut Rng) {
        let at = rng.below(self.groups.len());
        let group = &mut self.groups[at];
        let vocabulary = VOCABULARY[group.kind].1;
        match rng.below(9) {
            0 => group.patterns.push(vocabulary[rng.below(vocabulary.len())]),
            1 if group.patterns.len() > 1 => {
                group.patterns.remove(rng.below(group.patterns.len()));
            }
            2 => {
                group.patterns.reverse();
            }
            3 => group.deny = true,
            4 if !group.hook_only => group.deny = false,
            5 => group.hook_only = false,
            6 if self.groups.len() > 1 => {
                self.groups.remove(at);
            }
            7 => {
                let requests = rng.some(REQUESTS);
                self.requests = vec![("a.test", requests)];
            }
            _ => self.groups.push(Self::group(rng)),
        }
    }

    fn text(&self) -> String {
        let list = |name: &str, entries: Vec<String>| {
            if entries.is_empty() {
                String::new()
            } else {
                format!("{name}:\n{}", entries.concat())
            }
        };
        let groups = |deny: bool| {
            let listed = self
                .groups
                .iter()
                .enumerate()
                .filter(|(_, g)| g.deny == deny);
            listed
                .map(|(n, group)| {
                    let (kind, _) = VOCABULARY[group.kind];
                    let (patterns, hook_only) = (&group.patterns, group.hook_only);
                    format!("  - {{ id: g{n}, {kind}: {patterns:?}, hook_only: {hook_only} }}\n")
                })
                .collect()
        };
        let requests = self.requests.iter().enumerate();
        let requests = requests
            .map(|(n, (host, deny))| format!("  - {{ id: r{n}, host: {host}, deny: {deny:?} }}\n"))
            .collect();
        [
            list("deny", groups(true)),
            list("review", groups(false)),
            list("requests", requests),
        ]
        .concat()
    }
}

/// Whenever the comparison says that all is held, the never-widen check
/// (ADR-111) finds nothing that moves toward allow, over a person's policy
/// that allows everything.
#[test]
fn held_means_no_widening() {
    const PERSON: &str = "version: 1\ndefaults: { '*': allow }\nallow:\n\
        \x20 - { id: all, shell: ['*'], fs.read: ['/**'], fs.write: ['/**'], net: ['*'], mcp: ['*'] }\n";
    let merged = |of: &(Manifest, Vec<RuleFile>)| {
        let mut policy = Policy::parse(PERSON).unwrap();
        team::apply(&mut policy, RULE_PREFIX, &of.0, &of.1).unwrap();
        policy
    };
    let contexts = crate::widen::contexts();
    let mut rng = Rng(0x0BAD_5EED);
    let (mut held, mut widened) = (0, 0);
    for case in 0..400 {
        let was = Generated::new(&mut rng);
        let mut now = was.clone();
        for _ in 0..=rng.below(3) {
            now.change(&mut rng);
        }
        let (was, now) = (was.text(), now.text());
        let (old, new) = (bundle(&[&was], ""), bundle(&[&now], ""));
        let lost = lost_between(&old, &new);
        let report =
            openmoat_core::widen::compare(&merged(&old), &merged(&new), &contexts, &[]).unwrap();
        if lost.is_empty() {
            held += 1;
            assert!(
                !report.widens(),
                "case {case}: held, yet\n{was}\n->\n{now}\n{:?}",
                report.widenings.first()
            );
        } else if report.widens() {
            widened += 1;
        }
    }
    // Both answers were put to the test.
    assert!(held > 60 && widened > 60, "{held} held, {widened} widened");
}
