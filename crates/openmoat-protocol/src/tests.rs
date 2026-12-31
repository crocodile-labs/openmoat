//! The crate's tests: shapes against their patterns, the metadata-only
//! guarantee, versions, the witness text, and the committed schemas and
//! examples against the types.

mod compat;
mod examples;
mod metadata;
mod repository;
mod samples;
mod schemas;
mod shapes;
mod v1_1;
mod v1_2;
mod v1_3;
mod v1_4;
mod v1_5;
mod validator;
mod version;
mod witness;

use std::path::PathBuf;

/// `spec/protocol/v1/` in the repository.
fn spec_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec/protocol/v1")
}
