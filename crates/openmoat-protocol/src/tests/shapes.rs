//! Each shaped type's check and the pattern its schema states accept the
//! same strings, so a receiver in another language that validates with the
//! schema accepts exactly what this crate does.

use regex::Regex;

use super::samples::{HOST, PATH, secret};

fn samples() -> Vec<String> {
    let mut all: Vec<String> = [
        "",
        "a",
        "A",
        "0",
        "1",
        "1f",
        "0a",
        "ff",
        "-a",
        "a-",
        "a b",
        "a\nb",
        "é",
        "a.b",
        "a:b",
        "a_b",
        "a/b",
        "a..b",
        "1.0",
        "0.32.0",
        "1.0.0-rc.1",
        "v1",
        "macos",
        "x86_64",
        "aarch64",
        "default.net",
        "kernel-self",
        "team:ops:policy:no-upload",
        "repo:no-curl",
        "cloud:u_12ab",
        "cloud:",
        ":u",
        "telegram:12345",
        "WDJB-MJHT",
        "maya@acme.example",
        "maya+ci@acme.example",
        "@acme.example",
        "maya@",
        "a@b@c",
        "maya @acme.example",
        "Acme Labs",
        "Acme\u{1b}[2J",
        "Acme\u{85}Labs",
        "wdjb-mjht",
        "AB",
        "m_01hx",
        "https://openmoat.dev/device",
        "https://",
        "http://openmoat.dev",
        "https://a b",
        "https://a\"b",
        "https://a\\b",
        "https://api.openmoat.dev/v1?x=1#y",
        "http://localhost",
        "http://localhost:5193/cli/authorize?user_code=WDJB-MJHT",
        "http://127.0.0.1:8080",
        "http://[::1]:8080/api",
        "http://localhost:",
        "http://localhost:123456",
        "http://localhost.example",
        "http://localhost@example.com",
        "http://localhost:80@example.com",
        "http://localhostx/",
        "http://127.0.0.10",
        "http://localhost/a b",
        "http://localhost#",
        "policy.yaml",
        "packs/no-curl.yaml",
        "openmoat-team.yaml.sig",
        "../x.yaml",
        ".x.yaml",
        "a..yaml",
        "a/.yaml",
        "/a.yaml",
        "a.yml",
        "packs//a.yaml",
        "A.yaml",
        ".",
        "..",
        "..x",
        ".claude.json",
        "settings.json",
        "mcp-config.json",
        "abcdEFGH1234_-.~abcdEFGH1234_-.~",
        "abcdEFGH1234_-.~",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    all.extend([PATH.to_owned(), HOST.to_owned(), secret()]);
    // An audit verifier key, and spellings of it each check and pattern
    // refuse alike.
    let vkey = super::samples::VERIFIER_KEY;
    all.extend([
        vkey.to_owned(),
        vkey.replacen("openmoat.dev", "openmoat.dex", 1),
        vkey.replacen("+3024c699+", "+3024C699+", 1),
        vkey.replacen("+AddamAG", "+BddamAG", 1),
        format!("{vkey}A"),
        vkey[..vkey.len() - 1].to_owned(),
        format!(" {vkey}"),
    ]);
    for n in [
        15, 16, 31, 32, 33, 39, 40, 41, 63, 64, 65, 128, 129, 200, 201, 256, 257, 513,
    ] {
        all.push("a".repeat(n));
        all.push("f".repeat(n));
        all.push("A".repeat(n));
        all.push(format!("1{}", "0".repeat(n.saturating_sub(1))));
    }
    all
}

#[test]
fn every_check_accepts_what_its_pattern_matches() {
    let mut differences = Vec::new();
    for (name, pattern, check) in crate::ids::checks() {
        let regex = Regex::new(pattern).unwrap();
        assert!(
            pattern.starts_with('^') && pattern.ends_with('$'),
            "{name}: unanchored"
        );
        let mut accepted = 0;
        for sample in samples() {
            if regex.is_match(&sample) != check(&sample) {
                differences.push(format!("{name}: `{sample}`"));
            }
            accepted += usize::from(check(&sample));
        }
        assert!(accepted > 0, "{name} accepts none of the samples");
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn no_identifier_takes_a_path_a_host_name_or_a_command() {
    let command = format!("curl {HOST}");
    for (name, _, check) in crate::ids::checks() {
        // A URL and a bundle path are paths by design; a model name is the
        // one shaped text a host chooses (ADR-153 decision 5).
        // An organisation's name is display text from Cloud, never sent.
        if matches!(name, "HttpsUrl" | "BundlePath" | "ModelName" | "OrgName") {
            continue;
        }
        for text in [
            PATH,
            command.as_str(),
            "a b",
            "/etc/passwd",
            "~/.ssh/id_ed25519",
        ] {
            assert!(!check(text), "{name} takes `{text}`");
        }
    }
}

#[test]
fn a_plain_http_url_names_this_machine_and_nothing_else() {
    use crate::enrol::HttpsUrl;
    // Through deserialising, the path a URL received from Cloud takes.
    let parse =
        |s: &str| serde_json::from_value::<HttpsUrl>(serde_json::Value::String(s.to_owned()));
    let takes = |s: &str| parse(s).is_ok();
    for url in [
        "http://localhost",
        "http://localhost:5193/cli/authorize?user_code=WDJB-MJHT",
        "http://127.0.0.1:8080",
        "http://[::1]:8080/api",
        "http://localhost/@example.com",
        "http://localhost?@example.com",
    ] {
        assert!(takes(url), "refuses `{url}`");
        assert!(parse(url).unwrap().is_loopback_http());
    }
    // Each of these names, or could be read as naming, another host.
    for url in [
        "http://example.com",
        "http://localhost.example",
        "http://localhost@example.com",
        "http://localhost:80@example.com",
        "http://localhost:@example.com",
        "http://localhostx/",
        "http://127.0.0.10",
        "http://127.0.0.1.nip.io",
        "http://[::1]x",
        "http://localhost\\@example.com",
        "http://localhost/\\example.com",
        "http://LOCALHOST",
        "HTTP://localhost",
        "http://localhost:123456",
        "http://localhost/a b",
    ] {
        assert!(!takes(url), "takes `{url}`");
    }
    assert!(
        !parse("https://api.openmoat.dev")
            .unwrap()
            .is_loopback_http()
    );
}
