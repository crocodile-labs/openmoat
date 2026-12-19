//! Adding one server entry to an agent's user-level MCP file, and taking it
//! out again: `openmoat cloud mcp connect` and `openmoat uninstall`
//! (ADR-170). Where the entry goes is the file's reader's
//! [`openmoat_hosts::McpReader::adds_at`]. JSON is written back whole, as
//! `openmoat mcp wrap` writes it; JSON5 without comments as JSON; TOML key by
//! key, so the rest of the file keeps its comments and layout. YAML and JSON5
//! with comments are never rewritten: the person gets the lines to add.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use openmoat_hosts::McpSyntax;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use toml_edit::{DocumentMut, Item, Table, TableLike};

/// One entry `openmoat cloud mcp connect` added, as `hosts.json` records it
/// for `openmoat uninstall`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Connected {
    pub host: String,
    pub file: PathBuf,
    /// The entry's JSON pointer (`/mcpServers/openmoat`).
    pub pointer: String,
    /// The address it was added with: uninstall takes the entry out only
    /// while it still reaches this address.
    pub url: String,
}

/// What adding an entry to one file comes to.
#[derive(Debug, PartialEq, Eq)]
pub enum Added {
    /// The file's new text.
    Text(String),
    /// A file OpenMoat does not rewrite: why, and the lines to add by hand.
    ByHand(String),
}

/// The keys of `at`, a pointer OpenMoat's readers name (no escapes).
fn keys(at: &str) -> Vec<&str> {
    at.split('/').filter(|k| !k.is_empty()).collect()
}

/// `text`, the file at `path` in `syntax`, with `entry` added as `name` in
/// the object at `at`.
pub fn add(
    path: &Path,
    text: &str,
    syntax: McpSyntax,
    at: &str,
    name: &str,
    entry: &Value,
) -> Result<Added> {
    let parsed = |what: &str| format!("parsing {} as {what}", path.display());
    Ok(match syntax {
        McpSyntax::Json => {
            let root = if text.trim().is_empty() {
                Value::Object(Map::new())
            } else {
                serde_json::from_str(text).with_context(|| parsed("JSON"))?
            };
            Added::Text(json_add(root, at, name, entry)?)
        }
        McpSyntax::Json5 => {
            let read = crate::install::json5_file::parse_or_empty(text)
                .with_context(|| parsed("JSON5"))?;
            if read.comments {
                let lines = format!(
                    "  inside `{}`:\n    \"{name}\": {entry}",
                    keys(at).join(".")
                );
                Added::ByHand(format!(
                    "{} has comments, which OpenMoat would drop; add by hand:\n{lines}",
                    path.display()
                ))
            } else {
                Added::Text(json_add(read.value, at, name, entry)?)
            }
        }
        McpSyntax::Toml => {
            Added::Text(toml_add(text, at, name, entry).with_context(|| parsed("TOML"))?)
        }
        McpSyntax::Yaml => Added::ByHand(format!(
            "{} is YAML, which OpenMoat does not rewrite; add these lines by hand:\n{}",
            path.display(),
            yaml_lines(at, name, entry)
        )),
    })
}

fn json_add(mut root: Value, at: &str, name: &str, entry: &Value) -> Result<String> {
    let mut slot = &mut root;
    for key in keys(at) {
        if slot.is_null() {
            *slot = Value::Object(Map::new());
        }
        let map = slot
            .as_object_mut()
            .with_context(|| format!("`{at}` is not an object"))?;
        slot = map.entry(key).or_insert(Value::Null);
    }
    if slot.is_null() {
        *slot = Value::Object(Map::new());
    }
    let map = slot
        .as_object_mut()
        .with_context(|| format!("`{at}` is not an object of servers"))?;
    map.insert(name.to_owned(), entry.clone());
    Ok(serde_json::to_string_pretty(&root)? + "\n")
}

fn toml_add(text: &str, at: &str, name: &str, entry: &Value) -> Result<String> {
    let mut doc: DocumentMut = text.parse()?;
    let mut table = Table::new();
    for (key, value) in entry.as_object().into_iter().flatten() {
        let value = value
            .as_str()
            .with_context(|| format!("`{key}` is not a string"))?;
        table.insert(key, toml_edit::value(value));
    }
    toml_container(doc.as_table_mut(), &keys(at))?.insert(name, Item::Table(table));
    Ok(doc.to_string())
}

/// The table at `path` below `table`, made (implicit, so no empty header is
/// written) where it is missing.
fn toml_container<'a>(
    table: &'a mut dyn TableLike,
    path: &[&str],
) -> Result<&'a mut dyn TableLike> {
    let Some((first, rest)) = path.split_first() else {
        return Ok(table);
    };
    let mut implicit = Table::new();
    implicit.set_implicit(true);
    let item = table.entry(first).or_insert(Item::Table(implicit));
    let next = item
        .as_table_like_mut()
        .with_context(|| format!("`{first}` is not a table"))?;
    toml_container(next, rest)
}

/// The entry as YAML lines, nested under `at`, two spaces in.
fn yaml_lines(at: &str, name: &str, entry: &Value) -> String {
    let mut lines = Vec::new();
    let mut depth = 1;
    for key in keys(at).into_iter().chain([name]) {
        lines.push(format!("{}{key}:", "  ".repeat(depth)));
        depth += 1;
    }
    for (key, value) in entry.as_object().into_iter().flatten() {
        let value = value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned);
        lines.push(format!("{}{key}: {value}", "  ".repeat(depth)));
    }
    lines.join("\n")
}

