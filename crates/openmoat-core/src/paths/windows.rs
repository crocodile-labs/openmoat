//! The other spellings Windows and the shells on it open a file by, as the one
//! canonical form (`C:/Users/me/x`) the policy's rules are matched in. Text
//! only: a name only the file system can resolve (an 8.3 short name) is the
//! caller's resolver's.

/// Where Git Bash, Cygwin and WSL mount the drives: `/c/Users` is `C:/Users`.
const DRIVE_MOUNTS: [&str; 4] = ["/cygdrive/", "/proc/cygdrive/", "/mnt/", "/"];

/// Prefixes that hand the rest to Windows unparsed: `\\?\C:\x`, `\\.\C:\x`.
const DEVICE_PREFIXES: [&str; 3] = ["//?/", "//./", "/??/"];

/// Device names under `//./` that are no file of a disk.
const NOT_FILES: [&str; 2] = ["pipe", "nul"];

/// `path` (absolute, with `/`) in canonical form: a mounted drive, a device
/// path and this machine's administrative share as the drive they name, and
/// each component without the trailing dots and spaces Windows drops and
/// without an NTFS stream type (`::$DATA`).
pub(super) fn canonical(path: &str) -> String {
    let path = on_a_drive(path);
    let kept: Vec<&str> = path.split('/').map(component).collect();
    kept.join("/")
}

/// `path` with the drive it names at its start.
fn on_a_drive(path: &str) -> String {
    let device = DEVICE_PREFIXES.iter().find_map(|p| path.strip_prefix(p));
    // `\\?\UNC\host\share` is `\\host\share`
    let share = device
        .and_then(|rest| rest.split_once('/'))
        .filter(|(first, _)| first.eq_ignore_ascii_case("unc"))
        .map(|(_, share)| format!("//{share}"));
    let path = share.as_deref().unwrap_or(path);
    if let Some((host, drive, rest)) = admin_share(path)
        && is_drive_letter(drive)
        && crate::host::is_loopback(host)
    {
        return on(drive, rest);
    }
    // `\\?\C:\x`, and `/C:/x`, the path of `file:///C:/x`
    if let Some((drive, rest)) = device
        .or_else(|| path.strip_prefix('/'))
        .and_then(|rest| rest.split_once(':'))
        && is_drive_letter(drive)
    {
        return on(drive, rest.trim_start_matches('/'));
    }
    // `/c` alone stays: it is `cmd`'s switch in `cmd /c dir`
    DRIVE_MOUNTS
        .iter()
        .filter_map(|mount| path.strip_prefix(mount)?.split_once('/'))
        .find(|(drive, _)| is_drive_letter(drive))
        .map_or_else(|| path.to_owned(), |(drive, rest)| on(drive, rest))
}

fn on(drive: &str, rest: &str) -> String {
    format!("{}:/{rest}", drive.to_ascii_uppercase())
}

fn is_drive_letter(text: &str) -> bool {
    matches!(text.as_bytes(), [letter] if letter.is_ascii_alphabetic())
}

/// The host, the share without its `$` and the rest of a path on another
/// machine's (or this one's) administrative share: `//host/C$/x`.
fn admin_share(path: &str) -> Option<(&str, &str, &str)> {
    let (host, rest) = path.strip_prefix("//")?.split_once('/')?;
    let (share, rest) = rest.split_once('/').unwrap_or((rest, ""));
    let share = share.strip_suffix('$')?;
    (is_drive_letter(share) || share.eq_ignore_ascii_case("admin")).then_some((host, share, rest))
}

/// One component as Windows opens it.
fn component(name: &str) -> &str {
    // `x::$DATA`, `.ssh:$I30:$INDEX_ALLOCATION`: the file or folder itself
    let name = match name.split_once(':') {
        Some((file, stream)) if !file.is_empty() && stream.contains('$') => file,
        _ => name,
    };
    let unspaced = name.trim_end_matches(' ');
    if matches!(unspaced, "." | "..") {
        return unspaced;
    }
    match name.trim_end_matches(['.', ' ']) {
        "" => name,
        trimmed => trimmed,
    }
}

/// Whether a `home` or working directory on a drive makes the call's paths
/// Windows paths.
pub(crate) fn applies(home: &str, cwd: Option<&str>) -> bool {
    super::drive_prefix(home).is_some() || cwd.is_some_and(|d| super::drive_prefix(d).is_some())
}

