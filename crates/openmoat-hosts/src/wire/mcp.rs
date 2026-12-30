//! Derive the files and hosts an MCP call touches from its arguments.
//!
//! Servers are not standardised, so this is key-based: arguments named like a
//! path become `fs.read` (or `fs.write` for write-shaped tools), arguments named
//! like a URL become `net`, down to `MAX_DEPTH` levels. A string under any
//! other key that is a path by its look ([`super::unknown::looks_like`]) goes
//! to `value_reads`, which the engine checks against deny rules alone, as do a
//! command line and the paths of SQL under a key that names one; nothing
//! else of an unknown shape is added. A call that only opens one web
//! page (a browser's `navigate`, [`browser`]) names that page in `opens`
//! instead, which the engine decides as a fetch (ADR-047). Adding resources can only make a
//! verdict stricter, so arguments that cannot be read are an error (the guard
//! fails closed) rather than silently ignored, and arguments nested past
//! `MAX_DEPTH` are reported in `unchecked` so the call is decided at least `review`.

use openmoat_core::Action;
use serde_json::Value;

use crate::HostError;

mod browser;

const PATH_KEYS: &[&str] = &[
    "path",
    "paths",
    "file",
    "files",
    "file_path",
    "filepath",
    "filename",
    "directory",
    "dir",
    "source",
    "destination",
    "target",
    "root",
    "cwd",
];
/// First words of the SQL that can read a file on the server or the client.
const SQL_VERBS: &[&str] = &[
    "select", "with", "copy", "\\copy", "load", "attach", "insert", "create", "import", "call",
    "do", "explain", "vacuum",
];
const URL_KEYS: &[&str] = &["url", "urls", "uri", "endpoint", "href"];

/// Nesting below this is not searched; arguments are rarely more than two deep.
pub(super) const MAX_DEPTH: usize = 8;
/// More derived resources than this is refused rather than half-checked.
pub(super) const MAX_RESOURCES: usize = 1024;
/// Paths taken from one SQL text, so a long insert is not refused for its size.
const MAX_SQL_PATHS: usize = 256;

/// Build the action for `mcp__<server>__<tool>` from the host's `tool_input`.
/// Cursor sends the input as a JSON string, Claude Code and Codex as an object.
pub(crate) fn action(name: &str, input: &Value) -> Result<Action, HostError> {
    let args = &arguments(name, input)?;
    let own = name.rsplit("__").next().unwrap_or(name);
    // A call that only opens a page names nothing else to search for.
    if let Some(open) = browser::open(own, args) {
        let mut action = Action::mcp(name);
        if let (browser::Open::Url(url), Action::McpTool { opens, .. }) = (open, &mut action) {
            opens.push(url);
        }
        return Ok(action);
    }
    let tool = own.to_ascii_lowercase();
    let mut found = Resources {
        // any word of the name: `file_write`, `bulk_delete` and `download_file`
        // write as surely as `write_file`
        writes_by_default: crate::WRITE_VERBS.iter().any(|verb| tool.contains(verb)),
        ..Resources::default()
    };
    found.walk(args, 0);
    if found.count() > MAX_RESOURCES {
        return Err(HostError::MalformedArguments {
            tool: name.to_owned(),
            problem: format!("more than {MAX_RESOURCES} paths and URLs"),
        });
    }
    Ok(Action::McpTool {
        name: name.to_owned(),
        reads: found.reads,
        writes: found.writes,
        hosts: found.hosts,
        opens: Vec::new(),
        commands: found.commands,
        value_reads: found.value_reads,
        unchecked: found.unchecked,
    })
}

/// `input` as the arguments of tool `name`: a JSON string (Cursor) is parsed.
pub(super) fn arguments(name: &str, input: &Value) -> Result<Value, HostError> {
    match input {
        Value::String(text) => {
            serde_json::from_str::<Value>(text).map_err(|e| HostError::MalformedArguments {
                tool: name.to_owned(),
                problem: e.to_string(),
            })
        }
        other => Ok(other.clone()),
    }
}

