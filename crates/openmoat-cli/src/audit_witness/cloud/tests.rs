//! The machine token goes to the enrolled Cloud's own witness and to no
//! other: not another host, a look-alike, another port, plain http, or a
//! path beside the API's; and it is never printed.

use super::*;

/// A machine token made at run time, shaped like no known one.
fn token() -> String {
    format!("{}{}", "machine-token-for-tests-", "q7".repeat(16))
}

/// The API as enrolment records it, read as `crate::cloud::api` reads it
/// (which takes plain http only in a debug build).
fn cloud(api: &str) -> CloudCredential {
    let api = Endpoint::parse(api.trim_end_matches('/')).unwrap();
    CloudCredential::new(api, &token())
}

/// The witness endpoint a person's `--witness <url>` makes.
fn witness(url: &str) -> Endpoint {
    crate::audit_witness::endpoint(url).unwrap()
}

fn sends_token(cloud: &CloudCredential, url: &str) -> bool {
    let headers = headers(Some(cloud), &witness(url));
    match headers[..] {
        [] => false,
        [(name, value)] => {
            assert_eq!(name, "Authorization");
            assert_eq!(value, format!("Bearer {}", token()));
            true
        }
        _ => panic!("{} headers", headers.len()),
    }
}

#[test]
fn the_cloud_witness_gets_the_machine_token() {
    let api = cloud("https://cloud.example");
    for url in [
        "https://cloud.example/v1/witness",
        "https://cloud.example/v1/witness/",
        "https://CLOUD.example/v1/witness",
        "https://cloud.example:443/v1/witness",
        "https://cloud.example",
    ] {
        assert!(sends_token(&api, url), "{url}");
    }
    // An API under a path: the witness under that path.
    let api = cloud("https://acme.example/openmoat/api/");
    assert!(sends_token(
        &api,
        "https://acme.example/openmoat/api/v1/witness"
    ));
    // A local Cloud in a debug build, on its own port.
    let local = cloud("http://127.0.0.1:8080");
    assert!(sends_token(&local, "http://127.0.0.1:8080/v1/witness"));
}

#[test]
fn any_other_witness_gets_no_token() {
    let api = cloud("https://cloud.example");
    for url in [
        // Another host, and look-alikes of the Cloud's.
        "https://witness.example/v1/witness",
        "https://cloud.example.evil/v1/witness",
        "https://evil.cloud.example/v1/witness",
        "https://cloudexample/v1/witness",
        "https://cloud.example./v1/witness",
        "https://xcloud.example/v1/witness",
        // Another port.
        "https://cloud.example:8443/v1/witness",
        // Plain http to a loopback name is another scheme.
        "http://localhost/v1/witness",
    ] {
        assert!(!sends_token(&api, url), "{url}");
    }
    let api = cloud("https://acme.example/openmoat/api");
    for url in [
        "https://acme.example/v1/witness",
        "https://acme.example/openmoat/apix/v1/witness",
        "https://acme.example/openmoat/api/../other/v1/witness",
        "https://acme.example/openmoat/api/%2e%2e/other",
        "https://acme.example/openmoat/api/./v1/witness",
    ] {
        assert!(!sends_token(&api, url), "{url}");
    }
    // http and https on one loopback host are two origins.
    let local = cloud("http://127.0.0.1:8080");
    assert!(!sends_token(&local, "https://127.0.0.1:8080/v1/witness"));
    assert!(!sends_token(&local, "http://127.0.0.1:8081/v1/witness"));
    assert!(!sends_token(&local, "http://localhost:8080/v1/witness"));
    let secure = cloud("https://localhost:8080");
    assert!(!sends_token(&secure, "http://localhost:8080/v1/witness"));
    // Without an enrolment, nothing is ever sent.
    assert_eq!(
        headers(None, &witness("https://cloud.example/v1/witness")),
        Vec::new()
    );
}

