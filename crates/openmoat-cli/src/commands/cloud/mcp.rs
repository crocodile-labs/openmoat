//! `openmoat cloud mcp connect` and `status` (ADR-170): point each agent on
//! this machine at the organisation's Hosted MCP server, and say which are.
//!
//! `connect` adds one remote entry, named [`NAME`], to each present agent's
//! user-level MCP file, in that agent's own form
//! ([`openmoat_hosts::McpRemoteForm::streamable`]), with no token: the agent
//! signs in through the browser the first time it uses the server. It is a
//! person's command (an agent that pointed itself at a server would choose
//! its own tools): it refuses without a terminal or with an agent among its
//! parents, asks for the authenticator code when the gate is on (ADR-117),
//! and the default policy denies it to agents (`kernel-self`). Each file is
//! backed up before its first change, `hosts.json` records the entry so
//! `openmoat uninstall` takes it out, and the lock re-pins this entry alone
//! (and a file it pins whole), never another change nobody accepted.
//! `status` reads files, asks the Cloud where its server is, and changes
//! nothing, so agents may run it.

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};
use openmoat_hosts::Host;

use crate::cli::CloudMcpConnectArgs;
use crate::cloud::discovery::{self, Source};
use crate::cloud::{API_ENV, Stored};
use crate::exit::Code;
use crate::home::{Home, write_private};
use crate::install::{HostConfig, Recorded};
use crate::integrity::{self, Lock};
use crate::mcp::add::{self, Added, Connected};
use crate::mcp::servers::{self, Server};
use crate::render::Deferred;
use crate::report::{Mark, Style};

const COMMAND: &str = "openmoat cloud mcp connect";

/// The name of the entry `connect` adds.
pub const NAME: &str = "openmoat";

/// The Hosted MCP address in use and where it came from.
fn address(home: &Home) -> Result<(String, Source)> {
    let enrolled = Stored::record(&home.delivery_dir())?.map(|r| r.api);
    let named = std::env::var(API_ENV).ok().filter(|v| !v.trim().is_empty());
    let env = std::env::var(discovery::MCP_ENV).ok();
    discovery::choose(
        env.as_deref(),
        enrolled.or(named).as_deref(),
        discovery::ask,
    )
}

/// The agents present on this machine, or those named.
fn agents(home: &Home, named: &[Host]) -> Vec<Host> {
    let present = |h: &Host| HostConfig::for_host(home, *h).is_ok_and(|c| c.host_present());
    if named.is_empty() {
        Host::ALL
            .into_iter()
            .filter(present)
            .filter(|h| h.spec().mcp.is_some())
            .collect()
    } else {
        named.to_vec()
    }
}

/// An MCP file, its text (`None`: no file) and the servers it defines.
type McpFile = (servers::Source, Option<String>, Vec<Server>);

/// One agent's user-level MCP files; `Err` names a file that cannot be read.
fn files(home: &Home, host: Host) -> Result<Vec<McpFile>> {
    let mut out = Vec::new();
    for source in servers::sources(home, host, None)?
        .into_iter()
        .filter(|s| s.user)
    {
        let text = match std::fs::read_to_string(&source.path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => bail!("cannot read {}: {e}", source.path.display()),
        };
        let found = match &text {
            Some(text) => servers::parse(&source, text)
                .with_context(|| format!("cannot read {}", source.path.display()))?,
            None => Vec::new(),
        };
        out.push((source, text, found));
    }
    Ok(out)
}

/// What `connect` does for one agent.
enum Step {
    Write {
        source: servers::Source,
        text: String,
        record: Connected,
    },
    Already(PathBuf),
    ByHand(String),
    Refused(String),
}

