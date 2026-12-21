//! Each config file an agent's host spec names, as facts (ADR-172): the hook
//! file, its MCP files, its sandbox file, the plugin and consent files
//! OpenMoat writes, and the system settings an administrator deploys.
//!
//! A file is named by its spec's base name ([`SpecFileName`], built only from
//! the spec's `&'static str`) and a `moved` flag, never by its path. The path
//! is kept beside the facts for the local document alone, which writes the
//! home as `~`; what Cloud receives is [`File::facts`], whose digest is keyed
//! under the organisation key over the bytes the lock pins the file by, and
//! made only when the caller gives that key. One entry per path: a file two
//! spec entries name is listed once, as the first kind that names it.

use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use openmoat_hosts::{ExtraFile, Host, McpFile};
use openmoat_protocol::ids::SpecFileName;
use openmoat_protocol::inventory::{
    ConfigFile, ConfigKind, ConfigScope, MAX_CONFIGS_PER_AGENT, ManagedBy, ParseState, PinState,
};
use openmoat_protocol::{ConfigDigest, OrgKey};
use serde::Serialize;

use crate::home::{Home, user_home};
use crate::install::{HookLayout, HookState, HostConfig, Recorded};
use crate::integrity::Lock;
use crate::mcp::hosted::NAME;
use crate::mcp::servers;

/// One config file of an agent.
#[derive(Debug, Clone, Serialize)]
pub struct File {
    /// Where it is on this machine: the local document only, never sent.
    pub path: String,
    /// What Cloud may receive; its digest only when collected under a key.
    #[serde(flatten)]
    pub facts: ConfigFile,
}

/// What every agent's files are read against.
#[derive(Debug, Clone, Copy)]
pub struct Seen<'a> {
    pub home: &'a Home,
    pub binary: &'a Path,
    pub lock: Option<&'a Lock>,
    pub recorded: &'a Recorded,
    /// The organisation key each file's digest is keyed under; `None` for
    /// the local document, which holds no digest.
    pub key: Option<&'a OrgKey>,
}

/// A file a spec entry names, before it is read.
struct Named {
    kind: ConfigKind,
    scope: ConfigScope,
    name: &'static str,
    path: PathBuf,
    moved: bool,
}

/// What reading one file found.
struct Reading {
    parse: ParseState,
    mcp_servers: Option<u32>,
    ours: bool,
}

/// The files of `config`'s host, whose hook is in `hook` state; at most
/// [`MAX_CONFIGS_PER_AGENT`].
pub fn of(seen: &Seen<'_>, config: &HostConfig, hook: &HookState) -> Vec<File> {
    named(seen.home, config)
        .into_iter()
        .filter_map(|named| file(seen, config, hook, &named))
        .take(MAX_CONFIGS_PER_AGENT)
        .collect()
}

/// `name`'s last part: a spec names some hook files in a subdirectory of the
/// configuration directory (`hooks/openmoat.json`), and only the base name
/// is sent.
fn base(name: &'static str) -> &'static str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

/// Whether `config`'s directory, or a host's own file location, is not the
/// spec's default: a variable or a recorded choice moved it.
fn moved(config: &HostConfig) -> bool {
    let Ok(home) = user_home() else {
        return false;
    };
    if let Some((locate, located)) = config.custom_location() {
        return locate.default_for(&home).dir != located.dir || !locate.config_is_default(&located);
    }
    let install = config.host.spec().install.as_ref();
    install.is_some_and(|i| config.dir() != home.join(i.dir_name))
}

/// Every file `config`'s spec names, the hook file first, one per path.
fn named(home: &Home, config: &HostConfig) -> Vec<Named> {
    let host = config.host;
    let Some(install) = host.spec().install.as_ref() else {
        return Vec::new();
    };
    let moved = moved(config);
    let user = |kind: ConfigKind, name: &'static str, path: PathBuf| Named {
        kind,
        scope: ConfigScope::User,
        name: base(name),
        path,
        moved,
    };
    let hook_file = config.settings_path.clone();
    let mut out = vec![user(ConfigKind::HookConfig, install.config_file, hook_file)];
    for (name, path) in mcp_files(home, host) {
        out.push(user(ConfigKind::McpConfig, name, path));
    }
    if let Some(sandbox) = &host.spec().sandbox {
        let path = config.settings_path.with_file_name(base(sandbox.file));
        out.push(user(ConfigKind::SandboxConfig, sandbox.file, path));
    }
    for extra in install.extra_files {
        match extra {
            ExtraFile::InConfigDir(parts) => {
                let path = parts
                    .iter()
                    .fold(config.dir().to_path_buf(), |p, s| p.join(s));
                if let Some(last) = parts.last() {
                    out.push(user(ConfigKind::Plugin, last, path));
                }
            }
        }
    }
    if let Some((path, consent)) = crate::install::consent::of(config) {
        out.push(user(ConfigKind::Consent, consent.name(), path));
    }
    for (name, path, moved) in crate::project_settings::system::spec_files(host) {
        out.push(Named {
            kind: ConfigKind::SystemSettings,
            scope: ConfigScope::System,
            name,
            path,
            moved,
        });
    }
    let mut paths: Vec<PathBuf> = Vec::new();
    out.retain(|n| {
        let first = !paths.contains(&n.path);
        paths.push(n.path.clone());
        first
    });
    out
}

