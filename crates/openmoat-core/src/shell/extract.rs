//! Where an archive tool extracts to: `tar -x` (and `gtar`, `bsdtar`) writes
//! into each `-C DIR` / `--directory DIR`, or into the working directory without
//! one; `unzip` writes into `-d DIR`, or the working directory. The folder is
//! the `fs.write`: the names inside the archive are not on the command line, so
//! a deny on the folder (`kernel-self` on `~/.claude`) or on paths inside it
//! (the folder rule, ADR-038) decides. `ditto SRC DST` is a copy (`copy.rs`).
//! The archive and a `-C` folder stay reads as well (`operands.rs`). An archive
//! `tar -c`, `-r` or `-u` makes or adds to is written ([`tar_archive`]).

use super::tables::{CONTAINER_RUNNERS, STREAM_SINKS};
use crate::paths;

const TARS: &[&str] = &["tar", "gtar", "bsdtar"];

/// `unzip` options that list, test or print an archive instead of extracting it.
const UNZIP_NO_EXTRACT: &[char] = &['l', 't', 'v', 'p', 'c', 'z', 'Z'];

/// The folders `program` extracts into, `.` for the working directory; empty
/// when it does not extract.
pub(super) fn destinations(argv: &[String], program: &str) -> Vec<String> {
    if TARS.contains(&program) {
        let archive = tar_archive(argv).filter(|file| *file != "-");
        tar(argv)
            .into_iter()
            .chain(archive.map(str::to_owned))
            .collect()
    } else if program == "unzip" {
        unzip(argv)
    } else {
        output(argv, program)
            .map(str::to_owned)
            .into_iter()
            .collect()
    }
}

/// The file a recorder, an archiver or a container copy writes by its place
/// on the line: `script [-q] FILE`, `zip [-r] FILE src`, `docker cp ctr:/x FILE`.
fn output<'a>(argv: &'a [String], program: &str) -> Option<&'a str> {
    let file = match program {
        "script" | "zip" => argv[1..].iter().find(|a| !a.starts_with('-'))?,
        _ if CONTAINER_RUNNERS.contains(&program) && argv.get(1)? == "cp" => argv
            .last()
            .filter(|dest| argv.len() > 3 && *dest != "-" && paths::looks_like_path(dest))?,
        _ => return None,
    };
    (!STREAM_SINKS.contains(&file.as_str())).then_some(file)
}

/// Extract mode is `-x`, an `x` in a short-option cluster or in the bundled
/// first word (`tar xzf a.tgz`), `--extract` or a prefix of it, or `--get`. A
/// relative `-C` is taken inside the one before it, as tar does.
fn tar(argv: &[String]) -> Vec<String> {
    let mut extract = false;
    let mut dirs: Vec<String> = Vec::new();
    let mut words = argv.iter().enumerate().skip(1);
    while let Some((i, word)) = words.next() {
        if word == "--" {
            break;
        }
        let bundled = i == 1 && !word.is_empty() && word.chars().all(|c| c.is_ascii_alphabetic());
        if let Some(long) = word.strip_prefix("--") {
            let (name, value) = long
                .split_once('=')
                .map_or((long, None), |(n, v)| (n, Some(v)));
            if name == "get" || (name.len() >= 3 && "extract".starts_with(name)) {
                extract = true;
            } else if (name == "cd" || (name.len() >= 3 && "directory".starts_with(name)))
                && let Some(dir) = value.or_else(|| words.next().map(|(_, w)| w.as_str()))
            {
                push_dir(&mut dirs, dir);
            }
        } else if let Some(cluster) = word.strip_prefix('-').or(bundled.then_some(word.as_str())) {
            if cluster == "C" {
                if let Some((_, dir)) = words.next() {
                    push_dir(&mut dirs, dir);
                }
            } else if let Some(dir) = cluster.strip_prefix('C').filter(|d| !d.is_empty()) {
                push_dir(&mut dirs, dir);
            } else if cluster.contains('x') {
                extract = true;
            }
        }
    }
    match (extract, dirs.is_empty()) {
        (false, _) => Vec::new(),
        (true, true) => vec![".".to_owned()],
        (true, false) => dirs,
    }
}

/// The archive a create, append or update mode of tar writes: `tar czf FILE`,
/// `tar -c -f FILE`, `tar --create --file=FILE`.
fn tar_archive(argv: &[String]) -> Option<&str> {
    let mut writes = false;
    let mut file = None;
    for (i, word) in argv.iter().enumerate().skip(1) {
        let next = argv.get(i + 1).map(String::as_str);
        if let Some(long) = word.strip_prefix("--") {
            if long.is_empty() {
                break;
            }
            writes |= matches!(long, "create" | "append" | "update");
            file = file.or(match long {
                "file" => next,
                _ => long.strip_prefix("file="),
            });
            continue;
        }
        let bundled = i == 1 && word.chars().all(|c| c.is_ascii_alphabetic());
        let Some(cluster) = word.strip_prefix('-').or(bundled.then_some(word)) else {
            continue;
        };
        // the letters after `f` are its value, unless the first word bundles them
        let (letters, attached) = match cluster.split_once('f') {
            Some((letters, rest)) if !rest.is_empty() && !bundled => (letters, Some(rest)),
            Some(_) => {
                file = file.or(next);
                (cluster, None)
            }
            None => (cluster, None),
        };
        file = file.or(attached);
        writes |= !letters.starts_with('C') && letters.contains(['c', 'r', 'u']);
    }
    file.filter(|_| writes)
}