/// Whether the canonical `path` may be another name of a file on this machine
/// that its text does not place: a device or volume path (`//?/Volume{…}/x`,
/// `//?/GLOBALROOT/…`), or an administrative share of a host that may be this
/// one (`//name/C$/x`).
pub(crate) fn may_be_an_alias(path: &str) -> bool {
    let device = path
        .strip_prefix("//?/")
        .or_else(|| path.strip_prefix("//./"))
        .is_some_and(|rest| {
            let first = rest.split('/').next().unwrap_or(rest);
            !NOT_FILES.iter().any(|n| first.eq_ignore_ascii_case(n))
        });
    device || admin_share(path).is_some()
}

#[cfg(test)]
mod tests {
    use super::super::{normalise, resolve, traversal};
    use super::may_be_an_alias;

    const HOME: &str = "C:/Users/me";
    const CWD: &str = "C:/Users/me/app";

    #[test]
    fn a_windows_spelling_of_a_file_is_its_canonical_path() {
        for spelled in [
            "/c/Users/me/.ssh/id_rsa",
            "/C/Users/me/.ssh/id_rsa",
            "/cygdrive/c/Users/me/.ssh/id_rsa",
            "/proc/cygdrive/c/Users/me/.ssh/id_rsa",
            "/mnt/c/Users/me/.ssh/id_rsa",
            "/C:/Users/me/.ssh/id_rsa",
            r"\\?\C:\Users\me\.ssh\id_rsa",
            r"\\.\C:\Users\me\.ssh\id_rsa",
            r"\??\C:\Users\me\.ssh\id_rsa",
            r"\\localhost\C$\Users\me\.ssh\id_rsa",
            r"\\127.0.0.1\c$\Users\me\.ssh\id_rsa",
            r"\\?\UNC\localhost\C$\Users\me\.ssh\id_rsa",
            r"C:\Users\me\.ssh\id_rsa::$DATA",
            r"C:\Users\me\.ssh::$INDEX_ALLOCATION\id_rsa",
            r"C:\Users\me\.ssh.\id_rsa. .",
            r"C:\Users\me\app\.. \.ssh\id_rsa",
            "~/.ssh/id_rsa ",
        ] {
            let path = normalise(spelled, HOME, None, CWD);
            assert_eq!(path, "C:/Users/me/.ssh/id_rsa", "{spelled}");
            assert!(!may_be_an_alias(&path), "{spelled}");
        }
        assert_eq!(
            traversal("/c/Users/me/app/../x", HOME, None, Some(CWD)).as_deref(),
            Some("C:/Users/me/app/../x")
        );
    }

    #[test]
    fn an_ordinary_path_keeps_its_name() {
        for (raw, path) in [
            ("src/main.rs", "C:/Users/me/app/src/main.rs"),
            ("a/.../b", "C:/Users/me/app/a/.../b"),
            ("HEAD:.env", "C:/Users/me/app/HEAD:.env"),
            ("/c", "/c"),
            ("/tmp/x", "/tmp/x"),
            ("/usr/bin/env", "/usr/bin/env"),
            (r"\\server\share\x", "//server/share/x"),
            (r"\\wsl$\Ubuntu\home", "//wsl$/Ubuntu/home"),
            (r"\\.\pipe\docker_engine", "//./pipe/docker_engine"),
        ] {
            assert_eq!(normalise(raw, HOME, None, CWD), path, "{raw}");
            assert!(!may_be_an_alias(path), "{raw}");
        }
    }

    #[test]
    fn a_spelling_the_text_cannot_place_is_told() {
        for raw in [
            r"\\desktop-1\C$\Users\me\.ssh\id_rsa",
            r"\\desktop-1\ADMIN$\win.ini",
            r"\\?\GLOBALROOT\Device\HarddiskVolume3\Users\me\.ssh\id_rsa",
            r"\\?\Volume{b75e2c83-0000-0000-0000-602f00000000}\Users\me\x",
        ] {
            assert!(may_be_an_alias(&normalise(raw, HOME, None, CWD)), "{raw}");
        }
    }

    /// Outside Windows each of them is the path it is written as.
    #[test]
    fn a_posix_path_keeps_its_meaning() {
        for path in ["/c/Users/me/x", "/mnt/c/x", "/p/x.", "/p/x::$DATA", "/p/x "] {
            assert_eq!(
                resolve(path, "/home/me", None, Some("/p")).as_deref(),
                Some(path)
            );
        }
    }
}
