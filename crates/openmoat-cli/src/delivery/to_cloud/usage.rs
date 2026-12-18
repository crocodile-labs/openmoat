//! Claude Code's token totals per model, from its session transcripts
//! (ADR-153 decision 5, ADR-167), read only when the Cloud sink shares
//! `usage`. Claude Code's hooks carry neither model nor tokens; each
//! assistant line of the transcript (`projects/<project>/<session id>.jsonl`
//! under its configuration directory) carries `message.model` and
//! `message.usage`.
//!
//! Each line is parsed into the few fields kept, [`Line`]: the message's id,
//! its model and the numbers of its usage. Everything else in the line,
//! prompt and answer text included, is skipped by the parser and never kept,
//! matched, logged, written or sent.
//!
//! The totals are cumulative: every report repeats them, so Cloud counts a
//! resent batch once. How far each transcript was read is kept in
//! `usage.json` beside the sink's state, only to save reading it again; a
//! lost or reset file costs one full read, never a double count.

use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File};
use std::io::{BufRead as _, BufReader, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};

use anyhow::Result;
use openmoat_protocol::ids::ModelName;
use serde::{Deserialize, Serialize};

/// The cache of how far each transcript was read, in the delivery directory.
const CACHE_FILE: &str = "usage.json";
/// The sessions the cache keeps, the most recently read.
const MAX_SESSIONS: usize = 64;
/// How many message ids are remembered per session: Claude Code writes each
/// content block of one answer as its own line, every one with the answer's
/// id and the same usage, so a repeated id is counted once.
const RECENT_IDS: usize = 32;
/// A transcript's name after the session id.
const TRANSCRIPT_SUFFIX: &str = ".jsonl";
/// The `type` of an answer's line.
const ASSISTANT: &str = "assistant";

/// One model's totals in one session.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    /// Input tokens, the ones written to the prompt cache included.
    pub input: u64,
    /// Output tokens.
    pub output: u64,
    /// Input tokens read from the prompt cache.
    pub cached: u64,
    /// Of `input`, the tokens written to the prompt cache (v1.2, ADR-169).
    /// No serde default: a cache saved before it does not read, so its
    /// transcripts are read again from the start and this counts them all.
    pub cache_write: u64,
}

/// What is kept of one transcript line; serde skips every other field.
#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type")]
    kind: Option<String>,
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    id: Option<String>,
    model: Option<String>,
    usage: Option<Usage>,
}

#[derive(Deserialize)]
#[expect(
    clippy::struct_field_names,
    reason = "the names are the transcript's own"
)]
struct Usage {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
}

/// How far one session's transcript was read, and its totals so far.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Read {
    path: PathBuf,
    offset: u64,
    recent: VecDeque<String>,
    totals: BTreeMap<String, Totals>,
    last_ms: i64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Cache {
    sessions: BTreeMap<String, Read>,
}

/// How far each session's transcript was read, cached in the delivery
/// directory so the next delivery reads on from there.
pub struct Transcripts {
    cache_path: PathBuf,
    cache: Cache,
}

impl Transcripts {
    /// The cache in `delivery_dir`; a cache that does not read starts empty.
    pub fn open(delivery_dir: &Path) -> Self {
        let cache_path = delivery_dir.join(CACHE_FILE);
        let cache = fs::read(&cache_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { cache_path, cache }
    }

    /// Session `session`'s totals by model, from its transcript in one of the
    /// project folders under `dir` (the host's [`transcripts`] folder), read up
    /// to its last whole line; none when it has none or it cannot be read.
    ///
    /// [`transcripts`]: openmoat_hosts::HostSpec::transcripts
    pub fn totals(
        &mut self,
        dir: &Path,
        session: &str,
        now_ms: i64,
    ) -> BTreeMap<ModelName, Totals> {
        if !crate::proxy_session::plain_session(session) {
            return BTreeMap::new();
        }
        let mut read = self.cache.sessions.remove(session).unwrap_or_default();
        if !read.path.is_file() {
            read = Read {
                path: find(dir, session).unwrap_or_default(),
                ..Read::default()
            };
        }
        if read.path.is_file() && read_on(&mut read).is_err() {
            read = Read::default();
        }
        read.last_ms = now_ms;
        let totals = read
            .totals
            .iter()
            .filter_map(|(model, t)| Some((ModelName::new(model).ok()?, *t)))
            .collect();
        self.cache.sessions.insert(session.to_owned(), read);
        totals
    }

    /// Keep the cache, at most [`MAX_SESSIONS`] of the most recently read.
    pub fn save(mut self) -> Result<()> {
        while self.cache.sessions.len() > MAX_SESSIONS {
            let oldest = self
                .cache
                .sessions
                .iter()
                .min_by_key(|(_, r)| r.last_ms)
                .map(|(id, _)| id.clone());
            if let Some(id) = oldest {
                self.cache.sessions.remove(&id);
            }
        }
        crate::home::write_private(&self.cache_path, &serde_json::to_vec(&self.cache)?)
    }
}

/// The transcript of `session` in one of the project folders under `dir`.
fn find(dir: &Path, session: &str) -> Option<PathBuf> {
    let name = format!("{session}{TRANSCRIPT_SUFFIX}");
    fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|project| project.path().join(&name))
        .find(|path| path.is_file())
}

/// Read `read`'s transcript on from its offset to its last whole line. A
/// file shorter than the offset was replaced: it is read again from the start.
fn read_on(read: &mut Read) -> std::io::Result<()> {
    let mut file = File::open(&read.path)?;
    if file.metadata()?.len() < read.offset {
        *read = Read {
            path: read.path.clone(),
            ..Read::default()
        };
    }
    file.seek(SeekFrom::Start(read.offset))?;
    let mut lines = BufReader::new(file);
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = lines.read_until(b'\n', &mut line)?;
        if n == 0 || line.last() != Some(&b'\n') {
            return Ok(());
        }
        read.offset += u64::try_from(n).unwrap_or(u64::MAX);
        if let Ok(parsed) = serde_json::from_slice::<Line>(&line) {
            count(read, parsed);
        }
    }
}

/// Add one answer's usage to its model's totals, once per answer id.
fn count(read: &mut Read, line: Line) {
    let Some(Message {
        id,
        model: Some(model),
        usage: Some(usage),
    }) = line
        .message
        .filter(|_| line.kind.as_deref() == Some(ASSISTANT))
    else {
        return;
    };
    let Ok(model) = ModelName::new(&model) else {
        return;
    };
    if let Some(id) = id {
        if read.recent.contains(&id) {
            return;
        }
        if read.recent.len() == RECENT_IDS {
            read.recent.pop_front();
        }
        read.recent.push_back(id);
    }
    let t = read.totals.entry(model.as_str().to_owned()).or_default();
    let n = |v: Option<u64>| v.unwrap_or(0);
    t.input = t
        .input
        .saturating_add(n(usage.input_tokens))
        .saturating_add(n(usage.cache_creation_input_tokens));
    t.output = t.output.saturating_add(n(usage.output_tokens));
    t.cached = t.cached.saturating_add(n(usage.cache_read_input_tokens));
    t.cache_write = t
        .cache_write
        .saturating_add(n(usage.cache_creation_input_tokens));
}

#[cfg(test)]
mod tests;