/// `text` with server `name` taken out of the object at `at`; `None` when it
/// is not there. YAML is never rewritten, and JSON5 with comments is refused.
pub fn remove(
    path: &Path,
    text: &str,
    syntax: McpSyntax,
    at: &str,
    name: &str,
) -> Result<Option<String>> {
    match syntax {
        McpSyntax::Json | McpSyntax::Json5 => {
            let read = crate::install::json5_file::parse_or_empty(text)
                .with_context(|| format!("parsing {}", path.display()))?;
            if syntax == McpSyntax::Json5 {
                crate::install::json5_file::refuse_comments(&read, path)?;
            }
            let mut root = read.value;
            let gone = root
                .pointer_mut(at)
                .and_then(Value::as_object_mut)
                .and_then(|servers| servers.remove(name));
            if gone.is_none() {
                return Ok(None);
            }
            Ok(Some(serde_json::to_string_pretty(&root)? + "\n"))
        }
        McpSyntax::Toml => {
            let mut doc: DocumentMut = text
                .parse()
                .with_context(|| format!("parsing {}", path.display()))?;
            let mut table: Option<&mut dyn TableLike> = Some(doc.as_table_mut());
            for key in keys(at) {
                table = table
                    .and_then(|t| t.get_mut(key))
                    .and_then(Item::as_table_like_mut);
            }
            let gone = table.and_then(|t| t.remove(name));
            Ok(gone.map(|_| doc.to_string()))
        }
        McpSyntax::Yaml => bail!(
            "{} is YAML, which OpenMoat does not rewrite",
            path.display()
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use openmoat_hosts::McpSyntax;
    use serde_json::json;

    use super::{Added, add, remove};

    const FILE: &str = "/c/f";

    fn text(added: Added) -> String {
        match added {
            Added::Text(text) => text,
            Added::ByHand(why) => panic!("{why}"),
        }
    }

    #[test]
    fn json_gets_the_entry_beside_the_rest_and_loses_it_again() {
        let path = Path::new(FILE);
        let entry = json!({"type": "http", "url": "https://mcp.acme.example"});
        let before = r#"{"numStartups": 2, "mcpServers": {"docs": {"command": "docs"}}}"#;
        let after = text(
            add(
                path,
                before,
                McpSyntax::Json,
                "/mcpServers",
                "openmoat",
                &entry,
            )
            .unwrap(),
        );
        let read: serde_json::Value = serde_json::from_str(&after).unwrap();
        assert_eq!(read["mcpServers"]["openmoat"], entry);
        assert_eq!(read["mcpServers"]["docs"]["command"], "docs");
        assert_eq!(read["numStartups"], 2);
        let back = remove(path, &after, McpSyntax::Json, "/mcpServers", "openmoat")
            .unwrap()
            .unwrap();
        assert!(
            serde_json::from_str::<serde_json::Value>(&back).unwrap()["mcpServers"]
                .get("openmoat")
                .is_none()
        );
        assert_eq!(
            remove(path, &back, McpSyntax::Json, "/mcpServers", "openmoat").unwrap(),
            None
        );
        // An empty file, and a container that is not there yet.
        let nested = text(
            add(
                path,
                "",
                McpSyntax::Json5,
                "/mcp/servers",
                "openmoat",
                &entry,
            )
            .unwrap(),
        );
        assert!(nested.contains("\"servers\""), "{nested}");
    }

    #[test]
    fn toml_keeps_its_comments_and_yaml_and_commented_json5_are_lines_to_add() {
        let path = Path::new(FILE);
        let entry = json!({"url": "https://mcp.acme.example"});
        let before = "# mine\nmodel = \"x\"\n";
        let after = text(
            add(
                path,
                before,
                McpSyntax::Toml,
                "/mcp_servers",
                "openmoat",
                &entry,
            )
            .unwrap(),
        );
        assert!(after.starts_with("# mine\nmodel = \"x\""), "{after}");
        assert!(
            after.contains("[mcp_servers.openmoat]\nurl = \"https://mcp.acme.example\""),
            "{after}"
        );
        assert!(!after.contains("[mcp_servers]\n"), "{after}");
        let back = remove(path, &after, McpSyntax::Toml, "/mcp_servers", "openmoat")
            .unwrap()
            .unwrap();
        assert!(!back.contains("openmoat"), "{back}");

        let Added::ByHand(yaml) = add(
            path,
            "a: 1\n",
            McpSyntax::Yaml,
            "/mcp_servers",
            "openmoat",
            &entry,
        )
        .unwrap() else {
            panic!("YAML is rewritten");
        };
        assert!(
            yaml.ends_with("  mcp_servers:\n    openmoat:\n      url: https://mcp.acme.example"),
            "{yaml}"
        );
        let commented = "// mine\n{}";
        let Added::ByHand(json5) = add(
            path,
            commented,
            McpSyntax::Json5,
            "/mcp",
            "openmoat",
            &entry,
        )
        .unwrap() else {
            panic!("comments dropped");
        };
        assert!(json5.contains("inside `mcp`"), "{json5}");
    }
}
