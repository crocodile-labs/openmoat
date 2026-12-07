//! `scripts/install.sh`, with `curl` and `gh` replaced by fakes on `PATH`.

use super::*;
use std::os::unix::fs::PermissionsExt as _;

fn executable(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// `curl -o FILE URL`: serves the rig's archive for any `.tar.xz` URL and its
/// `.sha256` for any `.sha256` URL, and records each URL.
const CURL: &str = r#"#!/bin/sh
out=; url=
while [ $# -gt 0 ]; do
    case "$1" in
        -o) out=$2; shift 2 ;;
        *) url=$1; shift ;;
    esac
done
printf '%s\n' "$url" >>"$FAKE_FETCH_LOG"
case "$url" in
    *.sha256) cp "$FAKE_RELEASE/$FAKE_ARCHIVE.sha256" "$out" ;;
    *.tar.xz) cp "$FAKE_RELEASE/$FAKE_ARCHIVE" "$out" ;;
    *) exit 22 ;;
esac
"#;

/// `gh`: `auth status` answers `$FAKE_GH_AUTH`; `attestation verify FILE`
/// passes only when FILE's SHA-256 is the one the release workflow attested.
const GH: &str = r#"#!/bin/sh
printf '%s GH_HOST=%s\n' "$*" "${GH_HOST:-}" >>"$FAKE_GH_LOG"
case "$1 $2" in
    "auth status") exit "$FAKE_GH_AUTH" ;;
    "attestation verify")
        for arg in "$@"; do
            if [ "$arg" = --help ]; then
                echo "      --signer-workflow string   Enforce that the workflow that signed the attestation matches"
                exit 0
            fi
        done
        if command -v sha256sum >/dev/null 2>&1; then
            got=$(sha256sum "$3" | cut -d ' ' -f 1)
        else
            got=$(shasum -a 256 "$3" | cut -d ' ' -f 1)
        fi
        if [ "$got" = "$FAKE_GH_ATTESTED" ]; then
            echo "Loaded 1 attestation from GitHub API"
            exit 0
        fi
        echo "Error: no attestation for sha256:$got" >&2
        exit 1
        ;;
esac
exit 2
"#;

/// A release archive holding `openmoat` and `moat` that print `version`.
fn archive(rig: &Rig, version: &str) {
    let stage = rig.dir.path().join(format!("stage-{version}"));
    let inner = stage.join("openmoat-test");
    fs::create_dir_all(&inner).unwrap();
    for name in ["openmoat", "moat"] {
        executable(
            &inner.join(name),
            &format!("#!/bin/sh\necho 'openmoat {version} (OpenMoat)'\n"),
        );
    }
    let status = Command::new("tar")
        .arg("-cJf")
        .arg(rig.served())
        .arg("-C")
        .arg(&stage)
        .arg("openmoat-test")
        .status()
        .unwrap();
    assert!(status.success(), "tar -cJf");
}

/// A release of `openmoat 9.9.9` whose archive the release workflow attested.
fn rig(gh: Gh) -> Rig {
    let rig = Rig {
        dir: tempfile::tempdir().unwrap(),
        archive: "openmoat-test.tar.xz",
    };
    fs::create_dir_all(rig.bin()).unwrap();
    fs::create_dir_all(rig.release()).unwrap();
    fs::create_dir_all(rig.dir.path().join("home")).unwrap();
    executable(&rig.bin().join("curl"), CURL);
    if !matches!(gh, Gh::Missing) {
        executable(&rig.bin().join("gh"), GH);
    }
    archive(&rig, "9.9.9");
    rig.write_checksum();
    rig
}

fn install(rig: &Rig, gh: Gh, attested: &str, extra_env: &[(&str, &str)]) -> Output {
    install_with(rig, gh, attested, &[], extra_env)
}

fn install_with(
    rig: &Rig,
    gh: Gh,
    attested: &str,
    args: &[&str],
    extra_env: &[(&str, &str)],
) -> Output {
    run_installer(rig, &script("install.sh"), (gh, attested), args, extra_env)
}

/// Runs the installer at `installer` (the copy in git, or one a release
/// stamped) against the rig.
fn run_installer(
    rig: &Rig,
    installer: &Path,
    (gh, attested): (Gh, &str),
    args: &[&str],
    extra_env: &[(&str, &str)],
) -> Output {
    let mut path = vec![rig.bin()];
    path.extend(path_without_gh(rig.dir.path()));
    let mut cmd = Command::new("/bin/sh");
    // `--no-init --no-modify-path`: the script asks nothing, even when the
    // test runs at a terminal.
    cmd.arg(installer)
        .args(["--no-init", "--no-modify-path"])
        .args(args)
        .env_clear()
        .env("PATH", std::env::join_paths(path).unwrap())
        .env("HOME", rig.dir.path().join("home"))
        .env("SHELL", "/bin/sh")
        .env("TMPDIR", rig.dir.path())
        .env("CARGO_HOME", rig.cargo_home())
        .env("FAKE_RELEASE", rig.release())
        .env("FAKE_ARCHIVE", rig.archive)
        .env("FAKE_FETCH_LOG", rig.fetch_log())
        .env("FAKE_GH_LOG", rig.gh_log())
        .env("FAKE_GH_ATTESTED", attested)
        .env("FAKE_GH_AUTH", gh.auth_status())
        .envs(extra_env.iter().copied())
        .stdin(Stdio::null());
    cmd.output().unwrap()
}

