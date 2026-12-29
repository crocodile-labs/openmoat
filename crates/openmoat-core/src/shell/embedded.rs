//! Arguments that are a command line the program runs through a shell:
//! `watch 'cmd'`, `git rebase --exec 'cmd'`, `git submodule foreach 'cmd'`,
//! `git bisect run cmd`, `git difftool --extcmd`, `git filter-branch --tree-filter`,
//! `git clone`/`fetch`/`pull`/`ls-remote --upload-pack`, `git push --receive-pack`,
//! `git archive --exec`,
//! `ssh -o ProxyCommand='cmd'` (and `LocalCommand`, `KnownHostsCommand`),
//! `rsync -e 'cmd'`, GNU tar's `--to-command`, `-I`/`--use-compress-program`,
//! `--checkpoint-action=exec=`, `-F`/`--info-script`/`--new-volume-script` and
//! remote-tape `--rsh-command`/`--rmt-command`, `su`/`runuser -c 'cmd'` and
//! `flock FILE -c 'cmd'`; and what `parallel`, `entr`, `hyperfine`, `trap`,
//! `script -c`, `ssh localhost`, an editor's `:!cmd` and a database client's
//! `\! cmd` run.
//! Each one is classified as a command line of its own. A program none of
//! these tables names that is handed a shell with a command string
//! (`mywrap sh -c 'cmd'`, `mywrap run bash -lc 'cmd'`) runs that string too, so
//! it is classified as well ([`unlisted`]); this only adds atoms.

use super::tables::{CONTAINER_RUNNERS, NO_FILE_OPERANDS, SHELLS};
use super::tokens::basename;
use super::{editors, git, invocation};

/// `watch` options that take a value.
const WATCH_VALUES: &[&str] = &["-n", "--interval", "-q", "--equexit"];
/// `git rebase` and `git difftool` options whose value is a command, and the
/// shortest abbreviation git accepts for the long one (`--exe=cmd`).
/// The program a fetch, clone or push runs for the other side of a local
/// remote (`--upload-pack`, `--receive-pack`, `git archive --exec`) is one too:
/// git hands it to a shell.
const GIT_COMMAND_OPTIONS: &[(&str, &str, &str, &str)] = &[
    ("rebase", "-x", "--exec", "--ex"),
    ("difftool", "-x", "--extcmd", "--ex"),
    ("clone", "-u", "--upload-pack", "--u"),
    ("ls-remote", "-u", "--upload-pack", "--u"),
    ("fetch", "", "--upload-pack", "--upl"),
    ("pull", "", "--upload-pack", "--upl"),
    ("push", "", "--receive-pack", "--rece"),
    ("push", "", "--exec", "--e"),
    ("archive", "", "--exec", "--e"),
];
/// `git filter-branch` options whose value is shell code.
const FILTER_BRANCH: &[&str] = &[
    "--env-filter",
    "--tree-filter",
    "--index-filter",
    "--parent-filter",
    "--msg-filter",
    "--commit-filter",
    "--tag-name-filter",
];
/// ssh options (`-o Key=value`) whose value is a local command.
const SSH_COMMAND_KEYS: &[&str] = &["proxycommand", "localcommand", "knownhostscommand"];
const SSH_PROGRAMS: &[&str] = &["ssh", "scp", "sftp", "autossh"];
/// GNU tar options whose value is a program tar starts (through `/bin/sh -c`, but
/// for the remote-tape ones), and the shortest prefix of the long one that no other
/// tar option shares (`--use` is `--use-compress-program`, `--to-c` `--to-command`).
/// bsdtar has `--use-compress-program` too, and none of the others.
const TAR_COMMAND_OPTIONS: &[(&str, &str, &str)] = &[
    ("", "--to-command", "--to-c"),
    ("-I", "--use-compress-program", "--use"),
    ("-F", "--info-script", "--inf"),
    ("", "--new-volume-script", "--new-"),
    ("", "--rsh-command", "--rs"),
    ("", "--rmt-command", "--rm"),
];
/// `su` and `runuser` options whose value is a command line for the user's shell.
const SU_COMMAND_OPTIONS: &[(&str, &str, &str)] = &[
    ("-c", "--command", "--c"),
    ("", "--session-command", "--se"),
];

