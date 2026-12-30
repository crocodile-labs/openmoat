//! v1.4 (ADR-179): the public key that checks a machine's audit checkpoints,
//! as the inventory carries it to the enrolled Cloud, which witnesses them.
//!
//! The text is the C2SP `signed-note` verifier key `openmoat-audit`'s
//! `VerifierKey` prints: `<name>+<key id>+<base64(0x01 || Ed25519 public
//! key)>`, where the name is `openmoat.dev/audit/` and the first 16 hex
//! digits of the key's SHA-256, and the key id the first 4 bytes of
//! `SHA-256(name || "\n" || 0x01 || key)`. This crate does not depend on
//! `openmoat-audit`, so it checks the same derivation itself: a value whose
//! name or key id is not the one its key gives is refused, so a receiver
//! never stores a key under another log's name.
//!
//! It is a public key: 33 bytes nobody can sign with. A private key (the
//! signing key file's 64 hex digits) has neither the name nor the shape.

use ring::digest::{SHA256, digest};

use crate::ProtocolError;
use crate::shaped::{chars, hex, lower_hex, shaped};

/// What every OpenMoat log's origin, and its key's name, starts with.
const ORIGIN_PREFIX: &str = "openmoat.dev/audit/";

/// The signed-note signature type of Ed25519.
const ED25519_TYPE: u8 = 0x01;

/// Characters of 33 bytes in base64: 11 groups of 4, no padding.
const KEY_BASE64_LEN: usize = 44;

shaped!(
    /// A machine's audit checkpoint verifier key (ADR-110), v1.4 (ADR-179):
    /// `openmoat.dev/audit/<16 hex>+<8 hex key id>+<base64 of 0x01 and the
    /// 32-byte Ed25519 public key>`, its name and key id derived from the
    /// key. A public key only.
    AuditVerifierKey,
    "an OpenMoat audit verifier key: `openmoat.dev/audit/<16 hex>+<8 hex key id>+<base64 of 0x01 and the Ed25519 public key>`, its name and key id the ones its key gives",
    "^openmoat\\.dev/audit/[0-9a-f]{16}\\+[0-9a-f]{8}\\+A[Q-Za-f][A-Za-z0-9+/]{42}$",
    is_verifier_key
);

impl AuditVerifierKey {
    /// `text`, the verifier key `openmoat-audit`'s `VerifierKey` prints;
    /// refused when its shape, name or key id is not a verifier key's.
    pub fn new(text: &str) -> Result<Self, ProtocolError> {
        Self::checked(text.to_owned())
    }

    /// The key's name, which is also the origin of every checkpoint it signs.
    #[must_use]
    pub fn origin(&self) -> &str {
        // The check accepted the name's fixed length.
        self.0
            .get(..ORIGIN_PREFIX.len() + 16)
            .unwrap_or(self.0.as_str())
    }
}

/// Whether `text` is a verifier key whose name and key id its key gives.
fn is_verifier_key(text: &str) -> bool {
    let Some(rest) = text.strip_prefix(ORIGIN_PREFIX) else {
        return false;
    };
    // The key's base64 may hold `+` itself: only the first two separate.
    let mut parts = rest.splitn(3, '+');
    let (Some(fingerprint), Some(id), Some(key)) = (parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    if !chars(fingerprint, 16, 16, lower_hex) || !chars(id, 8, 8, lower_hex) {
        return false;
    }
    let Some(raw) = unbase64_key(key) else {
        return false;
    };
    let Some((&ED25519_TYPE, public)) = raw.split_first() else {
        return false;
    };
    let name = &text[..ORIGIN_PREFIX.len() + 16];
    let derived = hex(digest(&SHA256, public).as_ref());
    if derived.get(..16) != Some(fingerprint) {
        return false;
    }
    let mut message = Vec::with_capacity(name.len() + 2 + public.len());
    message.extend_from_slice(name.as_bytes());
    message.push(b'\n');
    message.push(ED25519_TYPE);
    message.extend_from_slice(public);
    let key_id = digest(&SHA256, &message);
    key_id.as_ref().get(..4).map(hex).as_deref() == Some(id)
}

/// The 33 bytes 44 characters of standard base64 spell, with no padding.
fn unbase64_key(text: &str) -> Option<[u8; 33]> {
    fn value(c: u8) -> Option<u32> {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        Some(u32::from(v))
    }
    let digits = text.as_bytes();
    if digits.len() != KEY_BASE64_LEN {
        return None;
    }
    let mut out = Vec::with_capacity(33);
    for group in digits.as_chunks::<4>().0 {
        let mut n = 0u32;
        for &c in group {
            n = (n << 6) | value(c)?;
        }
        out.extend_from_slice(&n.to_be_bytes()[1..]);
    }
    out.try_into().ok()
}

/// The shaped type's check, for the tests that hold it to its pattern.
#[cfg(test)]
pub(crate) fn checks() -> Vec<crate::shaped::Check> {
    vec![("AuditVerifierKey", AuditVerifierKey::PATTERN, |s| {
        AuditVerifierKey::checked(s.to_owned()).is_ok()
    })]
}
