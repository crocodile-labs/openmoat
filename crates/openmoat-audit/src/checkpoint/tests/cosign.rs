//! The cosignature a witness makes (ADR-179): `WitnessSigner::cosign`'s
//! line is one `cosignatures` verifies with the signer's key, over exactly
//! that checkpoint and time and under that name, and nothing else.

use super::*;
use crate::testing::TestWitness;

const NAME: &str = "witness.example/cloud";
const TIME: u64 = 1_790_000_000;

fn signer() -> WitnessSigner {
    WitnessSigner::from_seed(NAME, &[6; 32]).unwrap()
}

/// `line` with its decoded blob changed by `edit`.
fn edited(line: &str, edit: impl FnOnce(&mut Vec<u8>)) -> String {
    let (prefix, blob) = line.rsplit_once(' ').unwrap();
    let mut raw = unbase64(blob).unwrap();
    edit(&mut raw);
    format!("{prefix} {}", base64(&raw))
}

#[test]
fn the_verifier_accepts_what_a_witness_signer_makes() {
    let log = key(8);
    let checkpoint = checkpoint_of(&log, 5);
    let note = log.sign(&checkpoint).unwrap();
    let witness = signer();
    let line = witness.cosign(&note, TIME).unwrap();
    assert!(line.starts_with(&format!("\u{2014} {NAME} ")), "{line}");
    assert_eq!(
        cosignature_lines(&line).unwrap(),
        std::slice::from_ref(&line)
    );
    let cosigned = with_cosignatures(&note, std::slice::from_ref(&line));
    // The log's own signature still opens it.
    assert_eq!(
        Checkpoint::open(&cosigned, log.verifier()).unwrap(),
        checkpoint
    );
    assert_eq!(
        cosignatures(&cosigned, &[witness.key().clone()]).unwrap(),
        [Cosignature::Verified {
            witness: NAME.into(),
            time: TIME
        }]
    );
    // The key a person adds reads back as the same key.
    assert_eq!(
        WitnessKey::parse(&witness.key().to_string()).unwrap(),
        *witness.key()
    );
    // The same line the test witness makes, from the same seed: one
    // signer for both.
    let test = TestWitness::new(&[6; 32], NAME, log.verifier().clone());
    assert_eq!(test.cosign(&checkpoint.body(), TIME), line);
    assert_eq!(test.key(), witness.key());
    // Cosigning an already cosigned note signs the same checkpoint text.
    assert_eq!(witness.cosign(&cosigned, TIME).unwrap(), line);
}

#[test]
fn a_cosignature_on_a_changed_checkpoint_time_or_name_is_refused() {
    let log = key(8);
    let note = log.sign(&checkpoint_of(&log, 5)).unwrap();
    let witness = signer();
    let keys = [witness.key().clone()];
    let line = witness.cosign(&note, TIME).unwrap();
    let forged = |note: &str, line: String| {
        let found = cosignatures(&with_cosignatures(note, &[line]), &keys).unwrap();
        assert!(
            !found
                .iter()
                .any(|c| matches!(c, Cosignature::Verified { .. })),
            "{found:?}"
        );
        found
    };

    // Another checkpoint of the same log: a larger tree.
    let other = log.sign(&checkpoint_of(&log, 6)).unwrap();
    assert_eq!(
        forged(&other, line.clone()),
        [Cosignature::Forged {
            witness: NAME.into()
        }]
    );
    // The same size with another root.
    let mut rooted = checkpoint_of(&log, 5);
    rooted.root[0] ^= 1;
    let rooted = log.sign(&rooted).unwrap();
    assert_eq!(forged(&rooted, line.clone()).len(), 1);
    // Another time: the blob's 8 time bytes follow the 4-byte key id.
    let retimed = edited(&line, |raw| raw[11] ^= 1);
    assert_eq!(forged(&note, retimed).len(), 1);
    // Another name on the line: no configured witness's, so not listed.
    let renamed = line.replacen(NAME, "witness.example/other", 1);
    assert_eq!(forged(&note, renamed), []);
    // The same key under another name has another key id.
    let alias = WitnessSigner::from_seed("witness.example/other", &[6; 32]).unwrap();
    assert_ne!(alias.key(), witness.key());
    let by_alias = alias.cosign(&note, TIME).unwrap();
    assert_eq!(forged(&note, by_alias), []);
}

#[test]
fn a_witness_signer_refuses_a_bad_name_or_note_and_never_prints_its_seed() {
    for name in ["", "a b", "a+b", "tab\there", "line\n"] {
        assert!(
            matches!(
                WitnessSigner::from_seed(name, &[6; 32]),
                Err(CheckpointError::WitnessKey(_))
            ),
            "takes `{name:?}`"
        );
    }
    let witness = signer();
    for note in ["", "not a note", "origin\n5\nnot-base64\n\n"] {
        assert!(witness.cosign(note, TIME).is_err(), "cosigns `{note:?}`");
    }
    let shown = format!("{witness:?}");
    assert!(shown.contains(NAME), "{shown}");
    assert!(!shown.contains(&hex(&[6; 32])), "{shown}");
    assert!(!shown.contains("0606"), "{shown}");
}
