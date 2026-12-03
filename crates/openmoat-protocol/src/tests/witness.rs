//! The witness messages in C2SP `tlog-witness` text: the committed examples
//! read and write back byte for byte, and malformed bodies are refused.

use std::fs;

use crate::witness::{MAX_COSIGNATURES, MAX_PROOF, WitnessRequest, WitnessResponse};

fn example(name: &str) -> String {
    fs::read_to_string(super::spec_dir().join("examples").join(name)).unwrap()
}

#[test]
fn the_examples_round_trip() {
    let text = example("witness-request.txt");
    let request = WitnessRequest::parse(&text).unwrap();
    assert_eq!(request.old_size, 3);
    assert_eq!(request.proof.len(), 2);
    assert!(request.note.starts_with("openmoat.dev/audit/"));
    assert_eq!(request.body(), text);
    let text = example("witness-response.txt");
    let response = WitnessResponse::parse(&text).unwrap();
    assert_eq!(response.cosignatures.len(), 1);
    assert_eq!(response.body(), text);
}

#[test]
fn a_first_request_has_no_proof() {
    let request = WitnessRequest {
        old_size: 0,
        proof: vec![],
        note: "origin\n1\nroot\n\n\u{2014} log sig\n".to_owned(),
    };
    let body = request.body();
    assert!(body.starts_with("old 0\n\norigin\n"));
    assert_eq!(WitnessRequest::parse(&body).unwrap(), request);
}

#[test]
fn malformed_bodies_are_refused() {
    let hash = format!("{}=", "A".repeat(43));
    let long = format!(
        "old 1\n{}\nnote\n",
        format!("{hash}\n").repeat(MAX_PROOF + 1)
    );
    for bad in [
        String::new(),
        "old 1\nnote\n".to_owned(),
        "new 1\n\nnote\n".to_owned(),
        "old -1\n\nnote\n".to_owned(),
        "old 1\nnot base64\n\nnote\n".to_owned(),
        "old 1\n\n".to_owned(),
        long,
    ] {
        assert!(WitnessRequest::parse(&bad).is_err(), "{bad:?}");
    }
    let line = "\u{2014} w AAAA\n";
    for bad in [
        String::new(),
        "ok\n".to_owned(),
        line.repeat(MAX_COSIGNATURES + 1),
    ] {
        assert!(WitnessResponse::parse(&bad).is_err(), "{bad:?}");
    }
    assert!(WitnessResponse::parse(&line.repeat(MAX_COSIGNATURES)).is_ok());
}
