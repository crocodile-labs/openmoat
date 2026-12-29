//! The layer's file: the bundle an administrator installed, whole, as one
//! JSON document, so no reader ever sees half of one.

use std::collections::BTreeMap;

use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::integrity::sha256_hex;
use crate::team::{Bundle, Manifest, RuleFile, bundle};

const VERSION: u32 = 1;

/// The file as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub version: u32,
    /// The allowed-signers line of the key the bundle was verified with.
    pub signer: String,
    /// The bundle's manifest, as it was signed.
    pub manifest: String,
    /// The manifest's signature.
    pub signature: String,
    /// Each rule file's text, by its name in the manifest.
    pub files: BTreeMap<String, String>,
    /// When it was installed (ms since the epoch).
    pub installed_at_ms: i64,
}

/// Whether `bytes` are a layer's file from a newer OpenMoat.
pub fn is_newer(bytes: &[u8]) -> bool {
    serde_json::from_slice(bytes).is_ok_and(|Version { version }| version > VERSION)
}

impl Record {
    /// The record of `bundle`, verified with the key of `signer`.
    pub fn of(bundle: &Bundle, signer: &str) -> Self {
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        let files = bundle.files.iter();
        Self {
            version: VERSION,
            signer: signer.to_owned(),
            manifest: text(&bundle.manifest_bytes),
            signature: text(&bundle.signature),
            files: files.map(|f| (f.name.clone(), f.text.clone())).collect(),
            installed_at_ms: crate::time::now_ms(),
        }
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut bytes = serde_json::to_vec(self).context("writing the layer")?;
        bytes.push(b'\n');
        Ok(bytes)
    }
}

/// The version alone, so a file from a newer OpenMoat is named as one and
/// not by the first field this build does not know.
#[derive(Deserialize)]
struct Version {
    version: u32,
}

/// The administrator's layer, read and checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    pub record: Record,
    pub manifest: Manifest,
    pub files: Vec<RuleFile>,
}

impl Layer {
    /// The name its signing key was installed under.
    pub fn signer_name(&self) -> &str {
        let words = self.record.signer.split_whitespace();
        words.into_iter().next().unwrap_or_default()
    }

    /// The SHA-256 of its manifest: the whole bundle's identity.
    pub fn digest(&self) -> String {
        sha256_hex(self.record.manifest.as_bytes())
    }

    /// How many deny and review rules it holds.
    pub fn rule_count(&self) -> (usize, usize) {
        self.files.iter().fold((0, 0), |(deny, review), file| {
            (
                deny + file.rules.deny.len(),
                review + file.rules.review.len(),
            )
        })
    }

    /// The layer in the file's `bytes`: every rule file the manifest names,
    /// and no other, with the digest it gives.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let Version { version } = serde_json::from_slice(bytes).context("the file is damaged")?;
        ensure!(
            version == VERSION,
            "the file has version {version}; this OpenMoat reads {VERSION}: update OpenMoat"
        );
        let record: Record = serde_json::from_slice(bytes).context("the file is damaged")?;
        let manifest = Manifest::parse(&record.manifest)?;
        let named = manifest.files();
        ensure!(
            named.len() == record.files.len(),
            "the file does not hold the rule files its manifest names"
        );
        let files = named
            .into_iter()
            .map(|(name, _, sha256)| {
                let text = record
                    .files
                    .get(name)
                    .with_context(|| format!("rule file `{name}` is missing"))?;
                ensure!(
                    sha256_hex(text.as_bytes()) == sha256,
                    "rule file `{name}` does not match the digest its manifest gives it"
                );
                Ok(RuleFile {
                    name: name.to_owned(),
                    text: text.clone(),
                    rules: bundle::parse_rules(name, text)?,
                })
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            record,
            manifest,
            files,
        })
    }
}