#[test]
fn attestation_verifies_then_installs() {
    let rig = rig(Gh::SignedIn);
    let attested = sha256_hex(&rig.served());
    let out = install(&rig, Gh::SignedIn, &attested, &[]);
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}{}", text(&out.stderr));
    assert!(stdout.contains("Checked: SHA-256"), "{stdout}");
    assert!(
        stdout.contains(&format!("Checked: build attestation, signed by {SIGNER}")),
        "{stdout}"
    );
    rig.assert_verified_as_release();
    let installed = rig.cargo_home().join("bin/openmoat");
    assert!(installed.is_file() && rig.cargo_home().join("bin/moat").is_file());
    assert!(stdout.contains("Installed: openmoat 9.9.9"), "{stdout}");
}

#[test]
fn failed_attestation_installs_nothing() {
    let rig = rig(Gh::SignedIn);
    let out = install(&rig, Gh::SignedIn, &"0".repeat(64), &[]);
    let stderr = text(&out.stderr);
    assert!(!out.status.success());
    assert!(
        stderr.contains("has no valid build attestation")
            && stderr.contains("nothing was installed"),
        "{stderr}"
    );
    // gh's own reason is shown.
    assert!(
        stderr.contains("Error: no attestation for sha256:"),
        "{stderr}"
    );
    rig.assert_verified_as_release();
    rig.assert_nothing_installed();
}

/// A release whose archive and `.sha256` were both replaced: the checksum
/// matches, and only the attestation, bound to the archive the release
/// workflow built, catches it.
#[test]
fn replaced_archive_with_matching_checksum_is_caught_by_the_attestation() {
    let rig = rig(Gh::SignedIn);
    let attested = sha256_hex(&rig.served());
    archive(&rig, "6.6.6");
    rig.write_checksum();
    assert_ne!(sha256_hex(&rig.served()), attested);
    let out = install(&rig, Gh::SignedIn, &attested, &[]);
    let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
    assert!(!out.status.success(), "{stdout}");
    assert!(
        stdout.contains("Checked: SHA-256"),
        "the checksum passes: {stdout}"
    );
    assert!(
        stderr.contains("has no valid build attestation"),
        "{stderr}"
    );
    rig.assert_nothing_installed();
}

#[test]
fn without_gh_only_the_checksum_is_checked_and_says_so() {
    let rig = rig(Gh::Missing);
    let out = install(&rig, Gh::Missing, "", &[]);
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}{}", text(&out.stderr));
    assert!(stdout.contains("Checked: SHA-256"), "{stdout}");
    assert!(
        stdout.contains(
            "Not checked: the build attestation, because the GitHub CLI (gh) is not installed."
        ),
        "{stdout}"
    );
    assert!(stdout.contains("Only the SHA-256 was checked"), "{stdout}");
    // The by-hand check names the same signer the script requires.
    assert!(
        stdout.contains("gh attestation verify openmoat-"),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!(
            "--repo {REPO} --signer-workflow {SIGNER} --deny-self-hosted-runners"
        )),
        "{stdout}"
    );
    assert!(rig.cargo_home().join("bin/openmoat").is_file());
    assert_eq!(Rig::log(&rig.gh_log()), "");
}

#[test]
fn signed_out_gh_is_treated_as_missing() {
    let rig = rig(Gh::SignedOut);
    let out = install(&rig, Gh::SignedOut, "", &[]);
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}{}", text(&out.stderr));
    assert!(
        stdout.contains("because gh is not signed in to github.com"),
        "{stdout}"
    );
    assert!(!Rig::log(&rig.gh_log()).contains("attestation verify /"));
}

#[test]
fn strict_mode_without_gh_downloads_and_installs_nothing() {
    for (env, flag) in [
        (&[("OPENMOAT_REQUIRE_ATTESTATION", "1")][..], false),
        (&[][..], true),
    ] {
        let rig = rig(Gh::Missing);
        let args: &[&str] = if flag {
            &["--require-attestation"]
        } else {
            &[]
        };
        let out = install_with(&rig, Gh::Missing, "", args, env);
        let stderr = text(&out.stderr);
        assert!(!out.status.success(), "flag={flag}: {}", text(&out.stdout));
        assert!(
            stderr.contains("the build attestation is required")
                && stderr.contains("the GitHub CLI (gh) is not installed")
                && stderr.contains("nothing was downloaded or installed"),
            "flag={flag}: {stderr}"
        );
        assert_eq!(Rig::log(&rig.fetch_log()), "", "downloaded anyway");
        rig.assert_nothing_installed();
    }
}

/// `scripts/stamp-installers.sh TAG OUT`, as the release job runs it.
fn stamp(tag: &str, out: &Path) -> Output {
    Command::new("/bin/sh")
        .arg(script("stamp-installers.sh"))
        .arg(tag)
        .arg(out)
        .output()
        .unwrap()
}