/// Add `dir`, inside the folder before it when relative.
fn push_dir(dirs: &mut Vec<String>, dir: &str) {
    let joined = match dirs.last() {
        Some(prev) if !paths::is_absolute(dir) && !dir.starts_with(['~', '$']) => {
            format!("{}/{dir}", prev.trim_end_matches('/'))
        }
        _ => dir.to_owned(),
    };
    dirs.push(joined);
}

/// `-d DIR`, `-dDIR` or a cluster ending in `d` (`-qd DIR`); without one, the
/// working directory unless an option lists, tests or prints instead.
fn unzip(argv: &[String]) -> Vec<String> {
    let mut dirs = Vec::new();
    let mut no_extract = false;
    let mut words = argv.iter().skip(1);
    while let Some(word) = words.next() {
        let Some(cluster) = word.strip_prefix('-').filter(|c| !c.starts_with('-')) else {
            continue;
        };
        let flags = match cluster.split_once('d') {
            Some((flags, "")) => {
                dirs.extend(words.next().cloned());
                flags
            }
            Some((flags, dir)) => {
                dirs.push(dir.to_owned());
                flags
            }
            None => cluster,
        };
        no_extract |= flags.contains(UNZIP_NO_EXTRACT);
    }
    if dirs.is_empty() && !no_extract {
        dirs.push(".".to_owned());
    }
    dirs
}

#[cfg(test)]
mod tests {
    use super::destinations;

    fn of(cmd: &str) -> Vec<String> {
        let argv: Vec<String> = cmd.split(' ').map(str::to_owned).collect();
        destinations(&argv, &argv[0])
    }

    #[test]
    fn tar_extracts_into_each_folder_it_is_given() {
        for (cmd, dirs) in [
            ("tar xf e.tar -C ~/.claude", &["~/.claude"][..]),
            ("tar -xzf e.tgz -C /p/vendor", &["/p/vendor"]),
            ("tar -x -f e.tar -C/tmp/x", &["/tmp/x"]),
            (
                "tar --extract --file e.tar --directory ~/.moat",
                &["~/.moat"],
            ),
            ("tar --get -f e.tar --directory=~/.codex", &["~/.codex"]),
            ("tar --extr -f e.tar --dir ~/.codex", &["~/.codex"]),
            ("bsdtar -xf e.tar --cd ~/.claude", &["~/.claude"]),
            ("gtar xvf e.tar -C ~ -C .claude", &["~", "~/.claude"]),
            ("tar -xf e.tar -C /a -C /b", &["/a", "/b"]),
            ("tar xf vendor.tar", &["."]),
            ("tar -xf vendor.tar", &["."]),
        ] {
            assert_eq!(of(cmd), dirs, "{cmd}");
        }
    }

    #[test]
    fn tar_in_other_modes_extracts_nothing() {
        for cmd in [
            "tar czf a.tgz -C ~ .codex",
            "tar -cf a.tar src",
            "tar tf vendor.tar",
            "tar -tvf vendor.tar",
            "tar --create -f a.tar --exclude x src",
            "tar -cf a.tar -- -x",
        ] {
            let argv: Vec<String> = cmd.split(' ').map(str::to_owned).collect();
            assert!(super::tar(&argv).is_empty(), "{cmd}");
        }
        assert_eq!(of("cp -x a b"), Vec::<String>::new());
    }

    #[test]
    fn archives_recordings_and_container_copies_are_written() {
        for (cmd, file) in [
            ("tar cf a.tar src", Some("a.tar")),
            ("tar -czf a.tgz src", Some("a.tgz")),
            ("tar -c -v -f a.tar src", Some("a.tar")),
            ("tar -cfa.tar src", Some("a.tar")),
            ("tar --create --file=a.tar src", Some("a.tar")),
            ("tar -rf a.tar src", Some("a.tar")),
            ("tar tf a.tar", None),
            ("tar cf - src", None),
            ("zip -r a.zip src", Some("a.zip")),
            ("script -q log ls", Some("log")),
            ("script -q /dev/null ls", None),
            ("docker cp c:/x ~/x", Some("~/x")),
            ("docker cp ./x app:/x", None),
            ("docker cp c:/x -", None),
        ] {
            assert_eq!(of(cmd).first().map(String::as_str), file, "{cmd}");
        }
    }

    #[test]
    fn unzip_extracts_into_its_folder_or_the_working_directory() {
        for (cmd, dirs) in [
            ("unzip e.zip -d ~/.moat", &["~/.moat"][..]),
            ("unzip -o e.zip -d /p/out", &["/p/out"]),
            ("unzip -qd /p/out e.zip", &["/p/out"]),
            ("unzip -d/p/out e.zip", &["/p/out"]),
            ("unzip a.zip", &["."]),
            ("unzip -o a.zip", &["."]),
            ("unzip -l a.zip", &[]),
            ("unzip -tq a.zip", &[]),
            ("unzip -p a.zip f", &[]),
        ] {
            assert_eq!(of(cmd), dirs, "{cmd}");
        }
    }
}
