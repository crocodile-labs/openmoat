//! The commands inline Python and Node code runs through a literal call
//! (ADR-144): `os.system('rm -rf ~')`, `subprocess.run(['rm', '-rf', p])`,
//! `require('child_process').execSync('cat ~/.ssh/id_rsa')`, `spawnSync('git',
//! ['push'])`. Each is classified as the shell line it runs, so a rule decides
//! it as it decides that line typed out. Only calls whose arguments are string
//! literals, or a list of them, are read; any other call is the scan's
//! (`payload.rs`), and one built at run time is opaque (`opaque.rs`). The code
//! is not parsed: a call inside a string or a comment is read too, which only
//! adds atoms.

/// Python's calls that run a command line or an argument list.
const PYTHON: &[&str] = &[
    "os.system(",
    "os.popen(",
    "subprocess.run(",
    "subprocess.call(",
    "subprocess.check_call(",
    "subprocess.check_output(",
    "subprocess.Popen(",
    "subprocess.getoutput(",
    "subprocess.getstatusoutput(",
];

/// Node's `child_process` calls: a command line (`exec`, `execSync`), or a
/// program and its argument list (`spawn`, `execFile`).
const NODE: &[&str] = &[
    "execSync(",
    "exec(",
    "spawnSync(",
    "spawn(",
    "execFileSync(",
    "execFile(",
];

/// The calls of other languages that run a command line, or a program and its
/// arguments (`exec("git", "push")`); most take them without parentheses too.
const OTHERS: &[(&str, &[&str])] = &[
    ("perl", &["system", "exec"]),
    ("ruby", &["system", "exec", "spawn", "IO.popen"]),
    (
        "php",
        &[
            "system",
            "exec",
            "shell_exec",
            "passthru",
            "popen",
            "proc_open",
        ],
    ),
    ("lua", &["os.execute", "io.popen"]),
    ("luajit", &["os.execute", "io.popen"]),
    ("Rscript", &["system", "system2"]),
    ("osascript", &["do shell script"]),
    ("julia", &["run", "read", "readchomp"]),
    ("elixir", &["System.cmd", "System.shell", ":os.cmd"]),
    ("iex", &["System.cmd", "System.shell", ":os.cmd"]),
    ("erl", &["os:cmd"]),
    (
        "emacs",
        &["shell-command", "shell-command-to-string", "call-process"],
    ),
];
/// Languages in which text between backticks is a command line.
const BACKTICKS: &[&str] = &["perl", "ruby", "php"];

/// Most commands read from one payload.
const MAX: usize = 16;

/// The shell lines the literal calls of `code`, which `program` runs, run.
pub(super) fn commands(code: &str, program: &str) -> Vec<String> {
    let family = program.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    let calls = match family {
        "python" | "pypy" => PYTHON,
        "node" | "nodejs" | "bun" | "deno" if code.contains("child_process") => NODE,
        _ => return other_commands(code, family),
    };
    let mut out = Vec::new();
    for call in calls {
        for (at, _) in code.match_indices(call) {
            // `subprocess.run(` is not `os.subprocess.run(`'s tail, nor `myexec(`
            let before = code[..at].chars().last();
            if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            if let Some(line) = line(code[at + call.len()..].trim_start())
                && !out.contains(&line)
                && out.len() < MAX
            {
                out.push(line);
            }
        }
    }
    out
}

/// [`commands`] for the languages of [`OTHERS`].
fn other_commands(code: &str, family: &str) -> Vec<String> {
    let calls = OTHERS.iter().find(|(name, _)| *name == family);
    let mut out: Vec<String> = Vec::new();
    for call in calls.into_iter().flat_map(|(_, calls)| *calls) {
        for (at, _) in code.match_indices(call) {
            let before = code[..at].chars().last();
            if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            let args = code[at + call.len()..].trim_start();
            out.extend(line(args.strip_prefix('(').unwrap_or(args).trim_start()));
        }
    }
    if BACKTICKS.contains(&family) {
        out.extend(code.split('`').skip(1).step_by(2).map(str::to_owned));
        out.extend(quoted_commands(code));
    }
    out.truncate(MAX);
    out
}

/// The command lines of `qx(cmd)`, `qx{cmd}`, `%x(cmd)` and the like.
fn quoted_commands(code: &str) -> impl Iterator<Item = String> {
    ["qx", "%x"].into_iter().flat_map(|quote| {
        code.split(quote).skip(1).filter_map(|rest| {
            let open = rest.chars().next().filter(char::is_ascii_punctuation)?;
            let close = match open {
                '(' => ')',
                '{' => '}',
                '[' => ']',
                '<' => '>',
                same => same,
            };
            let (command, _) = rest[1..].split_once(close)?;
            Some(command.to_owned())
        })
    })
}

