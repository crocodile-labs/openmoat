//! Options that make an allowed command do more than its name says: a search
//! that asks for ignored and hidden files, an option that loads other code or
//! sends results off this machine, a `.env` handed to a program. Each is an
//! atom of its own (`@hidden-reads <program>`,
//! `@tool-option <program> <option>`, `@env-file <program> <file>`), which the
//! default policy holds for review whatever allows the command.

use super::path_options::subject;
use super::tables::SEARCHERS;
use super::{ClassifyError, Sink, git, glued};
use crate::action::AtomicAction;
use crate::paths::{is_absolute, looks_like_path};
use crate::pattern::GlobPattern;

/// When an option is one to hold.
enum When {
    Always,
    /// Its value is a file, not the name of an installed module.
    Path,
    /// Its value is a file outside the folder the tool runs in: the project's
    /// own is as much its code as the tests it runs.
    Outside,
    /// Its value is configuration written on the command line.
    Inline,
    /// Its value holds this word.
    Holds(&'static str),
}

/// Options of tools the default policy allows that run code the line names or
/// publish what the tool prints; programs and options are separated by spaces.
const OPTIONS: &[(&str, &str, When)] = &[
    (
        "npm pnpm yarn",
        "--node-options --script-shell",
        When::Always,
    ),
    ("jest", "--config -c", When::Inline),
    (
        "jest",
        "--globalSetup --globalTeardown --setupFiles --setupFilesAfterEnv --runner \
         --testRunner --resolver --transform --testEnvironment --reporters",
        When::Path,
    ),
    ("mocha", "--require -r --import", When::Outside),
    ("mocha", "--reporter -R --loader", When::Path),
    (
        "vitest",
        "--globalSetup --environment --reporter",
        When::Path,
    ),
    ("go", "-ldflags --ldflags", When::Holds("-extld")),
    ("prettier", "--plugin", When::Path),
    ("eslint", "--rulesdir", When::Always),
    ("eslint", "--format -f --parser", When::Path),
    ("mypy", "--install-types", When::Always),
    ("rg", "--hostname-bin", When::Always),
    ("pytest py.test", "--pastebin", When::Always),
    ("gradle gradlew", "--scan", When::Always),
];

/// Git subcommands that print the contents of the files a pathspec matches.
const GIT_PRINTERS: &[&str] = &["grep", "log", "show", "diff"];
/// Options of [`GIT_PRINTERS`] whose value is the next word and is text, no
/// pathspec.
const GIT_TEXT_OPTIONS: &[&str] = &["-e", "-S", "-G", "--grep", "--author", "--committer"];

/// Push the atoms of what `argv` asks for beyond its command.
pub(super) fn note(argv: &[String], program: &str, sink: &mut Sink) -> Result<(), ClassifyError> {
    if reads_hidden(argv, program) {
        push(sink, &["@hidden-reads", program])?;
    }
    if let Some(file) = argv.iter().find_map(|w| glued::project_env_file(w)) {
        push(sink, &["@env-file", program, file])?;
    }
    let (tool, start) = subject(argv, program);
    let options = argv.iter().enumerate().skip(start);
    for (i, word) in options.take_while(|(_, w)| *w != "--") {
        let (option, value) = match word.split_once('=') {
            Some((option, value)) => (option, value),
            None => (word.as_str(), argv.get(i + 1).map_or("", String::as_str)),
        };
        let named = |list: &str, name: &str| list.split_whitespace().any(|n| n == name);
        let held = OPTIONS.iter().any(|(tools, options, when)| {
            named(tools, tool)
                && named(options, option)
                && match when {
                    When::Always => true,
                    When::Path => looks_like_path(value),
                    When::Outside => {
                        is_absolute(value) || value.starts_with(['~', '$']) || value.contains("..")
                    }
                    When::Inline => value.trim_start().starts_with('{'),
                    When::Holds(text) => value.contains(text),
                }
        });
        if held {
            push(sink, &["@tool-option", tool, option])?;
        }
    }
    Ok(())
}

fn push(sink: &mut Sink, words: &[&str]) -> Result<(), ClassifyError> {
    sink.push(AtomicAction::Shell {
        argv: words.iter().map(|w| (*w).to_owned()).collect(),
    })
}

/// Whether the command prints files it does not name, a `.env` among them: a
/// search past both the ignore files and the hidden-file default (`rg -uu`,
/// `rg --no-ignore --hidden`), one whose filter may match `.env` (`-g '.e*'`),
/// or a git command that does ([`git_reads_hidden`]).
fn reads_hidden(argv: &[String], program: &str) -> bool {
    if program == "git" {
        return git_reads_hidden(&git::parse(argv).subcommand);
    }
    // `rg --files` prints names, no contents
    let mut options = argv.iter().take_while(|w| *w != "--");
    if !SEARCHERS.contains(&program) || (program == "rg" && options.any(|w| w == "--files")) {
        return false;
    }
    let filters: Vec<&str> = (1..argv.len())
        .filter_map(|i| glued::name_filter(argv, i))
        .filter(|glob| !glob.starts_with('!'))
        .collect();
    let mut others = (1..argv.len()).filter_map(|i| glued::rg_filter(argv, i, program));
    let asks = filters.iter().any(|glob| may_name_env(glob)) || others.any(may_name_env);
    let narrowed = !filters.is_empty() && filters.iter().all(|glob| names_files(glob));
    asks || (program == "rg" && !narrowed && unrestricted(argv))
}

/// Whether git prints files the line does not name: `cat-file --batch` takes
/// the names on its stdin, and a pathspec git expands itself (`git grep KEY --
/// '.e*'`) may match `.env`.
fn git_reads_hidden(sub: &[String]) -> bool {
    let Some(name) = sub.get(1) else {
        return false;
    };
    if name == "cat-file" {
        return sub[2..].iter().any(|a| {
            a.starts_with("--batch")
                && !a.starts_with("--batch-check")
                && a != "--batch-all-objects"
        });
    }
    // the first word of `git grep` is what it searches for, unless `-e` gives that
    let text = usize::from(name == "grep" && !sub.iter().any(|a| a.starts_with("-e")));
    GIT_PRINTERS.contains(&name.as_str())
        && (2..sub.len())
            .filter(|&i| !sub[i].starts_with('-'))
            .filter(|&i| !GIT_TEXT_OPTIONS.contains(&sub[i - 1].as_str()))
            .skip(text)
            .any(|i| pathspec_glob(&sub[i]).is_some_and(may_name_env))
}

/// The glob of a pathspec, without the magic before it (`:(icase).e*`); none
/// when that leaves names out (`:(exclude).e*`).
fn pathspec_glob(word: &str) -> Option<&str> {
    match word.strip_prefix(":(").and_then(|w| w.split_once(')')) {
        Some((magic, glob)) => (!magic.split(',').any(|m| m == "exclude")).then_some(glob),
        None => Some(word.strip_prefix(":/").unwrap_or(word)),
    }
}

/// Whether the file filter `glob` says more of a name than `*`.
fn names_files(glob: &str) -> bool {
    let name = glob.rsplit('/').next().unwrap_or(glob);
    name.chars().any(|c| c != '*')
}

/// Whether the file filter `glob` matches `.env`, in any letter case, as a
/// whole or in one of its alternatives (`{src/a,.e*}`). One of only `*` keeps
/// the search as wide as it was, and one that leaves names out (`!.e*`) asks
/// for none.
#[must_use]
pub fn may_name_env(glob: &str) -> bool {
    let matches = |glob: &str| {
        let name = glob.rsplit('/').next().unwrap_or(glob);
        names_files(glob) && GlobPattern::compile(name, true).is_ok_and(|p| p.is_match(".env"))
    };
    !glob.starts_with('!') && (matches(glob) || glob.split(['{', '}', ',']).any(matches))
}

/// Whether `rg` is told to search ignored files and hidden ones, and no file
/// type (`-t js`) narrows it.
fn unrestricted(argv: &[String]) -> bool {
    let (mut unrestricted, mut ignored, mut hidden, mut typed) = (0, false, false, false);
    let mut words = argv[1..].iter().take_while(|w| *w != "--");
    while let Some(word) = words.next() {
        match word.as_str() {
            "--unrestricted" => unrestricted += 1,
            "--no-ignore" | "--no-ignore-vcs" => ignored = true,
            "--hidden" => hidden = true,
            long if long.starts_with("--") => typed |= long.starts_with("--type="),
            short => {
                let cluster = short.strip_prefix('-').unwrap_or_default();
                for (at, letter) in cluster.char_indices() {
                    match letter {
                        'u' => unrestricted += 1,
                        '.' => hidden = true,
                        _ => {}
                    }
                    if glued::RG_VALUED.contains(letter) {
                        typed |= letter == 't';
                        if at + 1 == cluster.len() {
                            words.next();
                        }
                        break;
                    }
                }
            }
        }
    }
    let past_ignores = ignored || unrestricted >= 1;
    let past_hidden = hidden || unrestricted >= 2;
    past_ignores && past_hidden && !typed
}

#[cfg(test)]
mod tests {
    use super::{reads_hidden, unrestricted};

