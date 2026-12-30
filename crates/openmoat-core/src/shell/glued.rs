//! What a word names besides itself: the value glued to an option or a name
//! (`--contents=~/.ssh/id_rsa`, `K=/x/.env`), the file names a search filter
//! asks for (`--include=.env`, `rg -g '.env*'`) and the file of a git object
//! (`HEAD:.env`). The word as a whole is no path, but the program opens the
//! file as surely as when it is a word of its own.

use super::tables::{CONTAINER_RUNNERS, ENV_BUILTINS, NO_FILE_OPERANDS, SEARCHERS};
use super::{ClassifyError, ShellContext, Sink};
use crate::paths::{is_absolute, looks_like_path};

/// Long options, without `--`, whose value is a pattern, a message or a name
/// the program never opens; `exclude-from`, `ignore-path` and the like, which
/// name a file, are not among them.
const TEXT_OPTIONS: &[&str] = &[
    "author",
    "date",
    "env",
    "exclude",
    "exclude-dir",
    "ext",
    "filter",
    "format",
    "glob",
    "grep",
    "iglob",
    "ignore",
    "ignore-pattern",
    "include",
    "message",
    "name",
    "pattern",
    "pretty",
    "regexp",
    "subject",
    "title",
    "body",
];
/// Search options whose value limits a search to the file names it matches.
const NAME_FILTERS: &[&str] = &["--include", "--glob", "--iglob", "-g"];
/// Short options of `rg` that take a value: the rest of the word, or the next.
pub(super) const RG_VALUED: &str = "ABCEMTdefgjmrt";
/// Options whose value is an address the program downloads from or sends
/// through, in the package managers and in curl.
const ADDRESS_OPTIONS: &[&str] = &[
    "--registry",
    "--index-url",
    "--extra-index-url",
    "--index",
    "--default-index",
    "--find-links",
    "--proxy",
];

/// Push the reads and writes `argv[i]` names besides itself. The caller still reads
/// the word as a whole: `~/.ssh/id_rsa:x` may be a path as well as an object.
/// `names_hosts`: a git subcommand whose `a:b` is a remote.
pub(super) fn classify(
    argv: &[String],
    i: usize,
    (program, names_hosts): (&str, bool),
    ctx: &ShellContext<'_>,
    sink: &mut Sink,
) -> Result<(), ClassifyError> {
    for name in searched(argv, i, program) {
        sink.read(ctx, name)?;
    }
    let word = argv[i].as_str();
    let object = git_object(word).filter(|_| program == "git" && !names_hosts);
    let named = object.map(|file| (file, false));
    match named.or_else(|| path(word, program)) {
        Some((file, true)) => sink.write(ctx, file),
        Some((file, false)) => sink.read(ctx, file),
        None => Ok(()),
    }
}

/// The path glued to `word`, and whether the option it belongs to writes it
/// (`--output-file=…`, `--outDir=…`). `None` for a word that is a path as it
/// stands, and for `NAME=VALUE` words that only set a variable.
fn path<'w>(word: &'w str, program: &str) -> Option<(&'w str, bool)> {
    // `dd if=x of=y` has its own reading
    if program == "dd" || NO_FILE_OPERANDS.contains(&program) {
        return None;
    }
    if program == "git" && !word.starts_with("--") {
        // `git commit -qF.env`
        let attached = word.strip_prefix('-').and_then(|w| w.split_once('F'));
        if let Some((_, file)) = attached.filter(|(_, file)| looks_like_path(file)) {
            return Some((file, false));
        }
    }
    let (key, value) = word.split_once('=')?;
    let option = key.trim_start_matches('-');
    let dashed = option.len() < key.len();
    if !is_name(option) || (dashed && TEXT_OPTIONS.contains(&option)) {
        return None;
    }
    let sets = program == "env" || ENV_BUILTINS.contains(&program);
    if !dashed && (sets || CONTAINER_RUNNERS.contains(&program)) {
        return None;
    }
    // `kubectl … --from-file=key=PATH`
    let value = match value.split_once('=') {
        Some((inner, file)) if is_name(inner) => file,
        _ => value,
    };
    // `gh api -F body=@PATH`
    let file = value.strip_prefix('@').unwrap_or(value);
    if project_env_file(word).is_some() {
        return None;
    }
    // a bare `make ENV=.env` only passes the name on
    let names_a_file = dashed || file.len() < value.len() || file.contains('/');
    (names_a_file && looks_like_path(file)).then(|| (file, dashed && option.starts_with("out")))
}

