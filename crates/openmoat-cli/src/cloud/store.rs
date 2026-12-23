//! What `openmoat cloud enrol` keeps, all owner-only in the state directory's
//! `delivery/`, which `kernel-self` keeps agents from reading and writing
//! (`~/.moat/delivery/**`, as the audit delivery's keys):
//!
//! - `cloud.token`: the machine token, which authenticates what the machine
//!   sends; never printed, never in an event;
//! - `cloud-org.key`: the organisation key, 64 hex digits, which makes the
//!   keyed hashes and which Cloud never receives (ADR-152 decision 4);
//! - `cloud.enrolment.json`: the record: organisation, machine id, API, the
//!   computer name sent, the protocol version Cloud reads (written at
//!   enrolment, raised by the Cloud sink, ADR-173), and when. Not
//!   `cloud.json`: that is the Cloud sink's own progress (`<sink>.json`), and
//!   no sink id holds a `.`.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use openmoat_protocol::enrol::{KeyMode, MachineToken};
use openmoat_protocol::ids::{MachineId, MachineName, OrgSlug};
use openmoat_protocol::{OrgKey, Version};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::home::write_private;

/// The enrolment record (`cloud.enrolment.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub org: OrgSlug,
    pub machine: MachineId,
    /// The API the person named, which the sink sends to.
    pub api: String,
    /// The computer name the sign-in showed, when there was one.
    pub name: Option<MachineName>,
    /// The protocol version Cloud reads: the one it wrote at enrolment,
    /// raised by the Cloud sink when Cloud's discovery document names a newer
    /// one (ADR-173), never above this build's and never lowered.
    pub protocol: Version,
    /// Who holds the organisation key (ADR-156).
    pub key_mode: KeyMode,
    pub enrolled_ms: i64,
}

impl Record {
    /// Write the record alone, owner-only: at enrolment, and when the Cloud
    /// sink raises [`Record::protocol`] (ADR-173).
    pub fn save(&self, dir: &Path) -> Result<()> {
        write_private(&record_path(dir), &serde_json::to_vec_pretty(self)?)
    }
}

/// A machine's enrolment as stored.
#[derive(Debug)]
pub struct Stored {
    pub record: Record,
    pub token: MachineToken,
}

fn token_path(dir: &Path) -> PathBuf {
    dir.join("cloud.token")
}

/// Where the organisation key is.
#[must_use]
pub fn key_path(dir: &Path) -> PathBuf {
    dir.join("cloud-org.key")
}

fn record_path(dir: &Path) -> PathBuf {
    dir.join("cloud.enrolment.json")
}

impl Stored {
    /// Write the record, the token and the organisation key `key_hex`.
    pub fn save(&self, dir: &Path, key_hex: &str) -> Result<()> {
        write_private(&key_path(dir), format!("{key_hex}\n").as_bytes())?;
        write_private(
            &token_path(dir),
            format!("{}\n", self.token.as_str()).as_bytes(),
        )?;
        self.record.save(dir)
    }

    /// The record alone, when the machine is enrolled.
    pub fn record(dir: &Path) -> Result<Option<Record>> {
        let path = record_path(dir);
        match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .with_context(|| format!("reading {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    /// The record and the token, when the machine is enrolled.
    pub fn load(dir: &Path) -> Result<Option<Self>> {
        let Some(record) = Self::record(dir)? else {
            return Ok(None);
        };
        let token = read_token(dir)?;
        Ok(Some(Self { record, token }))
    }

    /// Delete the record, the token and the key; the paths it deleted.
    pub fn delete(dir: &Path) -> Result<Vec<PathBuf>> {
        let mut deleted = Vec::new();
        for path in [token_path(dir), key_path(dir), record_path(dir)] {
            match std::fs::remove_file(&path) {
                Ok(()) => deleted.push(path),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e).with_context(|| format!("deleting {}", path.display())),
            }
        }
        Ok(deleted)
    }
}

/// The machine token.
pub fn read_token(dir: &Path) -> Result<MachineToken> {
    let path = token_path(dir);
    let text = Zeroizing::new(
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?,
    );
    serde_json::from_value(serde_json::Value::String(text.trim().to_owned()))
        .with_context(|| format!("{} does not hold a machine token", path.display()))
}

/// The organisation key.
pub fn read_key(dir: &Path) -> Result<OrgKey> {
    let path = key_path(dir);
    let text = Zeroizing::new(
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?,
    );
    OrgKey::from_hex(&text)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("reading {}", path.display()))
}
