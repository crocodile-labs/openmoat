//! A checkpoint's witness request and the witness's answer (ADR-110,
//! ADR-142), in C2SP `tlog-witness` text, the format any witness reads; Cloud
//! is one more witness. They are text, not JSON, and carry no `v`: their
//! version is the C2SP specification's.
//!
//! A request is `POST <witness>/add-checkpoint` with the body
//!
//! ```text
//! old <size the witness last cosigned>
//! <consistency proof hash, base64>      one line per hash
//!
//! <the signed checkpoint note>
//! ```
//!
//! and a `200` answer's body is one to [`MAX_COSIGNATURES`] cosignature lines,
//! `— <witness name> <base64 signature>`. Neither carries an event of the
//! log: only sizes, hashes and the signed checkpoint.
//!
//! A witness checks the note with the log's public key, which it must hold
//! already: the request carries only a signature and the key's fingerprint
//! in the origin. v1.4 (ADR-179) gives the enrolled Cloud that key through
//! the inventory, as an [`AuditVerifierKey`].

mod verifier;

pub use self::verifier::AuditVerifierKey;
#[cfg(test)]
pub(crate) use self::verifier::checks;

use crate::ProtocolError;

/// The path a witness takes requests on, after its URL.
pub const ADD_CHECKPOINT_PATH: &str = "/add-checkpoint";

/// The most hashes a consistency proof has: `tlog-witness` limits a proof to
/// 63 hashes, as many as a tree of 2^63 leaves can need.
pub const MAX_PROOF: usize = 63;

/// The most cosignature lines read from one answer: `signed-note` asks every
/// verifier to take at least 16 signatures on a note.
pub const MAX_COSIGNATURES: usize = 16;

/// What begins each signature line: an em dash and a space.
pub const SIGNATURE_START: &str = "\u{2014} ";

/// Characters in a SHA-256 hash in base64 with padding.
const HASH_BASE64_LEN: usize = 44;

/// An `add-checkpoint` request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WitnessRequest {
    /// The tree size the witness last cosigned for this log; 0 for none.
    pub old_size: u64,
    /// The consistency proof from that size, each hash in base64.
    pub proof: Vec<String>,
    /// The signed checkpoint note, ending in a newline.
    pub note: String,
}

impl WitnessRequest {
    /// The request's body, every byte it carries besides its head.
    #[must_use]
    pub fn body(&self) -> String {
        let mut body = format!("old {}\n", self.old_size);
        for hash in &self.proof {
            body.push_str(hash);
            body.push('\n');
        }
        body.push('\n');
        body.push_str(&self.note);
        body
    }

    /// Read a request's body.
    pub fn parse(body: &str) -> Result<Self, ProtocolError> {
        let bad = ProtocolError::Witness;
        let (head, note) = body
            .split_once("\n\n")
            .ok_or(bad("no blank line before the checkpoint"))?;
        let mut lines = head.split('\n');
        let old_size = lines
            .next()
            .and_then(|l| l.strip_prefix("old "))
            .and_then(|n| n.parse::<u64>().ok())
            .ok_or(bad("the first line is not `old <size>`"))?;
        let proof: Vec<String> = lines.map(str::to_owned).collect();
        if proof.len() > MAX_PROOF {
            return Err(bad("the consistency proof is longer than a witness takes"));
        }
        if !proof.iter().all(|h| is_hash_base64(h)) {
            return Err(bad("a proof line is not a base64 SHA-256"));
        }
        if note.is_empty() {
            return Err(bad("no checkpoint after the blank line"));
        }
        Ok(Self {
            old_size,
            proof,
            note: note.to_owned(),
        })
    }
}

/// Whether `text` is 32 bytes in standard base64 with its padding.
fn is_hash_base64(text: &str) -> bool {
    text.len() == HASH_BASE64_LEN
        && text.ends_with('=')
        && text[..HASH_BASE64_LEN - 1]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
}

/// A witness's `200` answer: its cosignature lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WitnessResponse {
    /// One to [`MAX_COSIGNATURES`] lines, each starting with
    /// [`SIGNATURE_START`]; the signatures are checked by the receiver
    /// against the witness keys a person configured.
    pub cosignatures: Vec<String>,
}

impl WitnessResponse {
    /// The answer's body.
    #[must_use]
    pub fn body(&self) -> String {
        let mut body = String::new();
        for line in &self.cosignatures {
            body.push_str(line);
            body.push('\n');
        }
        body
    }

    /// Read an answer's body: every non-empty line a signature line.
    pub fn parse(body: &str) -> Result<Self, ProtocolError> {
        // Lines end in `\n` alone, as `signed-note` writes them; a `\r` is
        // part of the line, so what is read writes back the same.
        let lines: Vec<String> = body
            .split('\n')
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect();
        if lines.is_empty() || lines.len() > MAX_COSIGNATURES {
            return Err(ProtocolError::Witness(
                "a witness answers with 1 to 16 signature lines",
            ));
        }
        if !lines.iter().all(|l| l.starts_with(SIGNATURE_START)) {
            return Err(ProtocolError::Witness(
                "a signature line does not start with `— `",
            ));
        }
        Ok(Self {
            cosignatures: lines,
        })
    }
}