/// `host`'s user-level MCP files besides its hook file, each with the spec's
/// name for it. A name read in two places (Claude Code's `.claude.json`, in
/// the home and in the configuration directory) is listed once: where it
/// exists.
fn mcp_files(home: &Home, host: Host) -> Vec<(&'static str, PathBuf)> {
    let Some(mcp) = host.spec().mcp.as_ref() else {
        return Vec::new();
    };
    let names: Vec<&'static str> = match mcp.user_file {
        McpFile::HookFile => return Vec::new(),
        McpFile::BesideHookFile(name)
        | McpFile::InConfigDir(name)
        | McpFile::BesideDefaultDir(name) => vec![name],
        McpFile::EachInConfigDir(names) => names.to_vec(),
    };
    let sources = servers::sources(home, host, None).unwrap_or_default();
    let mut out: Vec<(&'static str, PathBuf)> = Vec::new();
    for source in sources.into_iter().filter(|s| s.user) {
        let matched = names
            .iter()
            .copied()
            .find(|n| source.path.file_name() == Some(OsStr::new(base(n))));
        let Some(name) = matched else { continue };
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) if !slot.1.exists() => slot.1 = source.path,
            Some(_) => {}
            None => out.push((name, source.path)),
        }
    }
    out
}

fn file(seen: &Seen<'_>, config: &HostConfig, hook: &HookState, named: &Named) -> Option<File> {
    // A spec name that does not fit the shape is left out, never cut.
    let spec_name = SpecFileName::known(named.name).ok()?;
    let meta = std::fs::metadata(&named.path).ok();
    let pin = pin(seen.lock, &named.path);
    let read = reading(seen, config, hook, named, pin != PinState::NotPinned);
    let owner = (named.kind == ConfigKind::HookConfig).then_some(config.host);
    let digest = match (
        seen.key,
        meta.as_ref().is_some_and(std::fs::Metadata::is_file),
    ) {
        (Some(key), true) => crate::integrity::lock_form_bytes(&named.path, owner)
            .ok()
            .and_then(|bytes| ConfigDigest::of(key, &bytes).ok()),
        _ => None,
    };
    Some(File {
        path: named.path.to_string_lossy().into_owned(),
        facts: ConfigFile {
            kind: named.kind,
            scope: named.scope,
            file: spec_name,
            moved: named.moved,
            exists: meta.is_some(),
            parse: read.parse,
            mcp_servers: read.mcp_servers,
            openmoat_entry: read.ours,
            managed_by: managed_by(seen.recorded, named, read.ours),
            pin,
            modified_ms: meta.as_ref().and_then(modified_ms),
            digest,
        },
    })
}

