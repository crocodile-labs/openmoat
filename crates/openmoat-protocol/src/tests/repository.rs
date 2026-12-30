//! The repository key (ADR-153 decision 6): one derivation for machines and
//! CI, the same hash from the key alone or from CI's secret store, and a
//! remote reduced to its host and path before it is hashed.

use super::samples::{self, PATH};
use crate::keyed::{CommandHash, McpServerHash, SessionHash};
use crate::repository::{RepositoryHash, RepositoryKey, RepositorySalt, hkdf_sha256, identity};

const SALT: &str = "0909090909090909090909090909090909090909090909090909090909090909";
const REMOTE: &str = "git@github.com:Acme/API.git";

fn repository_key() -> RepositoryKey {
    RepositoryKey::derive(&samples::key(), &RepositorySalt::new(SALT).unwrap()).unwrap()
}

#[test]
fn hkdf_matches_rfc_5869_and_the_repository_key_its_vector() {
    // RFC 5869 A.1, the first 32 bytes of its OKM.
    let ikm = [0x0b; 22];
    let salt: Vec<u8> = (0..=0x0c).collect();
    let info: Vec<u8> = (0xf0..=0xf9).collect();
    assert_eq!(
        crate::shaped::hex(&hkdf_sha256(&ikm, &salt, &info)),
        "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf"
    );
    // Organisation key 0x07 * 32, salt 0x09 * 32 (computed independently).
    let derived = hkdf_sha256(&[7; 32], &[9; 32], b"openmoat/ci/repository/v1");
    assert_eq!(
        crate::shaped::hex(&derived),
        "e6ab1b3aa0f9b4d921b3bc5c6f3a187a101bc4632a0776d76bff7e8974106d0d"
    );
    let machine = RepositoryHash::of_remote(&repository_key(), REMOTE).unwrap();
    assert_eq!(
        machine.as_str(),
        "eac09ff29904bf218eebaaca24b24ba59b3b7cfc7967eda902bdb27c11a9eac1"
    );
    // CI holds the derived key alone and makes the same hash.
    let ci = RepositoryKey::from_bytes(&derived);
    for remote in [
        REMOTE,
        "https://github.com/acme/api",
        "https://ci-bot:t0ken@GitHub.com:443/acme/api.git/",
        "ssh://git@github.com:22/acme/api.git",
    ] {
        assert_eq!(
            RepositoryHash::of_remote(&ci, remote).unwrap(),
            machine,
            "{remote}"
        );
    }
    // As CI's secret store holds it: the same key, written in hex.
    let from_store =
        RepositoryKey::from_hex(&format!(" {}\n", crate::shaped::hex(&derived))).unwrap();
    assert_eq!(
        RepositoryHash::of_remote(&from_store, REMOTE).unwrap(),
        machine
    );
    for bad in ["", "e6ab", &"zz".repeat(32), &"0".repeat(65)] {
        assert!(RepositoryKey::from_hex(bad).is_err(), "{bad:?}");
    }
    // A new salt, another hash.
    let rotated = RepositoryKey::derive(
        &samples::key(),
        &RepositorySalt::new(&"0a".repeat(32)).unwrap(),
    )
    .unwrap();
    assert_ne!(
        RepositoryHash::of_remote(&rotated, REMOTE).unwrap(),
        machine
    );
    assert_eq!(format!("{ci:?}"), "RepositoryKey(..)");
}

#[test]
fn a_repository_hash_never_equals_another_hash_of_the_same_text() {
    let key = samples::key();
    let text = "github.com/acme/api";
    let repository =
        RepositoryHash::of_remote(&repository_key(), &format!("https://{text}")).unwrap();
    let under_org = [
        SessionHash::of(&key, text).unwrap().as_str().to_owned(),
        McpServerHash::of(&key, text).unwrap().as_str().to_owned(),
        CommandHash::of(&key, &samples::calls()[0])
            .unwrap()
            .as_str()
            .to_owned(),
    ];
    assert!(!under_org.contains(&repository.as_str().to_owned()));
    assert_ne!(
        SessionHash::of(&key, text).unwrap().as_str(),
        McpServerHash::of(&key, text).unwrap().as_str(),
        "a server hash is domain-separated from a session hash"
    );
}

#[test]
fn a_remote_is_reduced_to_its_host_and_path() {
    for (remote, expected) in [
        (
            "https://github.com/Acme/API.git",
            Some("github.com/acme/api"),
        ),
        (
            "git@gitlab.example:group/sub/repo",
            Some("gitlab.example/group/sub/repo"),
        ),
        (
            "https://u:p@host.example:8443/a/b/",
            Some("host.example/a/b"),
        ),
        ("/srv/git/repo.git", None),
        ("file:///srv/git/repo.git", None),
        ("../repo", None),
        ("https://github.com/", None),
        ("https://github.com/a/../b", None),
        ("C:\\repos\\x", None),
        ("C:repos/x", None),
        ("", None),
        ("https://github.com/a b", None),
    ] {
        assert_eq!(identity(remote).as_deref(), expected, "{remote}");
    }
    assert!(RepositoryHash::of_remote(&repository_key(), PATH).is_err());
}
