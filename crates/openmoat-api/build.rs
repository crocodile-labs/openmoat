//! Embeds the built local console (ADR-157 decision 4): every file of
//! `packages/console/dist-local` (or of `OPENMOAT_CONSOLE_DIST`), as
//! `include_bytes!`, in a table `assets.rs` serves. Without a build there,
//! the table is empty and `openmoat serve` says how to build it.
//!
//! Only the file types a browser needs for the page are taken (no source
//! maps), names are checked to be plain relative paths, and the whole is
//! capped at [`MAX_TOTAL`] so a stray file cannot bloat the binary.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

/// The most the embedded console may weigh.
const MAX_TOTAL: u64 = 6 * 1024 * 1024;

/// The extensions embedded, and the content type each is served with.
const TYPES: &[(&str, &str)] = &[
    ("html", "text/html; charset=utf-8"),
    ("js", "text/javascript; charset=utf-8"),
    ("css", "text/css; charset=utf-8"),
    ("woff2", "font/woff2"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("ico", "image/x-icon"),
];

fn main() {
    println!("cargo:rerun-if-env-changed=OPENMOAT_CONSOLE_DIST");
    println!("cargo:rerun-if-changed=build.rs");
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let console = manifest.join("../../packages/console");
    let dist = env::var_os("OPENMOAT_CONSOLE_DIST")
        .map_or_else(|| console.join("dist-local"), PathBuf::from);
    if dist.is_dir() {
        println!("cargo:rerun-if-changed={}", dist.display());
    } else if console.is_dir() {
        // A build appearing later changes this folder.
        println!("cargo:rerun-if-changed={}", console.display());
    }
    let mut files = Vec::new();
    if dist.is_dir() {
        walk(&dist, &dist, &mut files);
    }
    files.sort();
    let total: u64 = files
        .iter()
        .map(|(_, path, _)| fs::metadata(path).map_or(0, |m| m.len()))
        .sum();
    assert!(
        total <= MAX_TOTAL,
        "the console build in {} is {total} bytes, over the {MAX_TOTAL} the binary embeds",
        dist.display()
    );
    let mut out = String::from(
        "/// The embedded console: (path, content type, bytes).\n\
         pub static FILES: &[(&str, &str, &[u8])] = &[\n",
    );
    for (name, path, kind) in &files {
        let path = path.canonicalize().expect("a console file's path");
        writeln!(
            out,
            "    ({name:?}, {kind:?}, include_bytes!({:?})),",
            path.display().to_string()
        )
        .expect("writing to a string");
    }
    out.push_str("];\n");
    let target = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("console_assets.rs");
    fs::write(target, out).expect("writing console_assets.rs");
}

/// Every file under `dir` with a served extension, as (its path from
/// `root` with `/`, its path, its content type).
fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf, &'static str)>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .expect("reading the console build")
        .filter_map(Result::ok)
        .collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            walk(root, &path, out);
            continue;
        }
        if !kind.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        let Some((_, content_type)) = TYPES.iter().find(|(e, _)| *e == ext) else {
            continue;
        };
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        let parts: Vec<&str> = rel
            .components()
            .filter_map(|c| c.as_os_str().to_str())
            .collect();
        let plain = parts.iter().all(|p| {
            !p.is_empty()
                && !p.starts_with('.')
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        });
        if plain {
            out.push((parts.join("/"), path, content_type));
        }
    }
}