/// Whether the file parses, the MCP servers it defines, and whether it holds
/// OpenMoat's entry: the hook, the Hosted MCP entry, the plugin, the
/// consent, a guard hook in a system file, or (a sandbox file) the settings
/// the lock pins.
fn reading(
    seen: &Seen<'_>,
    config: &HostConfig,
    hook: &HookState,
    named: &Named,
    pinned: bool,
) -> Reading {
    let read = |parse, mcp_servers, ours| Reading {
        parse,
        mcp_servers,
        ours,
    };
    let bytes = match std::fs::read(&named.path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return read(ParseState::Absent, None, false),
        Err(_) => return read(ParseState::Unreadable, None, false),
    };
    let host = config.host;
    match named.kind {
        ConfigKind::HookConfig => {
            let data = !matches!(config.layout, HookLayout::Owned(_) | HookLayout::Script(_));
            let parses = !data || config.read().is_ok();
            let holds_mcp = host
                .spec()
                .mcp
                .as_ref()
                .is_some_and(|m| m.user_file == McpFile::HookFile);
            let servers = holds_mcp
                .then(|| servers_in(host, &named.path, &bytes))
                .flatten();
            read(
                if parses {
                    ParseState::Ok
                } else {
                    ParseState::Invalid
                },
                servers.map(|s| count(s.len())),
                !matches!(hook, HookState::Missing | HookState::Unreadable(_)),
            )
        }
        ConfigKind::McpConfig => match servers_in(host, &named.path, &bytes) {
            Some(found) => read(
                ParseState::Ok,
                Some(count(found.len())),
                found.iter().any(|s| s.name == NAME),
            ),
            None => read(ParseState::Invalid, None, false),
        },
        ConfigKind::SystemSettings => system(host, &named.path),
        ConfigKind::Plugin => read(ParseState::Ok, None, true),
        ConfigKind::Consent => read(
            ParseState::Ok,
            None,
            crate::install::consent::missing(config, seen.binary).is_none(),
        ),
        ConfigKind::SandboxConfig => read(ParseState::Ok, None, pinned),
    }
}

/// The MCP servers `bytes`, `host`'s user-level file at `path`, defines;
/// `None` when it does not parse.
fn servers_in(host: Host, path: &Path, bytes: &[u8]) -> Option<Vec<servers::Server>> {
    let mcp = host.spec().mcp.as_ref()?;
    let text = std::str::from_utf8(bytes).ok()?;
    let source = servers::Source {
        host,
        path: path.to_path_buf(),
        reader: mcp.user_reader,
        user: true,
    };
    servers::parse(&source, text).ok()
}

/// A system file of `host`'s as the host reads it.
fn system(host: Host, path: &Path) -> Reading {
    use crate::project_settings::system::{SystemFile, read_settings};
    let (parse, ours) = match read_settings(path) {
        Ok(SystemFile::Settings(root)) => {
            let spec = host.spec().system_settings.as_ref();
            (
                ParseState::Ok,
                spec.is_some_and(|s| s.lists_openmoat(&root)),
            )
        }
        Ok(SystemFile::Unparsed) => (ParseState::Invalid, false),
        Ok(SystemFile::Missing) => (ParseState::Absent, false),
        Err(_) => (ParseState::Unreadable, false),
    };
    Reading {
        parse,
        mcp_servers: None,
        ours,
    }
}

/// Who manages the file: an administrator a system file; OpenMoat a file
/// holding its entry, or an MCP file `hosts.json` records it edited.
fn managed_by(recorded: &Recorded, named: &Named, ours: bool) -> ManagedBy {
    let edited = match named.kind {
        ConfigKind::SystemSettings => return ManagedBy::Administrator,
        ConfigKind::McpConfig => {
            recorded.mcp_connected.iter().any(|c| c.file == named.path)
                || recorded.mcp_wrapped.iter().any(|w| w.file == named.path)
        }
        ConfigKind::HookConfig
        | ConfigKind::Plugin
        | ConfigKind::Consent
        | ConfigKind::SandboxConfig => ours,
    };
    if edited {
        ManagedBy::Openmoat
    } else {
        ManagedBy::None
    }
}

/// The file against the lock: pinned whole, or by the part OpenMoat owns
/// (Codex's permissions profile), and whether it still matches.
fn pin(lock: Option<&Lock>, path: &Path) -> PinState {
    let Some(lock) = lock else {
        return PinState::NotPinned;
    };
    let intact = if lock.pins(path) {
        lock.verify_one(path).is_none()
    } else if lock.pins_owned_part(path) {
        crate::sandbox::install::part_digest(path)
            .is_ok_and(|digest| lock.codex_profiles.values().any(|p| *p == digest))
    } else {
        return PinState::NotPinned;
    };
    if intact {
        PinState::Pinned
    } else {
        PinState::Drifted
    }
}

/// When the file last changed, rounded down to the minute.
fn modified_ms(meta: &std::fs::Metadata) -> Option<i64> {
    let since = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    i64::try_from(since.as_millis())
        .ok()
        .map(ConfigFile::minute)
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