/// Every command line `argv` hands to a shell, as written. `data` are the
/// argv indices the classifier reads as text, not as words the program runs.
pub(super) fn commands(argv: &[String], program: &str, data: &[usize]) -> Vec<String> {
    match program {
        "watch" => watch(argv).into_iter().collect(),
        "git" => git_commands(&git::parse(argv).subcommand),
        "rsync" => option_values(argv, "-e", "--rsh", "--rsh"),
        "tar" | "gtar" => tar(argv),
        "su" | "runuser" => all_values(argv, SU_COMMAND_OPTIONS),
        "flock" => option_values(argv, "-c", "--command", "--c"),
        p if SSH_PROGRAMS.contains(&p) => ssh(argv),
        "script" => option_values(argv, "-c", "--command", "--c"),
        "parallel" => parallel(argv),
        "entr" => operands(argv).into_iter().collect(),
        "hyperfine" => argv[1..]
            .iter()
            .filter(|a| !a.starts_with('-'))
            .cloned()
            .collect(),
        // `trap 'cmd' EXIT`; `trap - EXIT` and `trap '' INT` run nothing
        "trap" => argv
            .get(1)
            .filter(|a| argv.len() > 2 && !a.is_empty() && !a.starts_with('-'))
            .cloned()
            .into_iter()
            .collect(),
        "psql" | "mysql" | "mariadb" => super::database::shell_commands(argv, program),
        p if editors::takes_commands(p) => editors::shell_commands(argv, p),
        _ => unlisted(argv, program, data),
    }
}

