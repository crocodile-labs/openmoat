//! `openmoat managed install` and `remove`. The test's own account stands in
//! for the administrator, below `MOAT_TEST_SYSTEM_ROOT`.

use std::process::{Command, Output, Stdio};
use std::time::Duration;

use super::*;
use crate::human_only::stand_in;

/// A machine with a layer's place and a team's key.
pub(super) struct Machine {
    pub sb: Sandbox,
    pub key: PathBuf,
}

impl Machine {
    /// `None` without `ssh-keygen`.
    pub fn new() -> Option<Self> {
        Self::on(installed())
    }

    fn on(sb: Sandbox) -> Option<Self> {
        let above = layer_file(&sb).ancestors().nth(2).unwrap().to_path_buf();
        fs::create_dir_all(&above).unwrap();
        for folder in above
            .ancestors()
            .take_while(|f| f.starts_with(sb.system_root()))
        {
            set_mode(folder, 0o755);
        }
        let key = new_key(&sb, "acme")?;
        Some(Self { sb, key })
    }

    /// The folder the layer's own folder is in.
    pub fn above(&self) -> PathBuf {
        layer_file(&self.sb).ancestors().nth(2).unwrap().to_owned()
    }

    pub fn publish(&self, serial: u64, rules: &str) -> PathBuf {
        let name = format!("v{serial}-{}", team_mode::hex(rules.as_bytes()));
        team_mode::publish(&self.sb.home, &name, serial, rules, &self.key)
    }

    fn command(&self, bundle: &Path, more: &[&str]) -> Command {
        let mut command = self.sb.command();
        command
            .env("MOAT_ASSUME_TTY", "1")
            .args(["managed", "install"])
            .arg(bundle)
            .args(["--signer", &team_mode::signer(&self.key)])
            .args(more);
        command
    }

    pub fn install(&self, bundle: &Path, more: &[&str]) -> Output {
        output(&mut self.command(bundle, more), None)
    }

    /// Install `rules` at `serial`, which must go through.
    pub fn installs(&self, serial: u64, rules: &str) -> String {
        let out = self.install(&self.publish(serial, rules), &[]);
        assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
        text(&out)
    }

    /// `out` refused for `why`, and the layer is as it was.
    fn refused(&self, attempt: impl FnOnce() -> Output, why: &str) {
        let file = layer_file(&self.sb);
        let before = fs::read(&file).ok();
        let out = attempt();
        assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
        assert!(text(&out).contains(why), "{why}: {}", text(&out));
        assert_eq!(fs::read(&file).ok(), before);
        self.no_leftovers();
    }

    /// Nothing but the layer and its lock file is in its folder.
    fn no_leftovers(&self) {
        let Ok(folder) = fs::read_dir(layer_file(&self.sb).parent().unwrap()) else {
            return;
        };
        for entry in folder {
            let name = entry.unwrap().file_name().into_string().unwrap();
            assert!(["policy.json", ".lock"].contains(&name.as_str()), "{name}");
        }
    }

    fn serial(&self) -> u64 {
        let status = managed_status(&self.sb);
        assert_eq!(status["layer"]["signature_verifies"], true, "{status}");
        status["layer"]["serial"].as_u64().unwrap()
    }
}

pub(super) fn new_key(sb: &Sandbox, name: &str) -> Option<PathBuf> {
    let keys = sb.home.join("keys");
    fs::create_dir_all(&keys).unwrap();
    team_mode::keypair(&keys, name)
}

const MORE: &str = "version: 1\n\
    deny:\n  - id: no-deploy\n    shell: ['make deploy*', 'make ship*']\n\
    review:\n  - id: release\n    shell: ['make release*']\n";
const LESS: &str = "version: 1\nreview:\n  - id: release\n    shell: ['make release*']\n";

#[test]
fn an_installed_bundle_is_obeyed_and_removed() {
    let Some(m) = Machine::new() else { return };
    let said = m.installs(1, RULES);
    assert!(said.contains("`acme`, serial 1, is installed"), "{said}");
    assert_denied(&m.sb, "make deploy prod", "managed:acme:policy:no-deploy");
    let said = m.installs(2, MORE);
    assert!(said.contains("replaces serial 1"), "{said}");
    assert_denied(&m.sb, "make ship", "managed:acme:policy:no-deploy");
    m.no_leftovers();

    let remove = || m.sb.moat_as_person(&["managed", "remove"]);
    let out = remove();
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(text(&out).contains("is removed"), "{}", text(&out));
    assert_eq!(bash(&m.sb, "make ship").0, "defer");
    let out = remove();
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(text(&out).contains("no policy to remove"), "{}", text(&out));
    // The floor went with it.
    assert!(m.installs(1, RULES).contains("is installed"));
}

