//! A team bundle fetched over HTTPS (ADR-155): the descriptor at the address
//! the person gives, then each file it names, relative to that address, into
//! a private folder where [`bundle::verify`] checks it as any other.
//!
//! Nothing the server says is trusted. Only `https` is spoken (`http` to this
//! machine in a debug build, for the tests), no redirect is followed, each file
//! and the whole download are limited, and a path is a
//! [`BundlePath`]: plain names, no `..`,
//! so a file is always under the descriptor's own folder. The bundle counts only
//! when the team's own key signed its manifest and the descriptor names exactly
//! the files that manifest does. The machine token goes only to the Cloud this
//! machine is enrolled with.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Result, bail, ensure};
use openmoat_protocol::report::ApplyFailure;
use openmoat_protocol::team::{BundleFile, BundlePath, TeamBundleDescriptor};
use openmoat_proxy::{Endpoint, MAX_BODY, PostError, Poster, Roots, SystemResolver};

use super::bundle::{
    self, Bundle, MANIFEST, MAX_FILE_BYTES, MAX_FILES, Refused, SIGNATURE, refused,
};
use crate::audit_witness::CloudCredential;
use crate::home::{Home, create_private_dir, write_private};
use crate::integrity::sha256_hex;

/// Each step of a request (connect, write, read) gets this long.
const STEP_TIMEOUT: Duration = Duration::from_secs(15);
/// The whole bundle gets this long, however slowly the server sends it.
const FETCH_TIMEOUT: Duration = Duration::from_mins(3);

/// Said when what was downloaded does not fit together: the team may have
/// published between two requests.
const MAY_HAVE_CHANGED: &str = "Nothing was changed. The bundle may have changed during the \
                                download: run the command again";

/// Said when the manifest is signed with another key. Every file came as its
/// descriptor states, so running the command again changes nothing.
const OTHER_KEY: &str = "Nothing was changed. If the team has a new key, get its `--signer` line \
                         from the team's admin, not from the server, then run `openmoat team leave` \
                         if this machine has joined, and `openmoat team join` with that line";

/// Whether `source` is an address rather than a folder.
pub fn is_url(source: &str) -> bool {
    source.contains("://")
}

/// Where a bundle is fetched from.
pub struct Source {
    descriptor: Endpoint,
    credential: Option<CloudCredential>,
    poster: Poster,
    until: Instant,
}

impl Source {
    /// The descriptor at `url`.
    pub fn open(home: &Home, url: &str) -> Result<Self> {
        ensure!(
            !url.contains('?') && !url.ends_with('/'),
            "`{url}` is not the address of a team bundle's descriptor: one ends in a file's name, \
             such as `descriptor.json`, and has no query"
        );
        Ok(Self {
            descriptor: crate::cloud::api(url)?,
            credential: CloudCredential::load(home),
            poster: Poster::new(&Roots::System, Box::new(SystemResolver))?,
            until: Instant::now() + FETCH_TIMEOUT,
        })
    }

    /// What the server offers this machine now.
    pub fn descriptor(&self) -> Result<TeamBundleDescriptor> {
        let Some(bytes) = self.get(&self.descriptor, MAX_BODY)? else {
            bail!(
                "{} offers this machine no team bundle (HTTP 404)",
                self.descriptor.host
            );
        };
        openmoat_protocol::read_message(&bytes)
            .map_err(|e| anyhow::Error::msg(format!("the team bundle's descriptor: {e}")))
    }

    /// The bundle `descriptor` describes, verified against the allowed-signers
    /// file `signers`.
    pub fn bundle(
        &self,
        home: &Home,
        descriptor: &TeamBundleDescriptor,
        signers: &Path,
    ) -> Result<Bundle> {
        bundle::in_staging(|dir| {
            self.download(descriptor, dir)?;
            let bundle = bundle::verify(home, signers, dir)?;
            check_described(descriptor, &bundle)?;
            Ok(bundle)
        })
        .map_err(|e| match e.downcast_ref::<Refused>().map(|r| r.reason) {
            Some(reason @ ApplyFailure::DigestMismatch) => {
                refused(reason, format!("{e:#}. {MAY_HAVE_CHANGED}"))
            }
            Some(reason @ ApplyFailure::WrongSigner) => {
                refused(reason, format!("{e:#}. {OTHER_KEY}"))
            }
            _ => e,
        })
    }

