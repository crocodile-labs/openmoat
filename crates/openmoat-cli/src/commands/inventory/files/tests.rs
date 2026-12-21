use openmoat_hosts::Location;

use super::*;

/// A state directory whose `hosts.json` puts `host`'s configuration
/// directory at `dir`, which exists: every file read is the test's own,
/// never one of the person's agents'.
fn set_up(root: &Path, host: Host, dir: &Path) -> (Home, HostConfig) {
    let home = Home::at(root.join("state"));
    std::fs::create_dir_all(home.root()).unwrap();
    std::fs::create_dir_all(dir).unwrap();
    let mut recorded = Recorded::default();
    recorded
        .dirs
        .insert(host.id().to_owned(), dir.to_path_buf());
    recorded.save(&home).unwrap();
    let config = HostConfig::for_host(&home, host).unwrap();
    (home, config)
}

fn listed(home: &Home, config: &HostConfig, lock: Option<&Lock>) -> Vec<File> {
    listed_under(home, config, lock, None)
}

fn listed_under(
    home: &Home,
    config: &HostConfig,
    lock: Option<&Lock>,
    key: Option<&OrgKey>,
) -> Vec<File> {
    let recorded = Recorded::load(home).unwrap();
    let binary = home.root().join("openmoat");
    let seen = Seen {
        home,
        binary: &binary,
        lock,
        recorded: &recorded,
        key,
    };
    of(&seen, config, &config.state(&binary))
}

/// A host with one configuration directory (no location rules of its own)
/// whose hook file is JSON entries.
fn json_host() -> Host {
    Host::ALL
        .into_iter()
        .find(|h| {
            h.spec().install.as_ref().is_some_and(|i| {
                let entries = matches!(i.hook_file, HookLayout::Entries(_));
                matches!(i.location, Location::OneDir) && entries
            })
        })
        .unwrap()
}

fn kinds(files: &[File]) -> Vec<(ConfigKind, &str)> {
    files
        .iter()
        .map(|f| (f.facts.kind, f.facts.file.as_str()))
        .collect()
}

/// Every host's hook file comes first, named by its spec's base name; its
/// MCP files and plugin files follow by theirs; none is a path.
#[test]
fn each_spec_file_of_an_agent_is_listed_by_its_name() {
    for host in Host::ALL {
        let Some(install) = host.spec().install.as_ref() else {
            continue;
        };
        let tmp = tempfile::tempdir().unwrap();
        let (home, config) = set_up(tmp.path(), host, &tmp.path().join("agent"));
        let files = listed(&home, &config, None);
        let names = kinds(&files);
        let id = host.id();
        assert_eq!(
            names.first(),
            Some(&(ConfigKind::HookConfig, base(install.config_file))),
            "{id}"
        );
        assert!(files.len() <= MAX_CONFIGS_PER_AGENT, "{id}");
        for file in &files {
            let name = file.facts.file.as_str();
            assert!(!name.contains(['/', '\\']), "{id}: {name}");
            let system = file.facts.kind == ConfigKind::SystemSettings;
            assert_eq!(file.facts.scope == ConfigScope::System, system, "{id}");
            if !system {
                assert!(!file.facts.exists, "{id}: {name} is the test's, and absent");
            }
        }
        let mcp_names: Vec<&'static str> = match host.spec().mcp.as_ref().map(|m| m.user_file) {
            Some(
                McpFile::BesideHookFile(n) | McpFile::InConfigDir(n) | McpFile::BesideDefaultDir(n),
            ) => vec![n],
            Some(McpFile::EachInConfigDir(names)) => names.to_vec(),
            Some(McpFile::HookFile) | None => Vec::new(),
        };
        let hook_name = base(install.config_file);
        for name in mcp_names.into_iter().filter(|n| base(n) != hook_name) {
            assert!(
                names.contains(&(ConfigKind::McpConfig, base(name))),
                "{id}: {name}"
            );
        }
        for extra in install.extra_files {
            match extra {
                ExtraFile::InConfigDir(parts) => {
                    let last = parts.last().copied().unwrap();
                    assert!(names.contains(&(ConfigKind::Plugin, last)), "{id}: {last}");
                }
            }
        }
    }
}