/// Without the tests' stand-in, an account that is not root is refused before
/// anything is read or written.
#[test]
fn needs_administrator() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let Some(m) = Machine::new() else { return };
    let bundle = m.publish(1, RULES);
    let mut remove = m.sb.command();
    remove
        .env("MOAT_ASSUME_TTY", "1")
        .args(["managed", "remove"]);
    for mut command in [m.command(&bundle, &[]), remove] {
        let out = output(command.env_remove("MOAT_TEST_SYSTEM_ROOT"), None);
        assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
        assert!(
            text(&out).contains("only this computer's administrator"),
            "{}",
            text(&out)
        );
    }
}

#[test]
fn agent_parent_refused() {
    let Some(m) = Machine::new() else { return };
    m.installs(1, RULES);
    let agent = stand_in(&m.sb.home, Host::ClaudeCode.spec().process.names[0]);
    let bundle = m.publish(2, MORE);
    let signer = team_mode::signer(&m.key);
    let bundle = bundle.to_str().unwrap();
    for args in [
        &["managed", "install", bundle, "--signer", &signer][..],
        &["managed", "remove"],
    ] {
        m.refused(
            || {
                let mut command = m.sb.configure(Command::new(&agent));
                output(command.arg(env!("CARGO_BIN_EXE_openmoat")).args(args), None)
            },
            "not by an agent",
        );
    }
}

#[test]
fn forged_bundle_refused() {
    let Some(m) = Machine::new() else { return };
    m.installs(1, RULES);
    let changed = |name: &str, from: &str, to: &str| {
        let bundle = m.publish(2, MORE);
        let file = bundle.join(name);
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains(from));
        fs::write(&file, text.replace(from, to)).unwrap();
        bundle
    };
    let rules = changed("policy.yaml", "make ship", "make nothing");
    m.refused(|| m.install(&rules, &[]), "does not match the digest");
    let manifest = changed("openmoat-team.yaml", "serial: 2", "serial: 9");
    m.refused(|| m.install(&manifest, &[]), "does not verify");
    // The same key's signature over something else.
    let other_use = m.publish(2, MORE);
    team_mode::sign(&other_use, &m.key, "openmoat-pack");
    m.refused(|| m.install(&other_use, &[]), "does not verify");
    // A link out of the folder, and a file that never ends.
    let linked = m.publish(2, MORE);
    fs::rename(linked.join("policy.yaml"), m.sb.home.join("outside")).unwrap();
    symlink(m.sb.home.join("outside"), linked.join("policy.yaml")).unwrap();
    m.refused(|| m.install(&linked, &[]), "not a regular file");
    let allows = m.publish(
        2,
        "version: 1\nallow:\n  - id: a\n    shell: ['make deploy*']\n",
    );
    m.refused(|| m.install(&allows, &[]), "only narrows");
}

/// Neither a program on the caller's `PATH` nor its temporary folder is used.
#[test]
fn the_callers_environment_is_not_used() {
    let Some(m) = Machine::new() else { return };
    let bundle = m.publish(1, RULES);
    let planted = m.sb.home.join("planted");
    fs::create_dir_all(&planted).unwrap();
    let ran = m.sb.home.join("ran");
    for name in ["ssh-keygen", "ls", "chmod", "ps"] {
        let program = planted.join(name);
        let script = format!("#!/bin/sh\ntouch '{}'\n", ran.display());
        fs::write(&program, script).unwrap();
        set_mode(&program, 0o755);
    }
    let out = output(
        m.command(&bundle, &[])
            .env("PATH", &planted)
            .env("TMPDIR", m.sb.home.join("no-such-folder")),
        None,
    );
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(!ran.exists());
    assert_eq!(m.serial(), 1);
}