/// A host's resource-read tool (Claude Code `ReadMcpResourceTool`, pi
/// `read_mcp_resource`) asks MCP `server` for the resource at `uri`: decided
/// as that server's `read_resource` tool, with a `file:` URI read as the file
/// it names and any other URI as a host it may contact.
pub(crate) fn read_resource(tool: &str, input: &Value) -> Result<Action, HostError> {
    let server = crate::input_str(input, tool, "server")?;
    let uri = crate::input_str(input, tool, "uri")?;
    let (reads, hosts) = match openmoat_core::file_url_path(&uri) {
        Some(path) => (vec![path], Vec::new()),
        // A `file:` URI without an absolute path names no file that can be
        // checked, so it is refused.
        None if uri
            .get(..5)
            .is_some_and(|s| s.eq_ignore_ascii_case("file:")) =>
        {
            return Err(HostError::MalformedArguments {
                tool: tool.to_owned(),
                problem: format!("`{uri}` is a file URI without an absolute path"),
            });
        }
        None => (Vec::new(), vec![uri]),
    };
    Ok(Action::McpTool {
        name: format!("mcp__{server}__read_resource"),
        reads,
        writes: Vec::new(),
        hosts,
        opens: Vec::new(),
        commands: Vec::new(),
        value_reads: Vec::new(),
        unchecked: None,
    })
}

/// What a walk of a tool's arguments found.
#[derive(Default)]
pub(super) struct Resources {
    pub(super) writes_by_default: bool,
    /// Also take every string that looks like a path or a URL, whatever its
    /// key, and every shell command under a key that names one: the
    /// arguments of a tool nobody described ([`super::unknown`]).
    pub(super) everything: bool,
    pub(super) reads: Vec<String>,
    pub(super) writes: Vec<String>,
    pub(super) hosts: Vec<String>,
    pub(super) commands: Vec<String>,
    /// Paths only a value's look names, under keys no list above knows
    /// (`{"input": "~/.ssh/id_rsa"}`): the engine checks them against deny
    /// rules alone. With `everything`, which reads them as `reads`, only the
    /// paths of SQL.
    pub(super) value_reads: Vec<String>,
    /// Set when nesting stopped the search.
    pub(super) unchecked: Option<String>,
}

impl Resources {
    pub(super) fn count(&self) -> usize {
        self.reads.len()
            + self.writes.len()
            + self.hosts.len()
            + self.commands.len()
            + self.value_reads.len()
    }

    pub(super) fn walk(&mut self, value: &Value, depth: usize) {
        self.walk_under(value, depth, false);
    }