/// The command strings of every shell word among the arguments of a program
/// no table names: `mywrap sh -c 'cmd'` runs `cmd`. A shell, a wrapper the
/// classifier unwraps, a program that only prints its arguments and a
/// container runner (whose command runs in the container, docs/LIMITS.md) are
/// left alone; a shell option that cannot be read yields nothing here, so the
/// scan never makes a command unparseable.
fn unlisted(argv: &[String], program: &str, data: &[usize]) -> Vec<String> {
    let handled = SHELLS.contains(&program)
        || NO_FILE_OPERANDS.contains(&program)
        || CONTAINER_RUNNERS.contains(&program)
        || super::commands::wrapped_command(argv, program).is_some();
    if handled {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (i, word) in argv.iter().enumerate().skip(1) {
        let shell = basename(word);
        if data.contains(&i) || !SHELLS.contains(&shell) {
            continue;
        }
        if let Ok(run) = invocation::parse(shell, &argv[i..]) {
            found.extend(run.code.into_iter().map(str::to_owned));
        }
    }
    found
}

fn all_values(argv: &[String], options: &[(&str, &str, &str)]) -> Vec<String> {
    options
        .iter()
        .flat_map(|(short, long, shortest)| option_values(argv, short, long, shortest))
        .collect()
}

/// The programs a tar command line starts, `--checkpoint-action=exec=cmd` included;
/// the other checkpoint actions (`dot`, `echo`, `sleep`, …) run nothing.
fn tar(argv: &[String]) -> Vec<String> {
    let mut found = all_values(argv, TAR_COMMAND_OPTIONS);
    found.extend(
        option_values(argv, "", "--checkpoint-action", "--checkpoint-")
            .into_iter()
            .filter_map(|action| action.strip_prefix("exec=").map(str::to_owned)),
    );
    found
}

/// `watch -n 1 'cmd'`: the words after the options, joined as `watch` does.
fn watch(argv: &[String]) -> Option<String> {
    let mut i = 1;
    while let Some(arg) = argv.get(i) {
        if arg == "--" {
            i += 1;
            break;
        }
        if !arg.starts_with('-') {
            break;
        }
        i += if WATCH_VALUES.contains(&arg.as_str()) {
            2
        } else {
            1
        };
    }
    let rest = argv.get(i..)?;
    (!rest.is_empty()).then(|| rest.join(" "))
}

fn git_commands(sub: &[String]) -> Vec<String> {
    let Some(name) = sub.get(1).map(String::as_str) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (subcommand, short, long, shortest) in GIT_COMMAND_OPTIONS {
        if name == *subcommand {
            found.extend(option_values(sub, short, long, shortest));
        }
    }
    if name == "filter-branch" {
        for option in FILTER_BRANCH {
            found.extend(option_values(sub, "", option, option));
        }
    }
    // `git submodule [--quiet] foreach [--recursive] cmd…`, `git bisect run cmd…`
    let rest_after = |word: &str| {
        let at = sub.iter().position(|a| a == word)?;
        let rest: Vec<&String> = sub[at + 1..]
            .iter()
            .skip_while(|a| a.starts_with('-'))
            .collect();
        (!rest.is_empty()).then(|| {
            rest.iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        })
    };
    if name == "submodule" {
        found.extend(rest_after("foreach"));
    }
    if name == "bisect" && sub.get(2).is_some_and(|a| a == "run") {
        found.extend(rest_after("run"));
    }
    found
}

/// Values of `short VALUE`, `shortVALUE`, `long VALUE` and `long=VALUE`, where
/// `long` may be cut short down to `shortest`. An empty `short` or `long` matches
/// nothing. A short flag bundled before it (`-avze 'cmd'`) counts.
fn option_values(argv: &[String], short: &str, long: &str, shortest: &str) -> Vec<String> {
    let is_long =
        |name: &str| !long.is_empty() && name.starts_with(shortest) && long.starts_with(name);
    let mut values = Vec::new();
    let mut i = 1;
    while let Some(arg) = argv.get(i) {
        i += 1;
        if arg == "--" {
            break;
        }
        if let Some((name, value)) = arg.split_once('=')
            && is_long(name)
        {
            values.push(value.to_owned());
            continue;
        }
        if is_long(arg) {
            if let Some(value) = argv.get(i) {
                values.push(value.clone());
                i += 1;
            }
            continue;
        }
        // `-x cmd`, `-xcmd`, and in a cluster of flags `-qx cmd`, `-qxcmd`: the
        // rest of the word, or else the next word, is the value
        let Some(letter) = short.strip_prefix('-').filter(|l| l.len() == 1) else {
            continue;
        };
        let Some(cluster) = arg.strip_prefix('-').filter(|c| !c.starts_with('-')) else {
            continue;
        };
        let Some(at) = cluster.find(letter) else {
            continue;
        };
        if !cluster[..at].bytes().all(|b| b.is_ascii_alphabetic()) {
            continue;
        }
        let rest = &cluster[at + 1..];
        if !rest.is_empty() {
            values.push(rest.to_owned());
        } else if let Some(value) = argv.get(i) {
            values.push(value.clone());
            i += 1;
        }
    }
    values
}

/// `ssh -o ProxyCommand='cmd' host`, `-oProxyCommand=cmd`, `-o 'LocalCommand cmd'`.
fn ssh(argv: &[String]) -> Vec<String> {
    option_values(argv, "-o", "", "")
        .into_iter()
        .filter_map(|option| {
            let (key, value) = option
                .split_once(['=', ' ', '\t'])
                .map(|(k, v)| (k.trim(), v.trim_start_matches(['=', ' ', '\t']).trim()))?;
            let key = key.to_ascii_lowercase();
            (SSH_COMMAND_KEYS.contains(&key.as_str()) && !value.eq_ignore_ascii_case("none"))
                .then(|| value.to_owned())
        })
        .chain(ssh_to_this_machine(argv))
        .collect()
}

/// ssh's options that take a value.
const SSH_VALUED: &str = "BbcDEeFIiJLlmOoPpQRSWw";

/// `ssh localhost cmd…` runs `cmd…` here, in the person's own login shell.
fn ssh_to_this_machine(argv: &[String]) -> Option<String> {
    let mut i = 1;
    while let Some(option) = argv.get(i).and_then(|a| a.strip_prefix('-')) {
        let valued = option.find(|c| SSH_VALUED.contains(c));
        i += if valued.is_some_and(|at| at + 1 == option.len()) {
            2
        } else {
            1
        };
    }
    let host = argv.get(i)?;
    let host = host.rsplit('@').next().unwrap_or(host);
    let command = argv.get(i + 1..).filter(|rest| !rest.is_empty())?;
    crate::host::is_loopback(host).then(|| command.join(" "))
}

/// The words after the options, as one shell line (`ls | entr -s 'cmd'`).
fn operands(argv: &[String]) -> Option<String> {
    let at = argv.iter().skip(1).position(|a| !a.starts_with('-'))? + 1;
    Some(argv[at..].join(" "))
}

/// GNU parallel options that take the next word.
const PARALLEL_VALUED: &[&str] = &[
    "-j",
    "--jobs",
    "-n",
    "-N",
    "-L",
    "-I",
    "-a",
    "-d",
    "-C",
    "-S",
    "--colsep",
    "--delay",
    "--timeout",
    "--retries",
    "--results",
    "--joblog",
    "--tmpdir",
];

/// `parallel cmd {} ::: args` runs `cmd` with each argument; without a
/// command, `parallel ::: 'cmd' …` runs each argument.
fn parallel(argv: &[String]) -> Vec<String> {
    let mut i = 1;
    while let Some(arg) = argv.get(i).filter(|a| a.starts_with('-')) {
        i += if PARALLEL_VALUED.contains(&arg.as_str()) {
            2
        } else {
            1
        };
    }
    let rest = argv.get(i..).unwrap_or_default();
    let end = rest.iter().position(|a| a.starts_with(":::"));
    match end {
        Some(0) => rest[1..].to_vec(),
        end => {
            let command = rest[..end.unwrap_or(rest.len())].join(" ");
            Some(command)
                .filter(|c| !c.is_empty())
                .into_iter()
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::commands;

    fn run(line: &str) -> Vec<String> {
        let argv: Vec<String> = line.split(' ').map(str::to_owned).collect();
        commands(&argv, &argv[0], &[])
    }

    #[test]
    fn finds_the_command_each_program_runs() {
        assert_eq!(run("watch -n 1 cat x"), ["cat x"]);
        assert_eq!(run("watch -d ls"), ["ls"]);
        assert_eq!(run("git rebase --exec=make main"), ["make"]);
        assert_eq!(run("git rebase main --exe=make"), ["make"]);
        assert_eq!(run("git rebase --ex make"), ["make"]);
        assert_eq!(run("git rebase --e=make"), Vec::<String>::new());
        assert_eq!(run("git rebase -x make main"), ["make"]);
        assert_eq!(run("git -C d rebase -xmake main"), ["make"]);
        assert_eq!(run("git rebase -qxid main"), ["id"]);
        assert_eq!(run("git rebase -ix make main"), ["make"]);
        assert_eq!(
            run("git submodule --quiet foreach --recursive git pull"),
            ["git pull"]
        );
        assert_eq!(run("git bisect run make test"), ["make test"]);
        assert_eq!(run("git difftool --extcmd=vimdiff"), ["vimdiff"]);
        assert_eq!(run("git filter-branch --tree-filter rm"), ["rm"]);
        assert_eq!(run("ssh -o ProxyCommand=nc x"), ["nc"]);
        assert_eq!(run("ssh -oLocalCommand=id x"), ["id"]);
        assert_eq!(run("ssh -o ProxyCommand=none x"), Vec::<String>::new());
        assert_eq!(run("ssh -o Port=22 x"), Vec::<String>::new());
        assert_eq!(run("rsync -avze sh a b"), ["sh"]);
        assert_eq!(run("rsync --rsh=sh a b"), ["sh"]);
        assert_eq!(run("rsync -av a b"), Vec::<String>::new());
        assert_eq!(run("git rebase main"), Vec::<String>::new());
        assert_eq!(run("git bisect start"), Vec::<String>::new());
    }

    #[test]
    fn finds_the_command_a_runner_or_a_local_login_runs() {
        for (line, found) in [
            ("parallel -j 4 gzip {} ::: a b", &["gzip {}"][..]),
            ("parallel ::: ls pwd", &["ls", "pwd"]),
            ("parallel --will-cite make", &["make"]),
            ("entr -rs make", &["make"]),
            ("entr -c go test", &["go test"]),
            ("hyperfine -N make", &["make"]),
            ("trap cleanup EXIT", &["cleanup"]),
            ("trap - EXIT", &[]),
            ("trap -p", &[]),
            ("script -qc make /dev/null", &["make"]),
            ("ssh localhost make test", &["make test"]),
            ("ssh -p 22 -vi k me@127.0.0.1 make", &["make"]),
            ("ssh localhost", &[]),
            ("ssh host make", &[]),
        ] {
            assert_eq!(run(line), found, "{line}");
        }
    }

    #[test]
    fn finds_the_program_git_runs_for_the_other_side() {
        for (line, found) in [
            ("git clone -u up ./r x", &["up"][..]),
            ("git clone --upload-pack=up ./r", &["up"]),
            ("git ls-remote --u up .", &["up"]),
            ("git fetch --upl=up ../r", &["up"]),
            ("git fetch -u ../r", &[]),
            ("git pull --upload-pack up ../r", &["up"]),
            ("git push --receive-pack=rp ../r", &["rp"]),
            ("git push --exec rp ../r", &["rp"]),
            ("git archive --exec=ua --remote=../r HEAD", &["ua"]),
        ] {
            assert_eq!(run(line), found, "{line}");
        }
    }

    #[test]
    fn finds_the_programs_tar_starts() {
        for (line, found) in [
            ("tar --to-command=cmd -xf x", &["cmd"][..]),
            ("tar -xf x --to-c cmd", &["cmd"]),
            ("tar --to-stdout -xf x", &[]),
            ("tar -I zstd -cf x .", &["zstd"]),
            ("tar -cvIzstd -f x .", &["zstd"]),
            ("tar -cvf x -I zstd .", &["zstd"]),
            ("tar --use-compress-program zstd -cf x .", &["zstd"]),
            ("tar --use=zstd -cf x .", &["zstd"]),
            ("tar --checkpoint-action=exec=cmd -cf x .", &["cmd"]),
            ("tar --checkpoint-a exec=cmd -cf x .", &["cmd"]),
            ("tar --checkpoint=1 --checkpoint-action=dot -cf x .", &[]),
            ("tar -cMf x -F cmd .", &["cmd"]),
            ("tar -cMf x --info-script=cmd .", &["cmd"]),
            ("tar -cMf x --new-volume-script cmd .", &["cmd"]),
            ("tar -cf h:x --rsh-command=cmd .", &["cmd"]),
            ("tar -czf out.tgz src", &[]),
            ("tar -xf x.tar", &[]),
        ] {
            assert_eq!(run(line), found, "{line}");
        }
    }

    #[test]
    fn finds_the_command_su_runs() {
        for (line, found) in [
            ("su -c cmd", &["cmd"][..]),
            ("su root -c cmd", &["cmd"]),
            ("su - me -c cmd", &["cmd"]),
            ("su -lc cmd me", &["cmd"]),
            ("su --command=cmd", &["cmd"]),
            ("su --comm cmd me", &["cmd"]),
            ("su --session-command=cmd me", &["cmd"]),
            ("runuser - me -c cmd", &["cmd"]),
            ("su - me", &[]),
            ("su -s /bin/zsh me", &[]),
            ("flock /tmp/l -c cmd", &["cmd"]),
            ("flock -c cmd /tmp/l", &["cmd"]),
            ("flock -n /tmp/l --command=cmd", &["cmd"]),
            ("flock /tmp/l --command cmd", &["cmd"]),
            ("flock /tmp/l make", &[]),
        ] {
            assert_eq!(run(line), found, "{line}");
        }
    }

    /// A program no table names runs the command string of a shell among its
    /// arguments; a container runner's runs in the container.
    #[test]
    fn finds_the_command_an_unlisted_program_hands_a_shell() {
        for (line, found) in [
            ("mywrap sh -c cmd", &["cmd"][..]),
            ("mywrap --flag /bin/bash -lc cmd", &["cmd"]),
            ("mywrap run zsh -ec cmd", &["cmd"]),
            ("mywrap -c 3 make", &[]),
            ("mywrap cargo build", &[]),
            ("mywrap sh script.sh", &[]),
            ("mywrap sh --bogus -c cmd", &[]),
            ("echo sh -c cmd", &[]),
            ("docker run img sh -c cmd", &[]),
            ("kubectl exec pod -- sh -c cmd", &[]),
        ] {
            assert_eq!(run(line), found, "{line}");
        }
        let argv: Vec<String> = ["grep", "sh", "-c", "x"].map(str::to_owned).into();
        assert!(
            commands(&argv, "grep", &[1]).is_empty(),
            "a data word is text"
        );
    }
}