fn plan(
    home: &Home,
    host: Host,
    url: &str,
    pending: &BTreeSet<String>,
    lock: Option<&Lock>,
) -> Step {
    let Some(mcp) = host.spec().mcp.as_ref() else {
        return Step::Refused("reads no MCP servers OpenMoat knows of".to_owned());
    };
    let wanted = mcp.remote.and_then(|form| form.streamable(url));
    let (Some(form), Some(entry), Some(at)) = (mcp.remote, wanted, mcp.user_reader.adds_at())
    else {
        return Step::Refused(format!(
            "OpenMoat cannot add a server here yet; add {url} in its own settings"
        ));
    };
    if !HostConfig::for_host(home, host).is_ok_and(|c| c.host_present()) {
        return Step::Refused("not found on this machine".to_owned());
    }
    let files = match files(home, host) {
        Ok(files) => files,
        Err(e) => return Step::Refused(format!("{e:#}; nothing was changed")),
    };
    for (_, _, found) in &files {
        if let Some(server) = found.iter().find(|s| s.name == NAME) {
            let path = server.file.display();
            if pending.contains(&server.id) {
                return Step::Refused(format!(
                    "`{NAME}` in {path} changed since it was accepted; run `openmoat mcp accept {NAME}` first"
                ));
            }
            if form.read(&server.entry).is_some_and(|r| same(&r.url, url)) {
                return Step::Already(server.file.clone());
            }
            return Step::Refused(format!(
                "{path} already has an MCP server named `{NAME}` that is not this Hosted MCP \
                 server (`openmoat mcp serve`, or another address); OpenMoat leaves it as it is. \
                 Remove or rename it, then run the command again"
            ));
        }
    }
    let Some((source, text, _)) = files
        .iter()
        .find(|(_, text, _)| text.is_some())
        .or(files.first())
    else {
        return Step::Refused("has no MCP file OpenMoat knows of".to_owned());
    };
    let before = text.clone().unwrap_or_default();
    // A file the lock pins whole is re-pinned after the write: one with
    // changes nobody accepted would have them accepted unseen.
    if lock.is_some_and(|l| l.pins(&source.path))
        && text.is_some()
        && !super::pinned_as(home, &source.path, &before)
    {
        return Step::Refused(format!(
            "{} changed since it was accepted; run `openmoat doctor --accept` first",
            source.path.display()
        ));
    }
    match add::add(
        &source.path,
        &before,
        source.reader.syntax(),
        at,
        NAME,
        &entry,
    ) {
        Ok(Added::Text(text)) => Step::Write {
            record: Connected {
                host: host.id().to_owned(),
                file: source.path.clone(),
                // `NAME` holds no `~` or `/`, which a pointer escapes.
                pointer: format!("{at}/{NAME}"),
                url: url.to_owned(),
            },
            source: source.clone(),
            text,
        },
        Ok(Added::ByHand(lines)) => Step::ByHand(lines),
        Err(e) => Step::Refused(format!("{e:#}; nothing was changed")),
    }
}