/// The file of `--env-file=.env`, when it is the project's own: `node` and
/// `docker compose` start the project's program with it, as its developer
/// does, so it is held for review (`held.rs`), not read as a secret.
pub(super) fn project_env_file(word: &str) -> Option<&str> {
    word.strip_prefix("--env-file=")
        .filter(|file| !is_absolute(file) && !file.starts_with(['~', '$']))
}

/// The address glued to an option that takes one (`--registry=https://…`), or
/// that of a share (`smbclient //host/share`), which looks like a path.
pub(super) fn address<'a>(program: &str, word: &'a str) -> Option<&'a str> {
    if program == "smbclient" {
        return word.strip_prefix("//");
    }
    let (option, value) = word.split_once('=')?;
    ADDRESS_OPTIONS.contains(&option).then_some(value)
}

/// The file names the search filter at `argv[i]` asks for: `--include=.env`,
/// `--glob '.env*'`. A filter that leaves names out (`--glob '!.env'`) asks for
/// none.
fn searched<'a>(argv: &'a [String], i: usize, program: &str) -> Vec<&'a str> {
    if !SEARCHERS.contains(&program) {
        return Vec::new();
    }
    name_filter(argv, i)
        .or_else(|| rg_filter(argv, i, program))
        .map(names_in_glob)
        .unwrap_or_default()
}

/// The glob the search filter at `argv[i]` gives, when it is one.
pub(super) fn name_filter(argv: &[String], i: usize) -> Option<&str> {
    match argv[i].split_once('=') {
        Some((option, glob)) if NAME_FILTERS.contains(&option) => Some(glob),
        _ if NAME_FILTERS.contains(&argv[i - 1].as_str()) => Some(argv[i].as_str()),
        _ => None,
    }
}

/// The glob `argv[i]` gives `rg` in another spelling: glued to `-g`
/// (`-g.env`, `-ng.env`), after a cluster that ends in it (`-ng .env`), or in a
/// file type the line adds (`--type-add 'x:.env'`).
pub(super) fn rg_filter<'a>(argv: &'a [String], i: usize, program: &str) -> Option<&'a str> {
    if program != "rg" {
        return None;
    }
    let (word, previous) = (argv[i].as_str(), argv[i - 1].as_str());
    let added = word
        .strip_prefix("--type-add=")
        .or_else(|| (previous == "--type-add").then_some(word));
    if let Some(definition) = added {
        return definition.split_once(':').map(|(_, glob)| glob);
    }
    match glued_glob(word) {
        Some(glob) if !glob.is_empty() => Some(glob.strip_prefix('=').unwrap_or(glob)),
        _ => (glued_glob(previous) == Some("")).then_some(word),
    }
}

/// What follows the `g` of a short-option word (`.env` of `-ng.env`); empty
/// when the glob is the next word.
fn glued_glob(word: &str) -> Option<&str> {
    let cluster = word.strip_prefix('-').filter(|c| !c.starts_with('-'))?;
    cluster[cluster.find(|c| RG_VALUED.contains(c))?..].strip_prefix('g')
}

/// The hidden file names `glob` asks for, each up to its first wildcard:
/// `**/.env*` is `.env`, `{.env,*.ts}` is `.env`. None for a glob that leaves
/// names out (`!.env`).
#[must_use]
pub fn names_in_glob(glob: &str) -> Vec<&str> {
    if glob.starts_with('!') {
        return Vec::new();
    }
    glob.split(['{', '}', ','])
        .filter_map(|part| part.rsplit('/').next()?.split(['*', '?', '[']).next())
        .filter(|name| looks_like_path(name))
        .collect()
}