/// A configuration directory a variable or a record moved says so, and
/// where it went stays in the local document: the facts never hold it.
#[test]
fn a_moved_config_dir_is_flagged_not_named() {
    let host = json_host();
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("clients").join("acme-corp").join("agent");
    let (home, config) = set_up(tmp.path(), host, &dir);
    std::fs::create_dir_all(config.settings_path.parent().unwrap()).unwrap();
    std::fs::write(&config.settings_path, "{}\n").unwrap();
    let files = listed(&home, &config, None);
    let user: Vec<&File> = files
        .iter()
        .filter(|f| f.facts.scope == ConfigScope::User)
        .collect();
    assert!(!user.is_empty());
    assert!(user.iter().all(|f| f.facts.moved), "{files:?}");
    assert!(files[0].facts.exists);
    assert!(
        files[0].path.contains("acme-corp"),
        "the local document says where"
    );
    let facts: Vec<&ConfigFile> = files.iter().map(|f| &f.facts).collect();
    let sent = serde_json::to_string(&facts).unwrap();
    assert!(!sent.contains("acme-corp"), "{sent}");
    assert!(!sent.contains(&*tmp.path().to_string_lossy()), "{sent}");

    // The spec's own default directory is not moved. Only paths are
    // compared: nothing in it is read.
    let install = host.spec().install.as_ref().unwrap();
    let other = tempfile::tempdir().unwrap();
    let state = Home::at(other.path().join("state"));
    std::fs::create_dir_all(state.root()).unwrap();
    let mut recorded = Recorded::default();
    let default = user_home().unwrap().join(install.dir_name);
    recorded.dirs.insert(host.id().to_owned(), default);
    recorded.save(&state).unwrap();
    assert!(!moved(&HostConfig::for_host(&state, host).unwrap()));
}

/// A file the lock pins is `pinned` while it matches and `drifted` once it
/// changed; a file it does not pin is `not_pinned`.
#[test]
fn drift_and_pin_come_from_the_lock() {
    let host = json_host();
    let tmp = tempfile::tempdir().unwrap();
    let (home, config) = set_up(tmp.path(), host, &tmp.path().join("agent"));
    let hook_file = config.settings_path.clone();
    std::fs::create_dir_all(hook_file.parent().unwrap()).unwrap();
    std::fs::write(&hook_file, "{}\n").unwrap();
    let lock = Lock::pin(
        &home.root().join("openmoat"),
        std::slice::from_ref(&hook_file),
    )
    .unwrap();

    let key = OrgKey::new(&[3; OrgKey::LEN]);

    let files = listed_under(&home, &config, Some(&lock), Some(&key));
    assert_eq!(files[0].facts.pin, PinState::Pinned);
    assert_eq!(files[0].facts.parse, ParseState::Ok);
    let modified = files[0].facts.modified_ms.unwrap();
    assert_eq!(modified, ConfigFile::minute(modified));
    let before = files[0].facts.digest.clone().unwrap();
    for file in files
        .iter()
        .filter(|f| f.facts.scope == ConfigScope::User)
        .skip(1)
    {
        assert_eq!(file.facts.pin, PinState::NotPinned, "{}", file.path);
        assert_eq!(file.facts.digest, None, "{}: no file, no digest", file.path);
    }

    std::fs::write(&hook_file, "{\"changed\": true}\n").unwrap();
    let files = listed_under(&home, &config, Some(&lock), Some(&key));
    assert_eq!(files[0].facts.pin, PinState::Drifted);
    assert_ne!(files[0].facts.digest.clone().unwrap(), before);
    let local = listed(&home, &config, None);
    assert_eq!(local[0].facts.pin, PinState::NotPinned);
    assert_eq!(local[0].facts.digest, None, "no key, no digest");
}