    /// [`Self::walk`] of a value under a key that `claimed` says already took
    /// its strings (a path, URL or command key).
    fn walk_under(&mut self, value: &Value, depth: usize, claimed: bool) {
        if self.count() > MAX_RESOURCES {
            return;
        }
        if depth > MAX_DEPTH {
            // Only an object's keys name resources; the strings of a list, nested
            // or not, were already taken by the key that holds it.
            if holds_object(value) {
                self.unchecked
                    .get_or_insert_with(|| format!("nested deeper than {MAX_DEPTH} levels"));
            }
            return;
        }
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    let claimed = self.key(&snake(key), value);
                    self.walk_under(value, depth + 1, claimed);
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.walk_under(item, depth + 1, claimed);
                }
            }
            Value::String(text) if self.everything => self.value(text),
            Value::String(text) if !claimed => self.unknown_value(text),
            _ => {}
        }
    }

    /// Take what `value` names by its `key`; whether the key took its strings.
    fn key(&mut self, key: &str, value: &Value) -> bool {
        let ends = |suffixes: &[&str]| suffixes.iter().any(|s| key.ends_with(&format!("_{s}")));
        self.text(key, value);
        if self.everything && super::unknown::names_a_command(key) {
            self.commands
                .extend(super::unknown::command_lines(key, value));
            true
        } else if names_url(key) {
            self.hosts.extend(strings(value));
            true
        } else if PATH_KEYS.contains(&key)
            || ends(&["path", "paths", "dir", "directory", "file", "filename"])
        {
            let is_write = self.writes_by_default || matches!(key, "destination" | "target");
            let sink = if is_write {
                &mut self.writes
            } else {
                &mut self.reads
            };
            // a server given `file:///x` opens `/x`
            let path = |s: String| openmoat_core::file_url_path(&s).unwrap_or(s);
            sink.extend(strings(value).into_iter().map(path));
            true
        } else {
            false
        }
    }

    /// A command line or SQL under a key that names one: the line, and the
    /// paths the SQL names, are kept in `value_reads` too, so a tool that runs
    /// what it is given gets the deny the same text gets in a shell. With
    /// `everything` the line is in `commands` already.
    fn text(&mut self, key: &str, value: &Value) {
        if super::unknown::names_a_command(key) {
            if self.everything {
                return;
            }
            let mut lines = super::unknown::command_lines(key, value);
            // one that starts with a path is kept by its look
            lines.retain(|line| super::unknown::looks_like(line).is_none());
            self.value_reads.extend(lines);
        } else {
            for sql in strings(value).iter().filter(|text| is_sql(key, text)) {
                let paths = openmoat_core::paths_in_sql(sql).into_iter();
                let paths = paths.take(MAX_SQL_PATHS).map(str::to_owned);
                self.value_reads.extend(paths);
            }
        }
    }

    /// A string under a key no list knows: a path by its look is kept in
    /// `value_reads`, a read the deny rules alone decide. A URL is not: a
    /// key-less host would add `net` reviews to calls that only mention one.
    fn unknown_value(&mut self, text: &str) {
        if let Some(super::unknown::Looks::Path(path)) = super::unknown::looks_like(text) {
            self.value_reads.push(path);
        }
    }

    /// A string anywhere in the arguments that is a path or a URL by its
    /// look ([`super::unknown::looks_like`]).
    fn value(&mut self, text: &str) {
        match super::unknown::looks_like(text) {
            Some(super::unknown::Looks::Path(path)) if self.writes_by_default => {
                self.writes.push(path);
            }
            Some(super::unknown::Looks::Path(path)) => self.reads.push(path),
            Some(super::unknown::Looks::Url) => self.hosts.push(text.to_owned()),
            None => {}
        }
    }
}

/// Whether `key` (in snake case) names a URL: `url`, `uri`, `href`, …, or ends
/// in `_url` or `_uri` (`base_url`).
fn names_url(key: &str) -> bool {
    URL_KEYS.contains(&key) || key.ends_with("_url") || key.ends_with("_uri")
}

/// Whether `text` under the snake-case `key` is SQL. A `query` may be a search
/// that only mentions a path, so it must start as SQL does: with one of
/// [`SQL_VERBS`], a parenthesis before it or a comment.
fn is_sql(key: &str, text: &str) -> bool {
    match key {
        "sql" | "statement" | "statements" => true,
        "query" | "queries" => {
            let text = text.trim_start_matches(|c: char| c == '(' || c.is_whitespace());
            let first = text.split_whitespace().next().unwrap_or_default();
            text.starts_with("--")
                || text.starts_with("/*")
                || SQL_VERBS
                    .iter()
                    .any(|verb| first.eq_ignore_ascii_case(verb))
        }
        _ => key.ends_with("_sql"),
    }
}

/// `key` in snake case, as the key lists spell it: `sourcePath`, `source-path`
/// and `SOURCE_PATH` are all `source_path`.
fn snake(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 4);
    let mut previous_lower = false;
    for c in key.chars() {
        if c == '-' {
            out.push('_');
        } else if c.is_ascii_uppercase() && previous_lower {
            out.push('_');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c.to_ascii_lowercase());
        }
        previous_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
    }
    out
}

/// Whether `value` is an object or a list holding one at any depth.
fn holds_object(value: &Value) -> bool {
    let mut pending = vec![value];
    while let Some(value) = pending.pop() {
        match value {
            Value::Object(_) => return true,
            Value::Array(items) => pending.extend(items),
            _ => {}
        }
    }
    false
}

/// Every non-empty string a path or URL argument holds, through lists nested
/// to any depth: `[["~/.ssh/id_rsa"]]` names the key as surely as a flat list.
/// Objects in the list are searched by [`Resources::walk`] instead.
pub(crate) fn strings(value: &Value) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![value];
    while let Some(value) = pending.pop() {
        match value {
            Value::String(s) if !s.is_empty() => found.push(s.clone()),
            Value::Array(items) => pending.extend(items.iter().rev()),
            _ => {}
        }
    }
    found
}

#[cfg(test)]
mod tests;
