//! The hook of every account (ADR-178): OpenMoat's entry in the file each
//! agent loads an administrator's hooks from, running `<this program> guard
//! --system`. Written, repaired, removed and checked by the administrator.
//!
//! A wrong file here stops an agent for every account, so nothing is written
//! before everything was looked at ([`preflight`], [`removable`]), and a file
//! that holds anything but OpenMoat's hook is never touched. The folders are
//! the agents' own: one that is there already is judged, not changed.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, ensure};
use openmoat_hosts::{Host, Platform};
use serde::Serialize;
use serde_json::Value;

use super::admin::{self, system};
use super::{nearest, trust};
use crate::install::HostConfig;
use crate::managed;

/// One agent's file, and what this program writes there.
pub struct Hook {
    host: Host,
    config: HostConfig,
    file: PathBuf,
    text: String,
}

/// What an install did with one agent's file.
pub struct Put {
    pub agent: &'static str,
    pub file: PathBuf,
    /// Whether it was written; it was right already otherwise.
    pub written: bool,
}

/// `file` by its real name: macOS's `/etc` is a link, which is no folder the
/// administrator alone could change ([`trust`]).
fn real(file: PathBuf) -> PathBuf {
    match file.strip_prefix("/etc") {
        Ok(below) if crate::os_version::platform() == Platform::MacOs => {
            Path::new("/private/etc").join(below)
        }
        _ => file,
    }
}

/// The file of each agent an administrator's hook is written for.
fn files() -> impl Iterator<Item = (Host, PathBuf)> {
    managed::every_account_files()
        .into_iter()
        .map(|(host, file)| (host, real(file)))
}

/// The hook of each agent as this program writes it, running itself.
fn hooks() -> Result<Vec<Hook>> {
    let program = std::env::current_exe().context("finding this program's own path")?;
    ensure!(
        program.to_str().is_some(),
        "{} is not UTF-8, so no agent's settings can name it",
        program.display()
    );
    files()
        .map(|(host, file)| {
            let config = HostConfig::for_every_account(host, file.clone())?;
            let text = managed::content(&config, &program)?;
            Ok(Hook {
                host,
                config,
                file,
                text,
            })
        })
        .collect()
}

/// The hooks to install, or why one of them cannot be: asked before the layer
/// or any of them is written.
pub fn preflight() -> Result<Vec<Hook>> {
    system::everyone_runs(&std::env::current_exe()?)?;
    let hooks = hooks()?;
    for hook in &hooks {
        hook.can_be_written().with_context(|| {
            format!(
                "refusing to install OpenMoat's hook for {}; nothing was changed",
                hook.host.display_name()
            )
        })?;
    }
    Ok(hooks)
}

/// Put each of `hooks` in place, whatever was changed about it.
pub fn install(hooks: &[Hook]) -> Result<Vec<Put>> {
    hooks
        .iter()
        .map(|hook| {
            let written = !hook.is_in_place();
            if written {
                let folder = hook.file.parent().context("the file has no folder")?;
                system::make_folders(folder)?;
                admin::put(&hook.file, folder, hook.text.as_bytes())?;
            }
            Ok(Put {
                agent: hook.host.display_name(),
                file: hook.file.clone(),
                written,
            })
        })
        .collect()
}

impl Hook {
    fn can_be_written(&self) -> Result<()> {
        let folder = nearest(self.file.parent().context("the file has no folder")?);
        ensure!(folder.is_dir(), "{} is not a folder", folder.display());
        trust::only_administrators(folder)?;
        system::everyone_enters(&self.file)?;
        let Some(bytes) = there(&self.file)? else {
            return Ok(());
        };
        ensure!(
            managed::only_ours(&self.config, &bytes),
            "{} holds more than OpenMoat's hook; move the rest to a file of its own in that folder",
            self.file.display()
        );
        Ok(())
    }

    fn is_in_place(&self) -> bool {
        there(&self.file).is_ok_and(|found| found.as_deref() == Some(self.text.as_bytes()))
            && trust::only_administrators(&self.file).is_ok()
            && system::everyone_reads(&self.file).is_ok()
    }
}

/// The bytes of `file`; `None` when there is none. A link or anything else in
/// its place is an error.
fn there(file: &Path) -> Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(file) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        _ => trust::read_anyones(file).map(Some),
    }
}

/// The files that hold the hook of every account and nothing else, or why one
/// cannot be removed. A person's own `init --managed` file and one without a
/// hook of OpenMoat's are left out. One that cannot be judged is an error: with
/// the hook in it and the layer gone, every account would be denied every call.
pub fn removable() -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for (host, file) in files() {
        let judging = || {
            format!(
                "cannot tell whether {} holds OpenMoat's hook, so nothing was removed: look at \
                 it, and run this again once it is right or gone",
                file.display()
            )
        };
        let Some(bytes) = there(&file).with_context(judging)? else {
            continue;
        };
        let root: Value = serde_json::from_slice(&bytes).with_context(judging)?;
        if !managed::holds_every_accounts(host, &root) {
            continue;
        }
        let config = HostConfig::for_every_account(host, file.clone())?;
        ensure!(
            managed::only_ours(&config, &bytes),
            "{} holds more than OpenMoat's hook, so nothing was removed: take OpenMoat's entries \
             (`guard --host {} --system`) out of it, then run this again",
            file.display(),
            host.id()
        );
        if let Some(folder) = file.parent() {
            trust::only_administrators(folder)?;
        }
        found.push(file);
    }
    Ok(found)
}

