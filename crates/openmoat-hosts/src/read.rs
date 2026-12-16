//! Reading the files a host's spec names into JSON: its MCP server files in
//! their syntax ([`McpSyntax`]), its project settings files, and the program a
//! server definition starts in its form ([`McpCommandForm`]). The CLI reads
//! them so, and so does `openmoat-check`, so both see what the host loads.

use std::path::Path;

use serde_json::{Map, Value};
use toml_edit::{DocumentMut, Item};

use crate::json5::{self, Json5Error};
use crate::{McpCommandForm, McpSyntax};

/// Why a host's file could not be read.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// An MCP file that is not JSON.
    #[error("parsing JSON")]
    Json(#[source] serde_json::Error),
    /// An MCP file that is not TOML.
    #[error("parsing TOML")]
    Toml(#[source] toml_edit::TomlError),
    /// An MCP file that is not JSON5.
    #[error("parsing JSON5")]
    Json5(#[source] Json5Error),
    /// An MCP file that is not YAML; the reader's message comes after the
    /// context, as one text.
    #[error("parsing YAML: {0}")]
    Yaml(String),
    /// A settings file (shown) that is not UTF-8.
    #[error("{0} is not UTF-8")]
    NotUtf8(String, #[source] std::str::Utf8Error),
    /// A settings file (shown) read as JSON with comments that is not.
    #[error("{0} is not valid JSON with comments")]
    NotJsonWithComments(String, #[source] Json5Error),
    /// A settings file (shown) that is not TOML.
    #[error("{0} is not valid TOML")]
    NotToml(String, #[source] toml_edit::TomlError),
    /// A settings file (shown) that is not JSON.
    #[error("{0} is not valid JSON")]
    NotJson(String, #[source] serde_json::Error),
    /// A settings file (shown) whose value is not an object.
    #[error("{0} is not a JSON object")]
    NotObject(String),
    /// A TOML settings file (shown) whose value is not a table.
    #[error("{0} is not a TOML table")]
    NotTable(String),
}

/// The document `text`, a file in `syntax`, holds; an empty object for an
/// empty JSON or JSON5 file.
pub fn mcp_document(syntax: McpSyntax, text: &str) -> Result<Value, ReadError> {
    Ok(match syntax {
        McpSyntax::Json if text.trim().is_empty() => Value::Object(Map::new()),
        McpSyntax::Json => serde_json::from_str(text).map_err(ReadError::Json)?,
        McpSyntax::Toml => {
            let doc: DocumentMut = text.parse().map_err(ReadError::Toml)?;
            toml_to_json(doc.as_item())
        }
        McpSyntax::Json5 => json5::parse_or_empty(text).map_err(ReadError::Json5)?.value,
        McpSyntax::Yaml => crate::yaml_hooks::parse(text).map_err(ReadError::Yaml)?,
    })
}

/// The settings object `bytes` (read from `path`) hold; an error for text that
/// is not one JSON object. With `comments`, the host reads its files as JSON
/// with comments and trailing commas, read here as JSON5; a `.toml` file is
/// read as TOML.
pub fn settings_object(
    path: &Path,
    bytes: &[u8],
    comments: bool,
) -> Result<Map<String, Value>, ReadError> {
    let shown = || path.display().to_string();
    if comments {
        let text = std::str::from_utf8(bytes).map_err(|e| ReadError::NotUtf8(shown(), e))?;
        let parsed =
            json5::parse_or_empty(text).map_err(|e| ReadError::NotJsonWithComments(shown(), e))?;
        return match parsed.value {
            Value::Object(root) => Ok(root),
            _ => Err(ReadError::NotObject(shown())),
        };
    }
    if path.extension().is_some_and(|e| e == "toml") {
        let text = std::str::from_utf8(bytes).map_err(|e| ReadError::NotUtf8(shown(), e))?;
        let doc: DocumentMut = text.parse().map_err(|e| ReadError::NotToml(shown(), e))?;
        return match toml_to_json(doc.as_item()) {
            Value::Object(root) => Ok(root),
            _ => Err(ReadError::NotTable(shown())),
        };
    }
    match serde_json::from_slice(bytes) {
        Ok(Value::Object(root)) => Ok(root),
        Ok(_) => Err(ReadError::NotObject(shown())),
        Err(e) => Err(ReadError::NotJson(shown(), e)),
    }
}

/// A TOML item as JSON, so TOML and JSON definitions pin alike.
#[must_use]
pub fn toml_to_json(item: &Item) -> Value {
    match item {
        Item::None => Value::Null,
        Item::Value(value) => toml_value(value),
        Item::Table(table) => Value::Object(
            table
                .iter()
                .map(|(k, v)| (k.to_owned(), toml_to_json(v)))
                .collect(),
        ),
        Item::ArrayOfTables(tables) => Value::Array(
            tables
                .iter()
                .map(|t| toml_to_json(&Item::Table(t.clone())))
                .collect(),
        ),
    }
}

fn toml_value(value: &toml_edit::Value) -> Value {
    use toml_edit::Value as T;
    match value {
        T::String(s) => Value::String(s.value().clone()),
        T::Integer(i) => Value::from(*i.value()),
        T::Float(f) => serde_json::Number::from_f64(*f.value())
            .map_or_else(|| Value::String(f.value().to_string()), Value::Number),
        T::Boolean(b) => Value::Bool(*b.value()),
        T::Datetime(d) => Value::String(d.value().to_string()),
        T::Array(items) => Value::Array(items.iter().map(toml_value).collect()),
        T::InlineTable(table) => Value::Object(
            table
                .iter()
                .map(|(k, v)| (k.to_owned(), toml_value(v)))
                .collect(),
        ),
    }
}

/// The `type` of an entry, when it has a string one.
#[must_use]
pub fn entry_kind(entry: &Value) -> Option<&str> {
    entry.get("type").and_then(Value::as_str)
}

/// `value` when it is a list of strings.
fn strings(value: &Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(str::to_owned))
        .collect()
}

/// The `args` of `entry`: none when it has no list.
fn args_of(entry: &Value) -> Option<Vec<String>> {
    match entry.get("args") {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(args) => strings(args),
    }
}

/// `entry`'s program and arguments when it is a local server in `form`.
#[must_use]
pub fn command_parts(entry: &Value, form: McpCommandForm) -> Option<(String, Vec<String>)> {
    match form {
        McpCommandForm::CommandArgs => {
            // `local` is one host's word for a stdio server.
            if entry_kind(entry).is_some_and(|t| t != "stdio" && t != "local") {
                return None;
            }
            let command = entry.get("command")?.as_str()?.to_owned();
            Some((command, args_of(entry)?))
        }
        McpCommandForm::CommandList => {
            if entry_kind(entry) != Some("local") || entry.get("cmd").is_some() {
                return None;
            }
            let mut line = strings(entry.get("command")?)?;
            if line.is_empty() {
                return None;
            }
            let program = line.remove(0);
            Some((program, line))
        }
        McpCommandForm::CmdArgs => {
            if entry_kind(entry) != Some("stdio") || entry.get("command").is_some() {
                return None;
            }
            let command = entry.get("cmd")?.as_str()?.to_owned();
            Some((command, args_of(entry)?))
        }
    }
}
