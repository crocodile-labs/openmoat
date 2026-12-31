//! Inline interpreter code (`python3 -c`, `node -e`, a here-document fed to an
//! interpreter's stdin) is not shell, so it is scanned for the paths, hosts and
//! variables it names rather than parsed. The commands its literal calls run
//! (`os.system('…')`, `execSync('…')`) are classified as shell (`calls.rs`).

mod calls;
mod determined;
mod environ;
mod opaque;
mod writes;

use super::SimpleCommand;
use super::piped::Piped;
use crate::action::AtomicAction;
use crate::host;
use crate::paths;
use crate::shell::tables::inline_interpreter;
use crate::shell::tokens::env_refs;
use crate::shell::{ClassifyError, ShellContext, Sink, decoders, in_place, inline_code, mailbox};

/// Scan the code `argv` gives the interpreter `program`: in a word
/// (`inline_code.rs`), or as text on its stdin. A `perl -pi` program that is only
/// substitutions opens nothing, so it is not scanned. Piped text is code only to
/// an interpreter given no other program (`echo CODE | python3`, not `… | python3
/// -m json.tool`).
pub(super) fn classify(
    cmd: &SimpleCommand,
    argv: &[String],
    program: &str,
    ctx: &ShellContext<'_>,
    sink: &mut Sink,
    depth: u8,
) -> Result<(), ClassifyError> {
    if inline_interpreter(program).is_none() {
        return Ok(());
    }
    // what `sys.argv[1:]` holds, for Python given literal arguments (`determined.rs`)
    let operands = determined::script_args(argv, program);
    // text the shell expanded may differ from what the scan sees: not trusted
    let unexpanded =
        |text: &str, escapes: bool| !(text.contains(['$', '`']) || escapes && text.contains('\\'));
    if in_place::substitution(argv, program).is_none()
        && let Some((_, code)) = inline_code::find(argv, program)
    {
        let trusted = operands.as_deref().filter(|_| unexpanded(code, false));
        scan_payload(code, trusted, program, ctx, sink, depth)?;
    }
    let stage: Vec<&str> = argv.iter().map(String::as_str).collect();
    let runs_stdin = decoders::stdin_interpreter(&stage).is_some();
    // a quoted here-document is the code as written; an unquoted one or a
    // here-string only when nothing in it expands; piped text never
    let expanded = cmd
        .stdin
        .iter()
        .map(|w| (w.text.as_str(), unexpanded(&w.text, true)));
    let literal = cmd.literal_stdin.iter().map(|t| (t.as_str(), true));
    let piped = cmd.piped.iter().filter_map(Piped::text);
    let piped = piped.filter(|_| runs_stdin).map(|t| (t, false));
    for (text, trusted) in expanded.chain(literal).chain(piped) {
        let given = operands.as_deref().filter(|_| trusted);
        scan_payload(text, given, program, ctx, sink, depth)?;
    }
    Ok(())
}

/// Mine inline interpreter code for the resources it names. The payload is
/// not shell, so it is scanned rather than parsed. Code that writes a file
/// writes every file name it shows (`writes.rs`). Code `program` runs that
/// reaches files, the network, the environment or other programs through text
/// it builds at run time is `@opaque-code <program>`, which `opaque-code` holds
/// for: what it opens is not on the command line.
fn scan_payload(
    payload: &str,
    args: Option<&[String]>,
    program: &str,
    ctx: &ShellContext<'_>,
    sink: &mut Sink,
    depth: u8,
) -> Result<(), ClassifyError> {
    let is_separator =
        |c: char| c.is_whitespace() || matches!(c, '(' | ')' | ',' | ';' | '\'' | '"' | '`');
    // Code that writes writes any file it names, as far as the scan can tell.
    let written = writes::written(payload);
    let mut rest = payload;
    while let Some(start) = rest.find(|c: char| !is_separator(c)) {
        let tail = &rest[start..];
        let end = tail.find(is_separator).unwrap_or(tail.len());
        let raw = &tail[..end];
        // In a string (`urlopen('evil.com')`), not a bare dotted word.
        let quote = rest[..start]
            .chars()
            .last()
            .filter(|c| matches!(c, '\'' | '"' | '`'));
        rest = &tail[end..];
        let in_string = quote.is_some_and(|q| rest.starts_with(q));
        // A word followed by `(` is a call (`subprocess.run(`, `app.dev(`), never a
        // host: a host in code is a string, so a quote or an operator follows it.
        let called = rest.starts_with('(');
        // In code a `~` is an operator or a regex delimiter (`~x`, `=~`, perl's
        // `s~a~b~`, a trailing `~s`), not a login name: only `~/…` is a path.
        let tilde_operator = raw.starts_with('~') && !raw.starts_with("~/");
        // Only slashes is an operator (`a / b`, `a // b`), a comment (`//`, Rust's
        // `///` in text the code edits) or a separator (`d + "/" + f`), not a file:
        // a whole `"/"` literal the code writes is still the root (`writes.rs`).
        let slashes = writes::is_slashes(raw);
        if !tilde_operator && !slashes && paths::looks_like_path(raw) {
            sink.read(ctx, raw)?;
            if written.is_some() {
                sink.write(ctx, raw)?;
            }
        } else if let Some(host) = host::of_word(raw).filter(|_| !called) {
            // Code names a host it contacts as a URL or a string; a bare dotted word
            // is more often an attribute (`config.dev`), and a string that is a mail
            // address (`"me@example.com"`) more often data, so they only look like one.
            sink.push(
                if raw.contains("://") || (in_string && !mailbox::is_mailbox(raw)) {
                    AtomicAction::Net { host }
                } else {
                    AtomicAction::NetWord { host }
                },
            )?;
        }
        for name in env_refs(raw) {
            sink.push(AtomicAction::EnvRead { name })?;
        }
    }
    for file in written.iter().flatten() {
        sink.write(ctx, file)?;
    }
    let (names, whole) = environ::reads(payload);
    for name in names {
        sink.push(AtomicAction::EnvRead { name })?;
    }
    // every variable, secrets included: `@env-dump <expression>`, which `env-dump` denies
    if let Some(expression) = whole {
        sink.push(AtomicAction::Shell {
            argv: vec!["@env-dump".to_owned(), expression.to_owned()],
        })?;
    }
    let targets = writes::targets(payload);
    crate::shell::executes::inline(payload, (program, &targets), ctx, sink);
    // Python whose every file is a literal argument or string (`determined.rs`):
    // those reads and writes, which the path rules decide, instead of opaque
    let opens = args.and_then(|args| determined::opens(payload, args));
    if let Some(opens) = &opens {
        for word in &opens.reads {
            sink.read(ctx, word)?;
        }
        for word in &opens.writes {
            sink.write(ctx, word)?;
        }
    } else if opaque::opaque(payload) {
        sink.push(AtomicAction::Shell {
            argv: vec!["@opaque-code".to_owned(), program.to_owned()],
        })?;
    }
    let lines = calls::commands(payload, program);
    for line in &lines {
        if let Err(e) = super::classify_into(line, ctx, sink, depth + 1) {
            sink.skip(e);
        }
    }
    if !lines.is_empty() {
        sink.enter(depth);
    }
    Ok(())
}