/// Remove `files`, as [`removable`] named them.
pub fn remove(files: &[PathBuf]) -> Result<()> {
    for file in files {
        fs::remove_file(file).with_context(|| format!("removing {}", file.display()))?;
        if let Some(folder) = file.parent() {
            system::flush(folder)?;
        }
    }
    Ok(())
}

/// What an agent's file holds, as any account sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Holds {
    /// There is no file.
    None,
    /// The hook of every account.
    EveryAccount,
    /// Something else: a person's own hook, or an administrator's settings.
    Other,
    /// It cannot be read, so every call is denied when there is no layer.
    Unreadable,
}

/// One agent's file for `managed status`.
#[derive(Debug, Serialize)]
pub struct Shown {
    agent: &'static str,
    pub name: &'static str,
    pub path: PathBuf,
    pub holds: Holds,
}

/// Every agent's file, for any account.
pub fn shown() -> Vec<Shown> {
    files()
        .map(|(host, path)| Shown {
            agent: host.id(),
            name: host.display_name(),
            holds: match managed::runs_for_every_account(host, &path) {
                Ok(true) => Holds::EveryAccount,
                Ok(false) if path.exists() => Holds::Other,
                Ok(false) => Holds::None,
                Err(_) => Holds::Unreadable,
            },
            path,
        })
        .collect()
}

/// What keeps a hook from being the one this program installs, that no other
/// account can change and that its agent runs: each finding's name and detail.
pub fn findings() -> Result<Vec<(&'static str, String)>> {
    let mut found = Vec::new();
    for hook in hooks()? {
        hook.findings(&mut |check, detail: String| {
            found.push((check, format!("{}: {detail}", hook.host.display_name())));
        });
    }
    Ok(found)
}

impl Hook {
    fn findings(&self, add: &mut dyn FnMut(&'static str, String)) {
        let file = self.file.display();
        match there(&self.file) {
            Err(error) => add("hook-changed", format!("{error:#}")),
            Ok(None) => add("hook-missing", format!("there is no {file}")),
            Ok(Some(bytes)) => {
                if bytes != self.text.as_bytes() {
                    let detail = format!("{file} is not what this program installs");
                    add("hook-changed", detail);
                } else if let Err(error) = system::everyone_reads(&self.file) {
                    add("hook-changed", format!("{error:#}"));
                }
                for program in managed::every_accounts_programs(self.host, &bytes) {
                    let program = Path::new(&program);
                    let sound = trust::only_administrators(program)
                        .and_then(|()| system::everyone_runs(program));
                    if let Err(error) = sound {
                        add("hook-program", format!("{error:#}"));
                    }
                }
            }
        }
        if let Err(error) = trust::only_administrators(nearest(&self.file)) {
            add("hook-writable", format!("{error:#}"));
        }
        if let Some(why) = crate::project_settings::system::switched_off(self.host, &self.file) {
            add("hook-off", why);
        }
        if let Some(why) = self.replaced() {
            add("hook-replaced", why);
        }
    }

    /// Why the agent applies another source instead of the file
    /// ([`managed::shadow`]); `None` when it does not, or that source holds
    /// the hook too or has the agent combine them.
    fn replaced(&self) -> Option<String> {
        let hooks = managed::hooks_of(self.host)?;
        let source = managed::shadow(hooks)?;
        let why = match profile(&source) {
            Ok(root) if managed::holds_every_accounts(self.host, &root) => return None,
            Ok(root) if hooks.combined_by.is_some_and(|(k, v)| root[k] == v) => return None,
            Ok(_) => "is applied instead of the file and does not hold the hook".to_owned(),
            Err(error) => format!("may be applied instead of the file: {error:#}"),
        };
        Some(format!("{} {why}", source.display()))
    }
}

/// On the sealed system volume, like `/bin/ls` ([`trust`]).
const PLUTIL: &str = "/usr/bin/plutil";

/// The macOS device profile at `path` as the document its agent makes of it.
fn profile(path: &Path) -> Result<Value> {
    let out = Command::new(PLUTIL)
        .env_clear()
        .args(["-convert", "json", "-o", "-", "--"])
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("running {PLUTIL}"))?;
    ensure!(out.status.success(), "{PLUTIL} cannot read it");
    serde_json::from_slice(&out.stdout).context("it is not a settings object")
}