#[test]
fn the_token_is_never_printed() {
    let api = cloud("https://cloud.example");
    let shown = format!("{api:?}");
    assert!(!shown.contains(&token()), "{shown}");
    assert!(shown.contains("cloud.example"), "{shown}");
    // What a refused request says names the status, never the token.
    let checkpoint = openmoat_audit::Checkpoint {
        origin: "openmoat.dev/audit/0000000000000000".into(),
        size: 1,
        root: [0; 32],
    };
    let log = openmoat_audit::SigningKey::from_seed(&[3; 32]).unwrap();
    for status in [400, 401, 403, 404, 422, 500] {
        let text = crate::audit_witness::refusal(status, 0, &checkpoint, log.verifier());
        assert!(!text.contains(&token()), "{status}: {text}");
    }
}

#[test]
fn no_enrolment_is_no_credential() {
    let dir = tempfile::tempdir().unwrap();
    let home = Home::at(dir.path().join("state"));
    std::fs::create_dir_all(home.root()).unwrap();
    assert!(CloudCredential::load(&home).is_none());
}

#[test]
fn no_enrolment_has_no_cloud_witness() {
    let dir = tempfile::tempdir().unwrap();
    let home = Home::at(dir.path().join("state"));
    std::fs::create_dir_all(home.root()).unwrap();
    let why = witness_url(&home).unwrap_err().to_string();
    assert!(why.contains("openmoat cloud enrol"), "{why}");
}

/// A witness key as Cloud's witness shows it.
fn cloud_witness_key() -> WitnessKey {
    openmoat_audit::WitnessSigner::from_seed("cloud.example/witness", &[9; 32])
        .unwrap()
        .key()
        .clone()
}

fn answer(status: u16, body: Option<&str>) -> Answer {
    Answer {
        status,
        retry_after_s: None,
        body: body.map(|b| b.as_bytes().to_vec()),
    }
}

/// Asks `api` for its witness key, answered by `reply`; where the request
/// went and the `Authorization` it carried.
fn ask(api: &str, reply: Answer) -> (Result<WitnessKey>, Vec<(String, Option<String>)>) {
    let cloud = cloud(api);
    let mut seen = Vec::new();
    let mut reply = Some(reply);
    let found = witness_key(&cloud, &mut |endpoint, headers| {
        let auth = headers
            .iter()
            .find(|(name, _)| *name == "Authorization")
            .map(|(_, value)| (*value).to_owned());
        seen.push((format!("{}{}", endpoint.host, endpoint.path), auth));
        Ok(reply.take().unwrap())
    });
    (found, seen)
}

#[test]
fn the_cloud_witness_key_is_asked_of_the_enrolled_api_with_the_token() {
    let key = cloud_witness_key();
    let body = format!("{key}\n");
    let (found, seen) = ask(
        "https://cloud.example/openmoat/api",
        answer(200, Some(&body)),
    );
    assert_eq!(found.unwrap(), key);
    assert_eq!(
        seen,
        [(
            "cloud.example/openmoat/api/v1/witness/key".to_owned(),
            Some(format!("Bearer {}", token()))
        )]
    );
}

#[test]
fn a_cloud_with_no_witness_or_an_answer_that_is_not_a_key_adds_nothing() {
    let (found, _) = ask("https://cloud.example", answer(404, None));
    let why = found.unwrap_err().to_string();
    assert!(why.contains("runs no checkpoint witness"), "{why}");
    let (found, _) = ask("https://cloud.example", answer(401, None));
    assert!(found.unwrap_err().to_string().contains("token"));
    let signing = format!("{}\n{}\n", "PRIVATE+KEY", "ab".repeat(32));
    for body in ["<html>", "", signing.as_str()] {
        let (found, _) = ask("https://cloud.example", answer(200, Some(body)));
        let why = found.unwrap_err().to_string();
        assert!(
            why.contains("not a witness key") || why.contains("not read"),
            "{body}: {why}"
        );
        assert!(!why.contains(&token()), "{why}");
    }
    let (found, _) = ask("https://cloud.example", answer(200, None));
    assert!(found.unwrap_err().to_string().contains("not read whole"));
}