    fn download(&self, descriptor: &TeamBundleDescriptor, dir: &Path) -> Result<()> {
        if descriptor.files.len() > MAX_FILES {
            return Err(refused(
                ApplyFailure::TooLarge,
                format!("refusing the bundle: it names more than {MAX_FILES} rule files"),
            ));
        }
        let (manifest, signature) = (&descriptor.manifest, &descriptor.signature);
        if manifest.path.as_str() != MANIFEST || signature.path.as_str() != SIGNATURE {
            return Err(misdescribed());
        }
        for file in [manifest, signature].into_iter().chain(&descriptor.files) {
            let bytes = self.file(file)?;
            let path = dir.join(file.path.as_str());
            if let Some(parent) = path.parent() {
                create_private_dir(parent)?;
            }
            write_private(&path, &bytes)?;
        }
        Ok(())
    }

    /// `file`, as the descriptor states it.
    fn file(&self, file: &BundleFile) -> Result<Vec<u8>> {
        let path = file.path.as_str();
        let max = usize::try_from(MAX_FILE_BYTES)?;
        match self.get(&beside(&self.descriptor, &file.path), max)? {
            Some(bytes) if sha256_hex(&bytes) == file.sha256.as_str() => Ok(bytes),
            Some(_) => Err(refused(
                ApplyFailure::DigestMismatch,
                format!("refusing the bundle: `{path}` is not the file its descriptor states"),
            )),
            None if path == SIGNATURE => Err(refused(
                ApplyFailure::Unsigned,
                format!("refusing the bundle: it has no signature ({SIGNATURE}, HTTP 404)"),
            )),
            None => Err(refused(
                ApplyFailure::FetchFailed,
                format!(
                    "the server does not have the bundle's `{path}` (HTTP 404). {MAY_HAVE_CHANGED}"
                ),
            )),
        }
    }

    /// The body at `endpoint`; `None` for a `404`.
    fn get(&self, endpoint: &Endpoint, max: usize) -> Result<Option<Vec<u8>>> {
        let agent = format!("openmoat/{}", env!("CARGO_PKG_VERSION"));
        let mut headers = vec![("User-Agent", agent.as_str())];
        let bearer = self
            .credential
            .as_ref()
            .and_then(|c| c.bearer_for(endpoint));
        headers.extend(bearer.map(|bearer| ("Authorization", bearer)));
        // An error names the host and the path, never a header's value.
        let failed = |why: String| {
            let what = format!("fetching {} from {}", endpoint.path, endpoint.host);
            refused(ApplyFailure::FetchFailed, format!("{what}: {why}"))
        };
        let answer = self
            .poster
            .get_file(endpoint, &headers, STEP_TIMEOUT, max, self.until)
            .map_err(|e| match e {
                PostError::TooLarge(_) => refused(
                    ApplyFailure::TooLarge,
                    format!("refusing the bundle: {}: {e}", endpoint.path),
                ),
                e => failed(e.to_string()),
            })?;
        match answer.status {
            200 => match answer.body {
                Some(body) => Ok(Some(body)),
                None => Err(failed("the answer was not read whole".to_owned())),
            },
            404 => Ok(None),
            401 if bearer.is_some() => Err(failed(
                "HTTP 401: Cloud does not accept this machine's token".to_owned(),
            )),
            401 => Err(failed(
                "HTTP 401: it asks for a token, and this machine's goes only to the Cloud it is \
                 enrolled with (`openmoat cloud status`)"
                    .to_owned(),
            )),
            status @ 300..=399 => Err(failed(format!("HTTP {status}: no redirect is followed"))),
            status => Err(failed(format!("HTTP {status}"))),
        }
    }
}

/// Where the bundle's file `path` is: relative to the descriptor's address, so
/// on its origin and in or under its folder.
fn beside(descriptor: &Endpoint, path: &BundlePath) -> Endpoint {
    let folder = descriptor
        .path
        .rsplit_once('/')
        .map_or("", |(folder, _)| folder);
    let mut endpoint = descriptor.clone();
    endpoint.path = format!("{folder}/{}", path.as_str());
    endpoint
}

fn misdescribed() -> anyhow::Error {
    refused(
        ApplyFailure::DigestMismatch,
        "refusing the bundle: its descriptor does not name the files, the team and the serial \
         that its signed manifest does",
    )
}

/// Refuse a descriptor that says anything else than the signed manifest: a
/// file the manifest does not name, or names with another digest, one left
/// out, another team or serial.
fn check_described(descriptor: &TeamBundleDescriptor, bundle: &Bundle) -> Result<()> {
    let described: BTreeSet<(&str, &str)> = descriptor
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.sha256.as_str()))
        .collect();
    let signed: BTreeSet<(&str, &str)> = bundle
        .manifest
        .files()
        .into_iter()
        .map(|(_, path, sha)| (path, sha))
        .collect();
    let same = described == signed
        && descriptor.team.as_str() == bundle.manifest.name
        && descriptor.serial == bundle.manifest.serial;
    if same { Ok(()) } else { Err(misdescribed()) }
}

#[cfg(test)]
mod tests;