#[test]
fn the_copy_in_git_installs_the_latest_release() {
    let rig = rig(Gh::Missing);
    let out = install(&rig, Gh::Missing, "", &[]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let fetched = Rig::log(&rig.fetch_log());
    assert!(
        fetched.contains("/releases/latest/download/openmoat-"),
        "{fetched}"
    );
}

#[test]
fn a_release_copy_installs_its_own_release_unless_told_otherwise() {
    let rig = rig(Gh::Missing);
    let stamped = rig.dir.path().join("stamped");
    fs::create_dir_all(&stamped).unwrap();
    let out = stamp("v1.2.3", &stamped);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let installer = stamped.join("install.sh");

    let out = run_installer(&rig, &installer, (Gh::Missing, ""), &[], &[]);
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}{}", text(&out.stderr));
    assert!(stdout.contains("Installing OpenMoat 1.2.3"), "{stdout}");
    let fetched = Rig::log(&rig.fetch_log());
    assert!(
        fetched.contains("/releases/download/v1.2.3/openmoat-") && !fetched.contains("/latest/"),
        "{fetched}"
    );
    // The by-hand attestation check names the same release.
    assert!(stdout.contains("gh release download v1.2.3 "), "{stdout}");

    // OPENMOAT_VERSION still names another release.
    fs::remove_file(rig.fetch_log()).unwrap();
    let out = run_installer(
        &rig,
        &installer,
        (Gh::Missing, ""),
        &[],
        &[("OPENMOAT_VERSION", "v1.0.0")],
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
    let fetched = Rig::log(&rig.fetch_log());
    assert!(fetched.contains("/releases/download/v1.0.0/"), "{fetched}");
}

#[test]
fn the_stamped_installers_come_with_checksums_sha256sum_reads() {
    let dir = tempfile::tempdir().unwrap();
    let out = stamp("0.33.0-rc.1", dir.path());
    assert!(out.status.success(), "{}", text(&out.stderr));
    let sums = fs::read_to_string(dir.path().join("SHA256SUMS")).unwrap();
    let want = format!(
        "{}  install.sh\n{}  install.ps1\n",
        sha256_hex(&dir.path().join("install.sh")),
        sha256_hex(&dir.path().join("install.ps1"))
    );
    assert_eq!(sums, want);
    let sh = fs::read_to_string(dir.path().join("install.sh")).unwrap();
    assert!(
        sh.lines().any(|l| l == "builtin_version=0.33.0-rc.1"),
        "{sh}"
    );
    assert!(!sh.lines().any(|l| l == "builtin_version=latest"));
    let ps1 = fs::read_to_string(dir.path().join("install.ps1")).unwrap();
    assert!(
        ps1.lines().any(|l| l == "$BuiltinVersion = '0.33.0-rc.1'"),
        "{ps1}"
    );
    // Only the marker line changed: the rest is the copy in git, byte for byte.
    let git = fs::read_to_string(script("install.sh")).unwrap();
    assert_eq!(
        sh.replace("builtin_version=0.33.0-rc.1", "builtin_version=latest"),
        git
    );
}

#[test]
fn a_tag_that_is_not_a_release_version_stamps_nothing() {
    for tag in ["latest", "v1", "1.2.3;rm", "-1.2.3", "1.2.3-", ""] {
        let dir = tempfile::tempdir().unwrap();
        let out = stamp(tag, dir.path());
        assert!(!out.status.success(), "{tag}");
        assert!(
            text(&out.stderr).contains("not a release version"),
            "{tag}: {}",
            text(&out.stderr)
        );
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0, "{tag}");
    }
}

#[test]
fn an_installer_without_its_marker_line_stamps_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let scripts = dir.path().join("scripts");
    let out = dir.path().join("out");
    fs::create_dir_all(&scripts).unwrap();
    fs::create_dir_all(&out).unwrap();
    fs::copy(
        script("stamp-installers.sh"),
        scripts.join("stamp-installers.sh"),
    )
    .unwrap();
    let git = fs::read_to_string(script("install.sh")).unwrap();
    fs::write(
        scripts.join("install.sh"),
        git.replace("builtin_version=latest", "builtin_version=9.9.9"),
    )
    .unwrap();
    fs::copy(script("install.ps1"), scripts.join("install.ps1")).unwrap();
    let run = Command::new("/bin/sh")
        .arg(scripts.join("stamp-installers.sh"))
        .args(["v1.2.3"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(!run.status.success());
    assert!(
        text(&run.stderr).contains("must hold the line `builtin_version=latest` exactly once"),
        "{}",
        text(&run.stderr)
    );
    assert_eq!(fs::read_dir(&out).unwrap().count(), 0);
}

#[test]
fn strict_mode_with_gh_installs_after_the_attestation() {
    let rig = rig(Gh::SignedIn);
    let attested = sha256_hex(&rig.served());
    let out = install(
        &rig,
        Gh::SignedIn,
        &attested,
        &[("OPENMOAT_REQUIRE_ATTESTATION", "1")],
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
    rig.assert_verified_as_release();
    assert!(rig.cargo_home().join("bin/openmoat").is_file());
}