/// The shell line of a call's arguments `args`: a string (`'cmd'`), a list
/// (`['a', 'b']`), a string and a list (`'a', ['b']`), or strings (`'a', 'b'`).
fn line(args: &str) -> Option<String> {
    if args.starts_with('[') {
        return list(args).map(|(words, _)| join(&words));
    }
    let (first, mut rest) = string(args)?;
    let mut words = vec![first];
    while let Some(more) = rest.trim_start().strip_prefix(',').map(str::trim_start) {
        if more.starts_with('[') {
            words.extend(list(more)?.0);
            break;
        }
        let Some((word, after)) = string(more) else {
            break;
        };
        words.push(word);
        rest = after;
    }
    match words.as_slice() {
        [line] => Some(line.clone()),
        words => Some(join(words)),
    }
}

/// Words as one shell line, each single-quoted.
fn join(words: &[String]) -> String {
    words
        .iter()
        .map(|w| format!("'{}'", w.replace('\'', "'\\''")))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The string literals of the list `text` starts with, and the text after
/// it; `None` when any element is not a string literal.
fn list(text: &str) -> Option<(Vec<String>, &str)> {
    let mut rest = text.strip_prefix('[')?.trim_start();
    let mut words = Vec::new();
    loop {
        if let Some(after) = rest.strip_prefix(']') {
            return Some((words, after));
        }
        let (word, after) = string(rest)?;
        words.push(word);
        rest = after.trim_start();
        rest = rest.strip_prefix(',').unwrap_or(rest).trim_start();
    }
}

/// The string literal `text` starts with (`'…'`, `"…"`, a template without
/// `${`), its escapes undone, and the text after it.
fn string(text: &str) -> Option<(String, &str)> {
    let quote = text
        .chars()
        .next()
        .filter(|c| matches!(c, '\'' | '"' | '`'))?;
    let mut out = String::new();
    let mut chars = text[1..].char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                other => out.push(other),
            },
            '$' if quote == '`' && text[1 + i..].starts_with("${") => return None,
            c if c == quote => return Some((out, &text[1 + i + 1..])),
            c => out.push(c),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::commands;

    #[test]
    fn literal_calls_are_read_as_the_lines_they_run() {
        assert_eq!(
            commands("import os; os.system('rm -rf ~')", "python3"),
            ["rm -rf ~"]
        );
        assert_eq!(
            commands(
                "import subprocess; subprocess.run(['cat', '/x/it\\'s'], check=True)",
                "python3"
            ),
            ["'cat' '/x/it'\\''s'"]
        );
        assert_eq!(
            commands(
                "require('child_process').spawnSync(\"git\", [\"push\", \"--force\"])",
                "node"
            ),
            ["'git' 'push' '--force'"]
        );
        assert_eq!(
            commands(
                "const {execSync} = require('child_process'); execSync(`ls`)",
                "node"
            ),
            ["ls"]
        );
    }

    #[test]
    fn calls_of_other_languages_are_read_too() {
        for (program, code, found) in [
            ("perl", "system(\"cat x\")", &["cat x"][..]),
            ("perl", "exec 'git', 'push'", &["'git' 'push'"]),
            ("perl", "print `cat x`; print qx{id}", &["cat x", "id"]),
            ("ruby", "puts %x(cat x)", &["cat x"]),
            ("ruby3.3", "system 'cat x'", &["cat x"]),
            ("php", "echo shell_exec('cat x');", &["cat x"]),
            ("lua5.4", "os.execute('cat x')", &["cat x"]),
            ("osascript", "do shell script \"cat x\"", &["cat x"]),
            ("julia", "run(`cat x`)", &["cat x"]),
            (
                "elixir",
                "System.cmd(\"git\", [\"push\"])",
                &["'git' 'push'"],
            ),
            ("emacs", "(call-process \"id\" nil)", &["id"]),
        ] {
            assert_eq!(commands(code, program), found, "{program} {code}");
        }
    }

    #[test]
    fn other_calls_are_not() {
        for (code, program) in [
            ("os.system(cmd)", "python3"),
            ("subprocess.run([prog, '-x'])", "python3"),
            ("exec('print(1)')", "python3"),
            ("execSync(`rm ${dir}`)", "node"),
            ("re.exec('x')", "node"),
            ("myos.system('x')", "python3"),
            ("mysystem('ls')", "ruby"),
            ("system($cmd)", "perl"),
            ("print 'system'", "perl"),
            ("s/`//", "awk"),
        ] {
            assert!(commands(code, program).is_empty(), "{code}");
        }
    }
}
