//! The settings and MCP files every host's spec names in a project
//! (`ProjectSettingsSpec`, `McpSpec::project_files`), read with that host's
//! own parser and reader, so `check-repo` sees what the host loads.

use std::path::Path;

use openmoat_core::finding::Finding;
use openmoat_core::repo_posture::{Json, McpServer, Posture, unchecked};
use openmoat_hosts::read::{mcp_document, settings_object};
use openmoat_hosts::{Host, McpCommandForm, McpReader};
use serde_json::Value;

use crate::mcp::server_command;

/// The key of a remote server's address when the host's spec names none.
const URL: &str = "url";
/// The key of the headers a remote server is sent.
const HEADERS: &str = "headers";

/// The project files every host reads its settings and MCP servers from.
pub struct Files {
    /// Each settings file, relative to a project directory, and whether its
    /// host reads it as JSON with comments.
    settings: Vec<(String, bool)>,
    /// Each MCP file, relative to a project directory, with its host and reader.
    mcp: Vec<(Host, &'static str, &'static dyn McpReader)>,
}

impl Files {
    pub fn of_every_host() -> Self {
        let mut settings: Vec<(String, bool)> = Vec::new();
        let mut mcp = Vec::new();
        for host in Host::EVERY {
            let spec = host.spec();
            if let Some(project) = &spec.project_settings {
                for name in project.files() {
                    let file = Path::new(project.dir).join(name);
                    let entry = (slashed(&file), project.reader.reads_comments());
                    if !settings.contains(&entry) {
                        settings.push(entry);
                    }
                }
            }
            if let Some(spec) = &spec.mcp {
                mcp.extend(
                    spec.project_files
                        .iter()
                        .map(|(file, reader)| (host, *file, *reader)),
                );
            }
        }
        Self { settings, mcp }
    }

    /// The findings of the settings and MCP checks for the file `path`.
    pub fn check(&self, posture: &Posture<'_>, path: &str, text: &str) -> Vec<Finding> {
        let mut found = Vec::new();
        for (file, comments) in &self.settings {
            if names(path, file) {
                found.extend(settings(posture, path, text, *comments));
            }
        }
        for (host, file, reader) in &self.mcp {
            if !names(path, file) {
                continue;
            }
            let listed = mcp_document(reader.syntax(), text)
                .ok()
                .and_then(|doc| reader.servers(&doc).ok());
            match listed {
                Some(list) => found.extend(list.iter().flat_map(|server| {
                    let server = neutral(*host, reader.command_form(), &server.entry);
                    posture.mcp_server(path, &server)
                })),
                None => found.push(unreadable(path)),
            }
        }
        found
    }
}

/// Whether the repository path `path` is the project file `file`, in the
/// root or in a directory below it (hosts read a project's files from each
/// directory a session may start in).
fn names(path: &str, file: &str) -> bool {
    let (path, file) = (path.to_ascii_lowercase(), file.to_ascii_lowercase());
    path == file || path.ends_with(&format!("/{file}"))
}

fn settings(posture: &Posture<'_>, path: &str, text: &str, comments: bool) -> Vec<Finding> {
    let parsed = settings_object(Path::new(path), text.as_bytes(), comments)
        .ok()
        .and_then(|root| serde_json::from_value::<Json>(Value::Object(root)).ok());
    match parsed {
        Some(root) => posture.settings(path, &root),
        None => vec![unreadable(path)],
    }
}

/// The definition `entry` of `host`'s, in `form`, as the core's checks read it.
fn neutral(host: Host, form: McpCommandForm, entry: &Value) -> McpServer {
    let url_keys: Vec<&str> = host
        .spec()
        .mcp
        .as_ref()
        .and_then(|mcp| mcp.remote)
        .map_or_else(
            || vec![URL],
            |form| form.url_keys.iter().map(|(k, _)| *k).collect(),
        );
    let strings = |key: &str| -> Vec<String> {
        entry
            .get(key)
            .and_then(Value::as_object)
            .map(|map| {
                map.values()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    McpServer {
        command: server_command(entry, form).unwrap_or_default(),
        url: url_keys
            .iter()
            .find_map(|key| entry.get(*key).and_then(Value::as_str))
            .map(str::to_owned),
        values: [strings(form.env_key()), strings(HEADERS)].concat(),
    }
}

fn unreadable(path: &str) -> Finding {
    unchecked(
        path,
        "is a file an agent loads, but not one the check can parse; it was not checked".to_owned(),
    )
}

/// `path` with `/` between its names.
fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}
