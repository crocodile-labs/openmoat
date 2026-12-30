//! `openmoat managed install`, `status` and `remove` with the hook of every
//! account. The test's own account stands in for the administrator, below
//! `MOAT_TEST_SYSTEM_ROOT`.

use std::os::unix::fs::PermissionsExt as _;

use super::*;
use crate::common::{FAILED, json};
use crate::managed_layer::install::Machine;
use crate::managed_layer::set_mode;
use crate::team_mode;

const HOOKS: [&str; 1] = ["--hooks"];

/// Both agents set up for this account, with a layer's place and a team's key.
fn machine() -> Option<Machine> {
    Machine::on(installed())
}

/// Each host's file, in the order they are written.
fn files(m: &Machine) -> Vec<PathBuf> {
    let hosts = hosts().into_iter();
    hosts.map(|(_, hooks)| managed_file(&m.sb, hooks)).collect()
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// Install the layer at serial 1 with the hooks; what it said.
fn installs(m: &Machine) -> String {
    let out = m.install(&m.publish(1, RULES), &HOOKS);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    text(&out)
}

/// The install is refused for `why`, with no layer and no file changed.
fn refused(m: &Machine, why: &str) {
    let read = || {
        files(m)
            .iter()
            .map(|f| fs::read(f).ok())
            .collect::<Vec<_>>()
    };
    let (layer, before) = (fs::read(layer_file(&m.sb)).ok(), read());
    let out = m.install(&m.publish(2, RULES), &HOOKS);
    assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
    assert!(text(&out).contains(why), "{why}: {}", text(&out));
    assert_eq!(fs::read(layer_file(&m.sb)).ok(), layer);
    assert_eq!(read(), before);
}

fn remove(m: &Machine, more: &[&str]) -> Output {
    m.sb.moat_as_person(&[&["managed", "remove"], more].concat())
}

/// What `status --check --hooks` finds: the names, in order.
fn found(m: &Machine) -> Vec<String> {
    let signer = team_mode::signer(&m.key);
    let check = [
        "managed", "status", "--check", "--hooks", "--signer", &signer,
    ];
    let out =
        m.sb.moat(&[&check[..], &["--serial", "1", "--format", "json"]].concat());
    let report = json(&out);
    let findings = report["findings"].as_array().unwrap();
    let code = if findings.is_empty() { OK } else { FAILED };
    assert_eq!(out.status.code(), Some(code), "{report}");
    let name = |finding: &Value| finding["check"].as_str().unwrap().to_owned();
    findings.iter().map(name).collect()
}

/// The account is not locked out: its own hook and those in place answer an
/// allowed call, or leave it to each other, and deny nothing.
fn nobody_is_locked_out(m: &Machine) {
    let call = payload(&m.sb, Host::ClaudeCode, "ls").replace("\"t1\"", "\"own\"");
    let personal = m.sb.guard_homed(Host::ClaudeCode.id(), &call);
    assert_ne!(decision(&personal).0, "deny", "{}", text(&personal));
    for (host, hooks) in hosts() {
        if managed_file(&m.sb, hooks).exists() {
            assert_eq!(ask(&m.sb, host, "ls").0, "allow");
        }
    }
}

#[test]
fn installs_the_layer_then_both_hooks() {
    let Some(m) = machine() else { return };
    let said = installs(&m);
    assert_eq!(
        said.matches("for every account is installed").count(),
        2,
        "{said}"
    );
    for ((host, _), file) in hosts().into_iter().zip(files(&m)) {
        let root: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        let install = host.spec().install.as_ref().unwrap();
        let layout = install.hook_file.entries().unwrap();
        let programs = layout.every_accounts_programs(&root, host.id());
        assert_eq!(programs.len(), 1, "{root}");
        assert!(programs.iter().next().unwrap().ends_with("/openmoat"));
        for hook in install.hooks {
            assert!(
                root["hooks"][hook.event].is_array(),
                "{}: {root}",
                hook.event
            );
        }
        // It names no one's directory and asks to block when the guard fails.
        let shown = root.to_string();
        assert!(!shown.contains("--home"), "{shown}");
        assert!(!shown.contains(m.sb.home.to_str().unwrap()), "{shown}");
        if layout.knows_on_failure() {
            assert!(shown.contains(r#""onFailure":"block""#), "{shown}");
        }
        assert_eq!(mode(&file), 0o644);
        assert_eq!(mode(file.parent().unwrap()), 0o755);
    }
    let (verdict, reason) = ask(&m.sb, Host::ClaudeCode, "make deploy prod");
    assert_eq!(verdict, "deny");
    assert!(reason.contains("managed:acme:policy:no-deploy"), "{reason}");
    nobody_is_locked_out(&m);
    let status = json(&m.sb.moat(&["managed", "status", "--format", "json"]));
    for hook in status["hooks"].as_array().unwrap() {
        assert_eq!(hook["holds"], "every-account", "{status}");
    }
}

#[test]
fn a_file_with_other_settings_refuses_everything() {
    let Some(m) = machine() else { return };
    let theirs = json!({ "hooks": { "PreToolUse": [{ "hooks": [
        { "type": "command", "command": "/opt/theirs" }] }] } });
    // The last file written is enough to refuse the first.
    for file in files(&m) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        for other in [theirs.to_string(), "{".to_owned()] {
            fs::write(&file, other).unwrap();
            refused(&m, "holds more than OpenMoat's hook");
        }
        fs::remove_file(&file).unwrap();
        symlink(m.sb.home.join("elsewhere"), &file).unwrap();
        refused(&m, "a link is not followed");
        fs::remove_file(&file).unwrap();
    }
    installs(&m);
}

/// A folder of an agent's others can write, or not every account can read.
#[test]
fn an_unsafe_folder_refuses_everything() {
    let Some(m) = machine() else { return };
    for file in files(&m) {
        let folder = file.parent().unwrap();
        fs::create_dir_all(folder).unwrap();
        for (path, mode, why) in [
            (folder, 0o775, "may change it"),
            (folder.parent().unwrap(), 0o757, "may change it"),
            (folder, 0o700, "not every account"),
            (folder.parent().unwrap(), 0o750, "not every account"),
        ] {
            set_mode(path, mode);
            refused(&m, why);
            // Judged, not changed.
            assert_eq!(self::mode(path), mode);
            set_mode(path, 0o755);
        }
    }
    installs(&m);
}

/// `init --managed` wrote it for one person; it would deny everyone else.
#[test]
fn replaces_a_persons_managed_hook() {
    let Some(m) = machine() else { return };
    let (_, hooks) = hosts()[0];
    let file = managed_file(&m.sb, hooks);
    let out =
        m.sb.moat_as_person(&["init", "--yes", "--managed", "--no-mcp-proxy"]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(fs::read_to_string(&file).unwrap().contains("--home"));
    // Without the layer it is a person's, and `remove` leaves it.
    assert!(text(&remove(&m, &[])).contains("no policy to remove"));
    assert!(file.exists());
    installs(&m);
    let now = fs::read_to_string(&file).unwrap();
    assert!(now.contains("--system") && !now.contains("--home"), "{now}");
}

#[test]
fn again_changes_nothing() {
    let Some(m) = machine() else { return };
    installs(&m);
    let state = |m: &Machine| {
        let stamp = |f: PathBuf| {
            (
                fs::read(&f).unwrap(),
                fs::metadata(&f).unwrap().modified().unwrap(),
            )
        };
        files(m).into_iter().map(stamp).collect::<Vec<_>>()
    };
    let before = state(&m);
    let said = installs(&m);
    assert_eq!(said.matches("is in place already").count(), 2, "{said}");
    assert_eq!(state(&m), before);
}

#[test]
fn again_repairs() {
    let Some(m) = machine() else { return };
    installs(&m);
    let whole: Vec<Vec<u8>> = files(&m).iter().map(|f| fs::read(f).unwrap()).collect();
    let other_program = |file: &Path| {
        let text = fs::read_to_string(file).unwrap();
        fs::write(
            file,
            text.replace(env!("CARGO_BIN_EXE_openmoat"), "/tmp/openmoat"),
        )
        .unwrap();
    };
    let damages: [&dyn Fn(&Path); 5] = [
        &|file| fs::remove_file(file).unwrap(),
        &|file| fs::remove_dir_all(file.parent().unwrap().parent().unwrap()).unwrap(),
        &|file| set_mode(file, 0o666),
        &|file| set_mode(file, 0o600),
        &other_program,
    ];
    for damage in damages {
        for file in files(&m) {
            damage(&file);
        }
        let said = installs(&m);
        assert_eq!(
            said.matches("for every account is installed").count(),
            2,
            "{said}"
        );
        for (file, whole) in files(&m).iter().zip(&whole) {
            assert_eq!(&fs::read(file).unwrap(), whole);
            assert_eq!(mode(file), 0o644);
        }
        assert_eq!(found(&m), Vec::<String>::new());
    }
}

#[test]
fn without_hooks_leaves_them() {
    let Some(m) = machine() else { return };
    let said = m.installs(1, RULES);
    assert!(!said.contains("--hooks"), "{said}");
    assert!(files(&m).iter().all(|f| !f.exists()));
    installs(&m);
    let file = &files(&m)[0];
    set_mode(file, 0o600);
    let said = m.installs(2, RULES);
    assert!(said.contains("files were not changed"), "{said}");
    assert_eq!(mode(file), 0o600);
}

/// A step that fails leaves a state that denies no one, and the next run
/// completes it. A folder its own account may not write fails the step.
#[test]
fn cut_short_no_account_is_locked_out() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let Some(m) = machine() else { return };
    let files = files(&m);
    for (written, stop) in files.iter().enumerate() {
        fs::create_dir_all(stop.parent().unwrap()).unwrap();
        set_mode(stop.parent().unwrap(), 0o555);
        let out = m.install(&m.publish(1, RULES), &HOOKS);
        assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
        assert!(layer_file(&m.sb).exists());
        assert_eq!(files.iter().filter(|f| f.exists()).count(), written);
        nobody_is_locked_out(&m);
        set_mode(stop.parent().unwrap(), 0o755);
    }
    installs(&m);
    for (gone, stop) in files.iter().enumerate() {
        set_mode(stop.parent().unwrap(), 0o555);
        let out = remove(&m, &[]);
        assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
        assert!(layer_file(&m.sb).exists());
        assert_eq!(files.iter().filter(|f| !f.exists()).count(), gone);
        nobody_is_locked_out(&m);
        set_mode(stop.parent().unwrap(), 0o755);
    }
    assert_eq!(remove(&m, &[]).status.code(), Some(OK));
    nobody_is_locked_out(&m);
}

#[test]
fn remove_takes_hooks_first() {
    let Some(m) = machine() else { return };
    installs(&m);
    // One file that cannot be told from the hook's keeps everything there.
    let second = &files(&m)[1];
    let whole = fs::read_to_string(second).unwrap();
    let mut more: Value = serde_json::from_str(&whole).unwrap();
    more["theirs"] = json!(true);
    for (text_now, why) in [
        (more.to_string(), "holds more than OpenMoat's hook"),
        ("{".to_owned(), "cannot tell whether"),
    ] {
        fs::write(second, text_now).unwrap();
        for args in [&[][..], &HOOKS] {
            let out = remove(&m, args);
            assert_eq!(out.status.code(), Some(USAGE), "{}", text(&out));
            assert!(text(&out).contains(why), "{}", text(&out));
            assert!(files(&m).iter().all(|f| f.exists()) && layer_file(&m.sb).exists());
        }
    }
    fs::write(second, whole).unwrap();
    let out = remove(&m, &[]);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(files(&m).iter().all(|f| !f.exists()) && !layer_file(&m.sb).exists());
    nobody_is_locked_out(&m);
    // A layer that is gone, with its folder, does not keep the hooks there.
    installs(&m);
    fs::remove_dir_all(layer_file(&m.sb).parent().unwrap()).unwrap();
    assert_eq!(remove(&m, &[]).status.code(), Some(OK));
    nobody_is_locked_out(&m);
}

#[test]
fn remove_hooks_keeps_the_layer() {
    let Some(m) = machine() else { return };
    installs(&m);
    let out = remove(&m, &HOOKS);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        text(&out).contains("policy was not changed"),
        "{}",
        text(&out)
    );
    assert!(files(&m).iter().all(|f| !f.exists()) && layer_file(&m.sb).exists());
    nobody_is_locked_out(&m);
    let out = remove(&m, &HOOKS);
    assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    assert!(
        text(&out).contains("no hook of every account"),
        "{}",
        text(&out)
    );
}

#[test]
fn check_reports_each_finding() {
    let Some(m) = machine() else { return };
    m.installs(1, RULES);
    assert_eq!(found(&m), ["hook-missing", "hook-missing"]);
    installs(&m);
    assert_eq!(found(&m), Vec::<String>::new());
    for file in files(&m) {
        let whole = fs::read_to_string(&file).unwrap();
        fs::write(&file, whole.replace("--system", "--systems")).unwrap();
        assert_eq!(found(&m), ["hook-changed"]);
        fs::write(&file, &whole).unwrap();
        set_mode(&file, 0o600);
        assert_eq!(found(&m), ["hook-changed"]);
        set_mode(&file, 0o664);
        assert_eq!(found(&m), ["hook-writable"]);
        set_mode(&file, 0o644);
        let folder = file.parent().unwrap();
        set_mode(folder, 0o777);
        assert_eq!(found(&m), ["hook-writable"]);
        set_mode(folder, 0o755);

        // The program the file names is judged, not the one that checks.
        let program = m.sb.system_root().join("openmoat");
        fs::write(&program, "").unwrap();
        let text = whole.replace(env!("CARGO_BIN_EXE_openmoat"), program.to_str().unwrap());
        fs::write(&file, text).unwrap();
        for (mode, more) in [
            (0o755, &[][..]),
            (0o775, &["hook-program"]),
            (0o700, &["hook-program"]),
        ] {
            set_mode(&program, mode);
            assert_eq!(found(&m), [&["hook-changed"], more].concat(), "{mode:o}");
        }
        fs::write(&file, &whole).unwrap();
    }
    // A layer that is gone is missing, not damaged, though every call is denied.
    fs::remove_file(layer_file(&m.sb)).unwrap();
    assert_eq!(found(&m), ["missing"]);
}

#[test]
fn check_reports_a_replaced_or_disabled_hook() {
    let Some(m) = machine() else { return };
    installs(&m);
    let file = &files(&m)[0];
    let settings = file
        .parent()
        .unwrap()
        .with_file_name("managed-settings.json");
    for (text, finding) in [
        (r#"{"disableAllHooks": true}"#, &["hook-off"][..]),
        // The hook is one of the managed ones.
        (r#"{"allowManagedHooksOnly": true}"#, &[]),
        (r#"{"requiredMinimumVersion": "2.1.295"}"#, &[]),
    ] {
        fs::write(&settings, text).unwrap();
        assert_eq!(found(&m), finding, "{text}");
    }
    let Some(profile) = hosts()[0]
        .1
        .shadowed_by
        .first()
        .filter(|_| cfg!(target_os = "macos"))
    else {
        return;
    };
    let profile =
        m.sb.system_root()
            .join(profile.path.trim_start_matches('/'));
    fs::create_dir_all(profile.parent().unwrap()).unwrap();
    let hook = fs::read_to_string(file).unwrap();
    for (text, finding) in [
        (r#"{"model": "x"}"#, &["hook-replaced"][..]),
        (r#"{"model": "x", "managedSourcesBehavior": "merge"}"#, &[]),
        (&hook, &[]),
        ("no settings", &["hook-replaced"]),
    ] {
        fs::write(&profile, text).unwrap();
        // As a device profile leaves it, where the text is one at all.
        let _ = Command::new("/usr/bin/plutil")
            .args(["-convert", "binary1"])
            .arg(&profile)
            .output();
        assert_eq!(found(&m), finding, "{text}");
    }
}

/// `init` asks the agent on `PATH` for its version; root must run none.
#[test]
fn never_runs_claude_from_path() {
    let Some(m) = machine() else { return };
    let planted = m.sb.home.join("planted");
    fs::create_dir_all(&planted).unwrap();
    let ran = m.sb.home.join("ran");
    for (host, _) in hosts() {
        let program = planted.join(host.spec().process.names[0]);
        fs::write(&program, format!("#!/bin/sh\ntouch '{}'\n", ran.display())).unwrap();
        set_mode(&program, 0o755);
    }
    let bundle = m.publish(1, RULES);
    let signer = team_mode::signer(&m.key);
    let install = [
        "managed",
        "install",
        bundle.to_str().unwrap(),
        "--signer",
        &signer,
        "--hooks",
    ];
    let check = [
        "managed", "status", "--check", "--hooks", "--signer", &signer, "--serial", "1",
    ];
    for args in [&install[..], &check, &["managed", "remove"]] {
        let mut command = m.sb.command();
        let command = command
            .args(args)
            .env("MOAT_ASSUME_TTY", "1")
            .env("PATH", &planted);
        let out = output(command, None);
        assert_eq!(out.status.code(), Some(OK), "{}", text(&out));
    }
    assert!(!ran.exists());
}
