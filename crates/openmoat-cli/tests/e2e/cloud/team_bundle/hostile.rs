//! What a machine in a team does with a server that answers it wrongly.

use serde_json::{Value, json};

use super::{
    FOLDER, MANIFEST, REPORTS, SIGNATURE, describe, failed, fetch_only, in_force, member, offer,
    put, reported, serve, update_from, url,
};
use crate::common::{USAGE, text};
use crate::team_mode::{MORE_RULES, NAMESPACE, hex, keypair, publish, sign};

/// Whatever a server answers, a refused bundle leaves every file in force as
/// it was, nothing waiting, and says why with a code.
#[test]
fn a_hostile_server_installs_nothing() {
    let Some((sb, cloud, key)) = member() else {
        return;
    };
    let before = in_force(&sb);
    let good = publish(&sb.home, "good", 5, MORE_RULES, &key);
    let mallory = keypair(&sb.home.join("keys"), "mallory").unwrap();
    let forged = publish(&sb.home, "forged", 5, MORE_RULES, &mallory);
    let allow = "version: 1\nallow:\n  - id: all\n    shell: ['*']\n";
    let widening = publish(&sb.home, "allow", 5, allow, &key);
    let other = publish(&sb.home, "other", 5, MORE_RULES, &key);
    let manifest = std::fs::read_to_string(other.join(MANIFEST)).unwrap();
    std::fs::write(
        other.join(MANIFEST),
        manifest.replace("name: acme", "name: globex"),
    )
    .unwrap();
    sign(&other, &key, NAMESPACE);
    let mut globex = describe(&other, 5);
    globex["team"] = json!("globex");
    let large = vec![b'#'; (1 << 20) + 1];

    let changed = "may have changed during the download";
    let reset = || serve(&cloud, &good, 5);
    let edit = |change: &dyn Fn(&mut Value)| {
        reset();
        let mut descriptor = describe(&good, 5);
        change(&mut descriptor);
        offer(&cloud, &descriptor);
    };
    let extra = json!({ "path": "extra.yaml", "sha256": hex(b"version: 1\n") });
    // What the server does, the reason reported, and a part of what is said.
    let refuses = |what: &str, serve_it: &dyn Fn(), reason: Option<&str>, says: &str| {
        for scheduled in [false, true] {
            serve_it();
            let told = reported(&cloud).len();
            let out = if scheduled {
                fetch_only(&sb, &cloud)
            } else {
                sb.moat_approving(&["team", "update", "--from", &url(&cloud)])
            };
            assert_eq!(out.status.code(), Some(USAGE), "{what}: {}", text(&out));
            let said = crate::common::squash(&text(&out));
            assert!(said.contains(says), "{what}: {said}");
            assert_eq!(in_force(&sb), before, "{what}");
            assert!(!sb.home.join(".moat/team/pending").exists(), "{what}");
            let reports = reported(&cloud).split_off(told);
            let outcomes: Vec<Value> = reports.into_iter().map(|(_, outcome)| outcome).collect();
            assert_eq!(
                outcomes,
                reason.map(failed).into_iter().collect::<Vec<_>>(),
                "{what}"
            );
        }
    };
    refuses(
        "another key",
        &|| serve(&cloud, &forged, 5),
        Some("wrong_signer"),
        "get its `--signer` line from the team's admin",
    );
    refuses(
        "an allow rule",
        &|| serve(&cloud, &widening, 5),
        Some("does_not_parse"),
        "only narrows",
    );
    refuses(
        "no signature",
        &|| {
            reset();
            put(&cloud, SIGNATURE, 404, "", b"");
        },
        Some("unsigned"),
        "no signature",
    );
    refuses(
        "a changed rule file",
        &|| {
            reset();
            put(&cloud, "policy.yaml", 200, "", b"version: 1\n");
        },
        Some("digest_mismatch"),
        changed,
    );
    refuses(
        "a changed rule file its descriptor states",
        &|| {
            edit(&|d| d["files"][0]["sha256"] = json!(hex(b"version: 1\n")));
            put(&cloud, "policy.yaml", 200, "", b"version: 1\n");
        },
        Some("digest_mismatch"),
        changed,
    );
    refuses(
        "published anew after the descriptor was read",
        &|| {
            serve(&cloud, &forged, 5);
            offer(&cloud, &describe(&good, 5));
        },
        Some("digest_mismatch"),
        changed,
    );
    refuses(
        "a file the manifest does not name",
        &|| {
            edit(&|d| d["files"].as_array_mut().unwrap().push(extra.clone()));
            put(&cloud, "extra.yaml", 200, "", b"version: 1\n");
        },
        Some("digest_mismatch"),
        "does not name",
    );
    refuses(
        "a file left out",
        &|| edit(&|d| d["files"] = json!([])),
        Some("digest_mismatch"),
        "policy.yaml",
    );
    refuses(
        "another serial than the signed one",
        &|| edit(&|d| d["serial"] = json!(6)),
        Some("digest_mismatch"),
        "does not name",
    );
    refuses(
        "too large a file",
        &|| {
            reset();
            put(&cloud, "policy.yaml", 200, "", &large);
        },
        Some("too_large"),
        "larger than",
    );
    refuses(
        "too many files",
        &|| edit(&|d| d["files"] = json!(vec![extra.clone(); 33])),
        Some("too_large"),
        "more than 32",
    );
    refuses(
        "a redirect",
        &|| {
            reset();
            let to = format!("Location: {}{FOLDER}good.yaml\r\n", cloud.api());
            put(&cloud, "policy.yaml", 302, &to, b"");
        },
        Some("fetch_failed"),
        "no redirect is followed",
    );
    refuses(
        "a path out of the folder",
        &|| edit(&|d| d["files"][0]["path"] = json!("../../policy.yaml")),
        None,
        "descriptor",
    );
    refuses(
        "an absolute path",
        &|| edit(&|d| d["files"][0]["path"] = json!("/etc/policy.yaml")),
        None,
        "descriptor",
    );
    refuses(
        "a field no descriptor has",
        &|| edit(&|d| d["run"] = json!("sh")),
        None,
        "descriptor",
    );
    refuses(
        "nothing",
        &|| cloud.files.lock().unwrap().clear(),
        None,
        "no team bundle",
    );
    // Another team's bundle, signed by the key this machine trusts.
    serve(&cloud, &other, 5);
    offer(&cloud, &globex);
    let out = update_from(&sb, &cloud);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert!(text(&out).contains("globex"), "{}", text(&out));
    assert_eq!(in_force(&sb), before);
    let last = cloud.got(REPORTS).pop().unwrap().body;
    assert_eq!(last["outcome"], failed("other_team"));
}