#[test]
fn another_key_is_refused_until_the_signer_is_replaced() {
    let Some(mut m) = Machine::new() else { return };
    m.installs(1, RULES);
    let old = std::mem::replace(&mut m.key, new_key(&m.sb, "next").unwrap());
    let bundle = m.publish(2, RULES);
    m.refused(|| m.install(&bundle, &[]), "signed by another key");
    let out = m.install(&bundle, &["--replace-signer"]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert_eq!(m.serial(), 2);
    // The old key is no longer good, nor is a bundle it did not sign.
    m.key = old;
    let bundle = m.publish(3, RULES);
    m.refused(|| m.install(&bundle, &[]), "signed by another key");
}

#[test]
fn an_older_or_other_bundle_is_refused() {
    let Some(m) = Machine::new() else { return };
    m.installs(5, RULES);
    let older = m.publish(4, RULES);
    m.refused(|| m.install(&older, &[]), "not above the installed 5");
    let same_serial = m.publish(5, MORE);
    m.refused(|| m.install(&same_serial, &[]), "not above the installed 5");
    let other_team = m.publish(6, MORE);
    let manifest = other_team.join("openmoat-team.yaml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, text.replace("name: acme", "name: other")).unwrap();
    team_mode::sign(&other_team, &m.key, team_mode::NAMESPACE);
    m.refused(|| m.install(&other_team, &[]), "`acme`'s is installed");
}

#[test]
fn the_same_bundle_again_writes_nothing() {
    let Some(m) = Machine::new() else { return };
    m.installs(1, RULES);
    let before = fs::read(layer_file(&m.sb)).unwrap();
    assert!(m.installs(1, RULES).contains("in force already"));
    assert_eq!(fs::read(layer_file(&m.sb)).unwrap(), before);
}

/// Whatever happened to the file or its folder, the next install mends it.
#[test]
fn a_damaged_layer_is_repaired() {
    // A file nobody may read stops this account, which is not root.
    let readable = |(why, _): &Damage| *why != "Permission denied";
    for (why, damage) in damages().into_iter().filter(readable) {
        let Some(m) = Machine::new() else { return };
        m.installs(3, RULES);
        damage(&layer_file(&m.sb));
        assert_denied(&m.sb, "ls", "kernel-integrity");
        if why == "update OpenMoat" {
            let bundle = m.publish(3, RULES);
            let out = m.install(&bundle, &[]);
            assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
            assert!(text(&out).contains("newer OpenMoat"), "{}", text(&out));
            continue;
        }
        // A mode takes nothing from the signature: the floor stands.
        if why.starts_with("mode") {
            let older = m.publish(2, RULES);
            let out = m.install(&older, &[]);
            assert!(text(&out).contains("not above"), "{why}: {}", text(&out));
            damage(&layer_file(&m.sb));
        }
        let said = m.installs(3, RULES);
        assert!(!said.contains("already"), "{why}: {said}");
        assert_eq!(bash(&m.sb, "ls").0, "allow", "{why}");
        assert_denied(&m.sb, "make deploy prod", "managed:acme:policy:no-deploy");
    }
}

/// Where the installed file is no bundle its signer signed, there is nothing
/// to compare with, and the install says so.
#[test]
fn an_unverified_file_sets_no_floor() {
    let Some(m) = Machine::new() else { return };
    m.installs(3, MORE);
    let file = layer_file(&m.sb);
    let edited = fs::read_to_string(&file).unwrap();
    fs::write(&file, edited.replace("serial: 3", "serial: 9")).unwrap();
    let said = m.installs(2, LESS);
    assert!(said.contains("does not verify"), "{said}");
    assert!(said.contains("neither its serial nor its rules"), "{said}");
    assert_eq!(m.serial(), 2);
}

#[test]
fn widening_refused_unless_this_serial_is_named() {
    let Some(m) = Machine::new() else { return };
    m.installs(1, MORE);
    let looser = m.publish(4, LESS);
    let refused = |more: &[&str]| {
        m.refused(|| m.install(&looser, more), "deny rule `policy:no-deploy`");
    };
    refused(&[]);
    // The installed serial, the next one, the one after the bundle's.
    for other in ["1", "2", "3", "5", "0"] {
        refused(&["--allow-widening", other]);
    }
    let out = m.install(&looser, &["--allow-widening", "4"]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        text(&out).contains("no longer held: deny rule `policy:no-deploy`"),
        "{}",
        text(&out)
    );
    assert_eq!(m.serial(), 4);
    // Left in a script, it does nothing for a later bundle: one that loosens
    // nothing goes in, one that does is refused.
    let out = m.install(&m.publish(5, MORE), &["--allow-widening", "4"]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let again = m.publish(6, LESS);
    m.refused(
        || m.install(&again, &["--allow-widening", "4"]),
        "--allow-widening 6",
    );
}

/// An install stopped at any moment leaves the old layer or the new one, and
/// the next one clears what it left.
#[test]
fn interrupted_install_keeps_old() {
    let Some(m) = Machine::new() else { return };
    m.installs(1, RULES);
    let folder = layer_file(&m.sb).parent().unwrap().to_path_buf();
    // As it is left between writing and renaming, and while verifying.
    let half = folder.join(".policy.json.tmp-1");
    fs::write(&half, "{\"version\":1,").unwrap();
    let staging = folder.join(".openmoat-staging-1-1");
    fs::create_dir_all(&staging).unwrap();
    fs::write(staging.join("signers"), "x").unwrap();
    assert_eq!(m.serial(), 1);
    assert_denied(&m.sb, "make deploy prod", "managed:acme:policy:no-deploy");
    m.installs(2, RULES);
    m.no_leftovers();

    let mut serial = 2;
    for step in 0..8 {
        let bundle = m.publish(serial + 1, RULES);
        let mut install = m
            .command(&bundle, &[])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(step * 12));
        let _ = install.kill();
        install.wait().unwrap();
        let now = m.serial();
        assert!(now == serial || now == serial + 1, "{now} after {serial}");
        serial = now;
    }
    m.installs(serial + 1, RULES);
    m.no_leftovers();
}

#[test]
fn two_installs_keep_higher_serial() {
    let Some(m) = Machine::new() else { return };
    let (low, high) = (m.publish(5, RULES), m.publish(6, RULES));
    for _ in 0..4 {
        let _ = m.sb.moat_as_person(&["managed", "remove"]);
        let started: Vec<_> = [&high, &low, &high, &low]
            .map(|bundle| {
                m.command(bundle, &[])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap()
            })
            .into();
        for mut install in started {
            install.wait().unwrap();
        }
        assert_eq!(m.serial(), 6);
    }
    m.no_leftovers();
}

/// Whoever can write the folder above can swap the layer's own.
#[test]
fn a_parent_others_may_write_is_refused() {
    let Some(m) = Machine::new() else { return };
    let bundle = m.publish(1, RULES);
    for mode in [0o775, 0o757] {
        set_mode(&m.above(), mode);
        m.refused(
            || m.install(&bundle, &[]),
            "another account could replace it",
        );
        m.refused(|| m.install(&bundle, &[]), &format!("mode {mode:o}"));
    }
    set_mode(&m.above(), 0o755);
    for entry in super::check::GRANTS {
        let Some(_given) = super::check::grant(&m.above(), entry) else {
            break;
        };
        m.refused(|| m.install(&bundle, &[]), "access list");
    }
    m.installs(1, RULES);
    // Nor is anything deleted there.
    set_mode(&m.above(), 0o775);
    m.refused(|| m.sb.moat_as_person(&["managed", "remove"]), "mode 775");
}

/// The layer's own folder is made right, not only refused.
#[test]
fn modes_do_not_depend_on_the_umask() {
    let Some(m) = Machine::new() else { return };
    let mut command = m.sb.configure(Command::new("/bin/sh"));
    command
        .env("MOAT_ASSUME_TTY", "1")
        .args(["-c", "umask 077; \"$@\"; exit $?", "sh"])
        .arg(env!("CARGO_BIN_EXE_openmoat"))
        .args(["managed", "install"])
        .arg(m.publish(1, RULES))
        .args(["--signer", &team_mode::signer(&m.key)]);
    let out = output(&mut command, None);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    let file = layer_file(&m.sb);
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&file), 0o644);
    assert_eq!(mode(file.parent().unwrap()), 0o755);
    assert_eq!(mode(&file.with_file_name(".lock")), 0o600);
}

/// No state of a person's can stop it, and it makes none.
#[test]
fn works_over_a_broken_lock_and_without_a_setup() {
    let Some(m) = Machine::new() else { return };
    for file in ["policy.lock", "policy.yaml"] {
        fs::write(m.sb.home.join(".moat").join(file), "{ broken").unwrap();
    }
    m.installs(1, RULES);
    assert_eq!(m.serial(), 1);

    let Some(m) = Machine::on(Sandbox::bare(&[])) else {
        return;
    };
    m.installs(1, RULES);
    assert_eq!(m.serial(), 1);
    assert!(!m.sb.home.join(".moat").exists());
}