    fn argv(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn searches_past_ignore_files_and_hidden_ones() {
        for line in [
            "rg -uu x",
            "rg -nuuu x",
            "rg -u -u x",
            "rg --no-ignore --hidden x",
            "rg -.n --no-ignore-vcs x",
            "rg -u --hidden x",
        ] {
            assert!(unrestricted(&argv(line)), "{line}");
        }
        for line in [
            "rg x",
            "rg -u x",
            "rg --hidden x",
            "rg --no-ignore x",
            "rg -uu -t js x",
            "rg -uu --type=js x",
            "rg -e uu x",
            "rg -euu x",
            "rg -- -uu",
        ] {
            assert!(!unrestricted(&argv(line)), "{line}");
        }
    }

    #[test]
    fn filters_and_batches_that_may_name_a_secret() {
        for line in [
            "rg -g .e* x",
            "rg --glob=**/.en? x",
            "rg -g {.e*,*.ts} x",
            "rg -uu -g * x",
            "rg -uu -g *.ts -g **/* x",
            "grep -r --include=.* x .",
            "rg -g.e* x",
            "rg -ng .e* x",
            "rg -ng.e* x",
            "rg --iglob .E* x",
            "rg -g {src/a,.e*} x",
            "rg --type-add x:.e* -tx y",
            "git grep x -- .e*",
            "git grep x *.env",
            "git grep -e x :(glob)**/.e*",
            "git grep x -- :(top,icase).E*",
            "git grep x -- :/.e*",
            "git -C d log -p -- .e*",
            "git show HEAD .en?",
            "git diff a b -- .e*",
            "git cat-file --batch",
            "git -C d cat-file --batch=%(objectname)",
            "git cat-file --batch-command",
        ] {
            let argv = argv(line);
            assert!(reads_hidden(&argv, &argv[0]), "{line}");
        }
        for line in [
            "rg -g *.ts x",
            "rg -uu -g *.ts x",
            "rg -g .eslintrc* x",
            "rg -g .github/** x",
            "rg -g !.e* x",
            "rg -g * x",
            "rg -uu --files",
            "cat -uu x",
            "rg -g.eslintrc* x",
            "rg -g!.e* x",
            "rg -ng *.ts x",
            "rg -e -g x",
            "rg --type-add web:*.{html,css} -tweb x",
            "git grep .*",
            "git grep -n .*nv",
            "git grep x -- *.rs",
            "git grep x -- :!.e*",
            "git grep x -- :(exclude,icase).e*",
            "git log --author .* -- src",
            "git log -S .*",
            "git log -p",
            "git show HEAD",
            "git diff a b -- *.ts",
            "git add .e*",
            "git cat-file --batch-check",
            "git cat-file -p HEAD",
        ] {
            let argv = argv(line);
            assert!(!reads_hidden(&argv, &argv[0]), "{line}");
        }
    }
}
