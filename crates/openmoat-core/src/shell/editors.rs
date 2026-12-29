//! Ex commands `vi`, `vim` and `nvim` are given on the command line (`-c CMD`,
//! `--cmd CMD`, `+CMD`): the shell commands they run (`:!cmd`, `:r !cmd`,
//! `:%!cmd`) and the files they open or write (`:r FILE`, `:w FILE`).

use super::{ClassifyError, ShellContext, Sink};
use crate::paths::looks_like_path;

const EX_EDITORS: &[&str] = &["vi", "vim", "nvim", "gvim", "view", "ex"];
/// Options whose value is an Ex command.
const COMMAND_OPTIONS: &[&str] = &["-c", "--cmd"];

/// Whether `program` is an editor that takes Ex commands.
pub(super) fn takes_commands(program: &str) -> bool {
    EX_EDITORS.contains(&program)
}

/// The Ex commands of `argv`.
fn ex_commands<'a>(argv: &'a [String], program: &str) -> Vec<&'a str> {
    if !takes_commands(program) {
        return Vec::new();
    }
    (1..argv.len())
        .filter_map(|i| match argv[i].strip_prefix('+') {
            Some(command) => Some(command),
            None if COMMAND_OPTIONS.contains(&argv[i - 1].as_str()) => Some(argv[i].as_str()),
            None => None,
        })
        .collect()
}

/// The shell commands the Ex commands of `argv` run.
pub(super) fn shell_commands(argv: &[String], program: &str) -> Vec<String> {
    ex_commands(argv, program)
        .into_iter()
        .filter_map(|ex| {
            let (before, command) = ex.split_once('!')?;
            // `q!` and `w! FILE` only force the command they end
            let forced = before.ends_with(|c: char| c.is_ascii_alphabetic());
            (!forced && !command.trim().is_empty()).then(|| command.trim().to_owned())
        })
        .collect()
}

/// Push the files the Ex commands of `argv` name: each is read, and written
/// too, since any command may be followed by one that saves (`e FILE | w`).
pub(super) fn classify(
    argv: &[String],
    program: &str,
    ctx: &ShellContext<'_>,
    sink: &mut Sink,
) -> Result<(), ClassifyError> {
    let words = ex_commands(argv, program)
        .into_iter()
        .flat_map(str::split_whitespace);
    for file in words.filter(|w| looks_like_path(w)) {
        sink.read(ctx, file)?;
        sink.write(ctx, file)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::shell_commands;

    #[test]
    fn shell_commands_of_ex_commands() {
        for (line, found) in [
            (&["vim", "-c", ":!cat x"][..], &["cat x"][..]),
            (&["vim", "-es", "+r !cat x", "+q!"], &["cat x"]),
            (&["nvim", "--cmd", "%!sort", "a"], &["sort"]),
            (&["ex", "-c", "silent !ls"], &["ls"]),
            (&["vim", "-c", "w! out", "-c", "wq!"], &[]),
            (&["vim", "+42", "a.rs"], &[]),
            (&["cat", "-c", "!x"], &[]),
        ] {
            let argv: Vec<String> = line.iter().map(|w| (*w).to_owned()).collect();
            assert_eq!(shell_commands(&argv, line[0]), found, "{line:?}");
        }
    }
}