/// Whether two addresses are the same, a trailing `/` aside.
fn same(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

fn line(style: Style, mark: Mark, host: Host, text: &str) -> String {
    style.tint(
        mark,
        &format!("{} {:<16} {text}", mark.symbol(), host.display_name()),
    )
}

pub fn connect(args: &CloudMcpConnectArgs) -> Result<Code> {
    super::person(COMMAND)?;
    let home = Home::locate()?;
    let (url, source) = address(&home)?;
    let hosts = agents(&home, &args.agents);
    let mut out = Deferred::default();
    if hosts.is_empty() {
        writeln!(
            out,
            "No agent on this machine reads MCP servers OpenMoat knows of; nothing was changed."
        )?;
        out.finish()?;
        return Ok(Code::Ok);
    }
    // Adding a server, and re-pinning it, is a loosening: the gate asks (ADR-117).
    let pass = crate::gate::pass(&home, COMMAND)?;
    let set_up = crate::mcp::set_up_hosts(&home, &crate::install::hook_binary()?);
    let pending = super::super::mcp::pending_ids(&home, &set_up)?;
    let lock = Lock::load(&home.lock_path()).ok();
    let style = Style::detect();
    writeln!(out, "Hosted MCP  {url}  ({})\n", source.label())?;
    let (mut written, mut refused) = (Vec::new(), false);
    for host in hosts {
        match plan(&home, host, &url, &pending, lock.as_ref()) {
            Step::Write {
                source,
                text,
                record,
            } => {
                crate::install::back_up(&home, &source.path, crate::mcp::wrap::MCP_BACKUP)?;
                write_private(&source.path, text.as_bytes())?;
                let shown = format!("added `{NAME}` to {}", source.path.display());
                writeln!(out, "{}", line(style, Mark::Ok, host, &shown))?;
                written.push((source.path.clone(), record));
            }
            Step::Already(path) => {
                let shown = format!("already connected ({})", path.display());
                writeln!(out, "{}", line(style, Mark::Ok, host, &shown))?;
            }
            Step::ByHand(lines) => writeln!(
                out,
                "{}\n{lines}",
                line(style, Mark::Attention, host, "set up by hand:")
            )?,
            Step::Refused(why) => {
                refused = true;
                writeln!(out, "{}", line(style, Mark::Broken, host, &why))?;
            }
        }
    }
    if !written.is_empty() {
        repin(&home, &set_up, &written, lock.as_ref())?;
        let names: Vec<String> = written.iter().map(|(_, r)| r.host.clone()).collect();
        pass.record(&home, "Hosted MCP server added", &names);
    }
    writeln!(
        out,
        "\nNext: open each agent; it asks you to sign in to the Hosted MCP server in your browser.\n\
         `openmoat cloud mcp status` shows which agents are connected."
    )?;
    out.finish()?;
    Ok(if refused { Code::Failed } else { Code::Ok })
}

/// Record `written` in `hosts.json` and re-pin exactly them: their entries,
/// `hosts.json`, and any of their files the lock pins whole.
fn repin(
    home: &Home,
    hosts: &[Host],
    written: &[(PathBuf, Connected)],
    lock: Option<&Lock>,
) -> Result<()> {
    let mut recorded = Recorded::load(home)?;
    for (_, record) in written {
        recorded
            .mcp_connected
            .retain(|c| c.file != record.file || c.pointer != record.pointer);
        recorded.mcp_connected.push(record.clone());
    }
    recorded.save(home)?;
    let Some(lock) = lock.filter(|_| home.lock_path().is_file()) else {
        return Ok(());
    };
    let mut rewritten = vec![home.hosts_path()];
    rewritten.extend(
        written
            .iter()
            .map(|(path, _)| path.clone())
            .filter(|p| lock.pins(p)),
    );
    integrity::unpin(home, &[], &rewritten)?;
    let ids: BTreeSet<String> = written
        .iter()
        .map(|(path, r)| format!("{}#{}", path.display(), r.pointer))
        .collect();
    crate::mcp::accept_ids(home, hosts, &ids)
}

/// `openmoat uninstall`: take out every entry `connect` added for `hosts`
/// that still reaches the address it was added with; others stay, named.
pub fn disconnect(home: &Home, hosts: &[Host], out: &mut Deferred) -> Result<()> {
    let recorded = Recorded::load(home)?;
    let mut written = Vec::new();
    for record in recorded
        .mcp_connected
        .iter()
        .filter(|r| hosts.iter().any(|h| h.id() == r.host))
    {
        let Ok(host) = record.host.parse::<Host>() else {
            continue;
        };
        let Some(mcp) = host.spec().mcp.as_ref() else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(&record.file) else {
            continue;
        };
        let source = servers::Source {
            host,
            path: record.file.clone(),
            reader: mcp.user_reader,
            user: true,
        };
        let found = servers::parse(&source, &text)
            .ok()
            .into_iter()
            .flatten()
            .find(|s| s.pointer == record.pointer);
        // Gone already: nothing to take out.
        let Some(found) = found else { continue };
        let ours = mcp
            .remote
            .and_then(|f| f.read(&found.entry))
            .is_some_and(|r| same(&r.url, &record.url));
        let at = record.pointer.rsplit_once('/').map_or("", |(at, _)| at);
        let edited = if ours {
            add::remove(&record.file, &text, mcp.user_reader.syntax(), at, NAME)?
        } else {
            None
        };
        match edited {
            Some(after) => {
                write_private(&record.file, after.as_bytes())?;
                writeln!(
                    out,
                    "✔ {:<16} Hosted MCP entry removed from {}",
                    host.display_name(),
                    record.file.display()
                )?;
                written.push(record.clone());
            }
            None => writeln!(
                out,
                "· {:<16} Hosted MCP entry in {} changed since it was added; kept",
                host.display_name(),
                record.file.display()
            )?,
        }
    }
    let mut recorded = Recorded::load(home)?;
    let before = recorded.mcp_connected.len();
    recorded
        .mcp_connected
        .retain(|r| !hosts.iter().any(|h| h.id() == r.host));
    if recorded.mcp_connected.len() != before {
        recorded.save(home)?;
    }
    if home.lock_path().is_file() && (before != recorded.mcp_connected.len()) {
        let lock = Lock::load(&home.lock_path())?;
        let mut rewritten = vec![home.hosts_path()];
        rewritten.extend(
            written
                .iter()
                .map(|r| r.file.clone())
                .filter(|p| lock.pins(p)),
        );
        integrity::unpin(home, &[], &rewritten)?;
        let ids = written
            .iter()
            .map(|r| format!("{}#{}", r.file.display(), r.pointer))
            .collect();
        crate::mcp::accept_ids(home, hosts, &ids)?;
    }
    Ok(())
}

/// One agent's state, as `status` reads it.
fn state(home: &Home, host: Host, url: &str) -> (Mark, String) {
    let Some(form) = host.spec().mcp.as_ref().and_then(|m| m.remote) else {
        return (
            Mark::Attention,
            "can't tell: OpenMoat does not read its remote servers".to_owned(),
        );
    };
    match files(home, host) {
        Err(e) => (Mark::Attention, format!("can't tell: {e:#}")),
        Ok(files) => {
            let connected = files
                .iter()
                .flat_map(|(_, _, found)| found)
                .find(|s| form.read(&s.entry).is_some_and(|r| same(&r.url, url)));
            match connected {
                Some(s) => (Mark::Ok, format!("connected ({})", s.file.display())),
                None => (Mark::Info, format!("not set up: `{COMMAND} {}`", host.id())),
            }
        }
    }
}

pub fn status() -> Result<Code> {
    let home = Home::locate()?;
    let (url, source) = address(&home)?;
    let style = Style::detect();
    let mut out = Deferred::default();
    writeln!(out, "Hosted MCP  {url}  ({})\n", source.label())?;
    let hosts = agents(&home, &[]);
    if hosts.is_empty() {
        writeln!(
            out,
            "No agent on this machine reads MCP servers OpenMoat knows of."
        )?;
    }
    for host in hosts {
        let (mark, text) = state(&home, host, &url);
        writeln!(out, "{}", line(style, mark, host, &text))?;
    }
    out.finish()?;
    Ok(Code::Ok)
}