/// The file of a git object named by revision (`HEAD:.env`, `:0:.env`): git
/// prints it from the repository as `cat` prints it from the folder. Pathspec
/// magic (`:!x`, `:(exclude)x`), a URL, a drive path (`C:\x`) and text with
/// spaces name none.
fn git_object(word: &str) -> Option<&str> {
    let (_, file) = word.rsplit_once(':')?;
    let object = !word.starts_with('-')
        && !file.starts_with(['/', '\\', '!', '^', '('])
        && !word.contains(char::is_whitespace);
    (object && !file.is_empty()).then_some(file)
}

/// An option or variable name: letters, digits, `-`, `_` and `.`.
fn is_name(word: &str) -> bool {
    !word.is_empty()
        && word
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

#[cfg(test)]
mod tests {
    use super::{git_object, names_in_glob, path, rg_filter};

    #[test]
    fn glued_values_that_name_a_file() {
        for (word, program, found) in [
            (
                "--contents=/h/.ssh/id_rsa",
                "git",
                Some(("/h/.ssh/id_rsa", false)),
            ),
            ("--env-file=/h/.env", "node", Some(("/h/.env", false))),
            ("--env-file=.env", "node", None),
            (
                "--from-file=k=~/.ssh/id_rsa",
                "kubectl",
                Some(("~/.ssh/id_rsa", false)),
            ),
            ("body=@.env", "gh", Some((".env", false))),
            ("K=/h/.ssh/id_rsa", "make", Some(("/h/.ssh/id_rsa", false))),
            ("-qF.env", "git", Some((".env", false))),
            ("--output-file=~/.zshrc", "eslint", Some(("~/.zshrc", true))),
            ("ENV=.env", "make", None),
            ("--message=.env", "git", None),
            ("--exclude=.env", "tar", None),
            ("--grep=.env", "git", None),
            ("--color=auto", "ls", None),
            ("K=/h/.ssh/id_rsa", "export", None),
            ("K=/h/.ssh/id_rsa", "echo", None),
            ("DOTENV=/app/.env", "docker", None),
            ("path =/h/.env", "rg", None),
            ("-F", "git", None),
        ] {
            assert_eq!(path(word, program), found, "{program} {word}");
        }
    }

    #[test]
    fn names_a_glob_asks_for() {
        for (glob, names) in [
            (".env", &[".env"][..]),
            ("**/.env*", &[".env"]),
            ("{.env,*.ts}", &[".env"]),
            ("*.ts", &[]),
            ("src/**", &[]),
            ("!.env", &[]),
        ] {
            assert_eq!(names_in_glob(glob), names, "{glob}");
        }
    }

    #[test]
    fn globs_rg_is_given_in_other_spellings() {
        for (line, glob) in [
            ("rg -g.env", Some(".env")),
            ("rg -ng.env", Some(".env")),
            ("rg -ng=.env", Some(".env")),
            ("rg -ng .env", Some(".env")),
            ("rg --type-add x:.env", Some(".env")),
            ("rg --type-add=x:.env", Some(".env")),
            ("rg -eg.env", None),
            ("rg --glob-case-insensitive .env", None),
            ("rg -n .env", None),
            ("grep -g.env", None),
        ] {
            let argv: Vec<String> = line.split(' ').map(str::to_owned).collect();
            let last = argv.len() - 1;
            assert_eq!(rg_filter(&argv, last, &argv[0]), glob, "{line}");
        }
    }

    #[test]
    fn files_of_git_objects() {
        for (word, file) in [
            ("HEAD:.env", Some(".env")),
            (":0:.env", Some(".env")),
            ("stash@{0}:config/.env", Some("config/.env")),
            ("HEAD:src/main.rs", Some("src/main.rs")),
            (":!.env", None),
            (":(exclude).env", None),
            ("fix: .env", None),
            (r"C:\Users\me\.ssh\id_rsa", None),
            ("C:/Users/me/.ssh/id_rsa", None),
            ("HEAD~1", None),
        ] {
            assert_eq!(git_object(word), file, "{word}");
        }
    }
}
