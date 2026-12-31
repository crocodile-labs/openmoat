use openmoat_protocol::team::BundlePath;
use openmoat_proxy::Endpoint;

use super::{Source, beside};
use crate::audit_witness::is_under;
use crate::home::Home;

fn path(text: &str) -> Result<BundlePath, serde_json::Error> {
    serde_json::from_value(serde_json::Value::String(text.to_owned()))
}

/// Every path a descriptor can carry resolves on the descriptor's origin, in
/// or under its folder; one that could leave it is no `BundlePath`.
#[test]
fn a_file_stays_on_the_descriptors_origin_and_under_its_folder() {
    for (descriptor, folder) in [
        (
            "https://api.acme.example:8443/cloud/v1/team-bundle/descriptor.json",
            "https://api.acme.example:8443/cloud/v1/team-bundle",
        ),
        ("https://acme.example/d.json", "https://acme.example"),
        ("https://acme.example", "https://acme.example"),
    ] {
        let descriptor = Endpoint::parse(descriptor).unwrap();
        let folder = Endpoint::parse(folder).unwrap();
        for name in ["policy.yaml", "packs/a/b.yaml", "openmoat-team.yaml.sig"] {
            let file = beside(&descriptor, &path(name).unwrap());
            assert!(is_under(&folder, &file), "{file:?}");
            assert!(file.path.ends_with(&format!("/{name}")), "{file:?}");
        }
    }
    for name in [
        "../policy.yaml",
        "packs/../../policy.yaml",
        "/policy.yaml",
        "//evil.example/policy.yaml",
        "https://evil.example/policy.yaml",
        "./policy.yaml",
        "packs//policy.yaml",
        "%2e%2e/policy.yaml",
        "packs\\policy.yaml",
        "policy.yaml?x=.yaml",
        "policy.yaml#.yaml",
        "@evil.example/policy.yaml",
        "policy.yaml\r\nx.yaml",
        "",
    ] {
        assert!(path(name).is_err(), "{name}");
    }
}

#[test]
fn only_https_and_a_descriptors_own_address_is_fetched_from() {
    let home = Home::at(std::env::temp_dir().join("openmoat-no-such-home"));
    assert!(Source::open(&home, "https://acme.example/team/descriptor.json").is_ok());
    for url in [
        "http://acme.example/descriptor.json",
        "ftp://acme.example/descriptor.json",
        "file:///etc/passwd",
        "https://user@acme.example/descriptor.json",
        "https://acme.example/descriptor.json?token=1",
        "https://acme.example/team/",
        "https://metadata.google.internal/descriptor.json",
        "acme.example/descriptor.json",
    ] {
        assert!(Source::open(&home, url).is_err(), "{url}");
    }
}
