//! What a jq filter reads besides its input: `env` and `$ENV` hold every
//! environment variable (`jq -n env`, `jq -n '$ENV.GITHUB_TOKEN'`, `gh pr list
//! --jq env`), and `import`/`include` load other files.

use super::{ClassifyError, Sink};
use crate::action::AtomicAction;

const JQS: &[&str] = &["jq", "gojq", "jaq"];
/// jq options that take the words after them, and how many.
const VALUED: &[(&str, usize)] = &[
    ("--arg", 2),
    ("--argjson", 2),
    ("--slurpfile", 2),
    ("--rawfile", 2),
    ("--indent", 1),
    ("-L", 1),
];

/// Push what the filter in `argv` reads: an `env.read` per variable it names,
/// `@env-dump jq` when it takes all of them, `@opaque-code jq` when it loads a file.
pub(super) fn classify(
    argv: &[String],
    program: &str,
    sink: &mut Sink,
) -> Result<(), ClassifyError> {
    let filter = match program {
        "gh" => gh_filter(argv),
        _ if JQS.contains(&program) => jq_filter(argv),
        _ => None,
    };
    let tagged = |tag: &str| AtomicAction::Shell {
        argv: vec![tag.to_owned(), "jq".to_owned()],
    };
    let code = filter.map(code_only).unwrap_or_default();
    for (word, before, after) in words(&code) {
        match word {
            "$ENV" => {}
            // `.env` is a field, `{env: 1}` and `{env}` are keys
            "env" if !before.ends_with('.') && !is_key(before, after) => {}
            "import" | "include" if before.trim().is_empty() => {
                sink.push(tagged("@opaque-code"))?;
                continue;
            }
            _ => continue,
        }
        let name: String = after
            .strip_prefix('.')
            .unwrap_or("")
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        let piped = after.trim_start().strip_prefix('|').map(str::trim_start);
        if !name.is_empty() {
            sink.push(AtomicAction::EnvRead { name })?;
        } else if !piped.is_some_and(|next| next.starts_with("keys")) {
            sink.push(tagged("@env-dump"))?;
        }
    }
    Ok(())
}

/// `gh … --jq FILTER`, `-q FILTER` or `--jq=FILTER`.
fn gh_filter(argv: &[String]) -> Option<&str> {
    argv.iter().enumerate().find_map(|(i, arg)| {
        if matches!(arg.as_str(), "--jq" | "-q") {
            return argv.get(i + 1).map(String::as_str);
        }
        arg.strip_prefix("--jq=")
    })
}

/// jq's first operand.
fn jq_filter(argv: &[String]) -> Option<&str> {
    let mut i = 1;
    while let Some(arg) = argv.get(i) {
        let values = VALUED.iter().find(|(option, _)| option == arg);
        match values {
            Some((_, count)) => i += count,
            None if arg.starts_with('-') => {}
            None => return Some(arg),
        }
        i += 1;
    }
    None
}

/// `filter` with the text of its strings blanked, the code interpolated into
/// them (`"\(env)"`) kept.
fn code_only(filter: &str) -> String {
    let mut out = String::with_capacity(filter.len());
    // the open parentheses of each interpolation the scan is in
    let mut nested: Vec<usize> = Vec::new();
    let mut in_string = false;
    let mut chars = filter.chars();
    while let Some(c) = chars.next() {
        if in_string {
            match c {
                '"' => in_string = false,
                '\\' if chars.next() == Some('(') => {
                    nested.push(0);
                    in_string = false;
                }
                _ => {}
            }
            // a quote keeps `."env"` and `["X"]` apart from code
            out.push('"');
            continue;
        }
        match (c, nested.last_mut()) {
            ('"', _) => in_string = true,
            ('(', Some(open)) => *open += 1,
            (')', Some(0)) => {
                nested.pop();
                in_string = true;
            }
            (')', Some(open)) => *open -= 1,
            _ => {}
        }
        out.push(if in_string { '"' } else { c });
    }
    out
}

/// Each name in `code` (`$` included), with the text before and after it.
fn words(code: &str) -> Vec<(&str, &str, &str)> {
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '$');
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = code[at..].find(part).map(|i| at + i) {
        let end = code[start..]
            .find(|c| !part(c))
            .map_or(code.len(), |i| start + i);
        found.push((&code[start..end], &code[..start], &code[end..]));
        at = end;
    }
    found
}

/// Whether the name between `before` and `after` is an object's key: `{env: 1}`,
/// or the short `{name, env}`, which takes the field `.env`.
fn is_key(before: &str, after: &str) -> bool {
    let (before, after) = (before.trim_end(), after.trim_start());
    let mut closed = 0usize;
    let innermost = before.chars().rev().find(|c| match c {
        ')' | ']' | '}' => {
            closed += 1;
            false
        }
        '(' | '[' | '{' if closed > 0 => {
            closed -= 1;
            false
        }
        '(' | '[' | '{' => true,
        _ => false,
    });
    innermost == Some('{') && before.ends_with(['{', ',']) && after.starts_with([':', ',', '}'])
}

#[cfg(test)]
mod tests {
    use super::{Sink, classify};
    use crate::action::AtomicAction;

    fn reads(filter: &str) -> Vec<String> {
        let mut sink = Sink::default();
        let argv = ["jq", "-n", "--arg", "env", "x", filter].map(str::to_owned);
        classify(&argv, "jq", &mut sink).unwrap();
        sink.atoms
            .iter()
            .map(|atom| match atom {
                AtomicAction::EnvRead { name } => name.clone(),
                AtomicAction::Shell { argv } => argv[0].clone(),
                other => format!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn filters_that_read_the_environment_or_a_file() {
        for (filter, found) in [
            ("env", "@env-dump"),
            ("$ENV", "@env-dump"),
            ("[env, 1]", "@env-dump"),
            ("{a: [1, env]}", "@env-dump"),
            ("{a: env}", "@env-dump"),
            (r#""x\(env)""#, "@env-dump"),
            ("env | to_entries", "@env-dump"),
            ("$ENV.GITHUB_TOKEN", "GITHUB_TOKEN"),
            ("env.HOME", "HOME"),
            (r#"import "a" as $d; $d"#, "@opaque-code"),
        ] {
            assert_eq!(reads(filter), [found], "{filter}");
        }
    }

    #[test]
    fn filters_that_only_use_the_word() {
        for filter in [
            ".env",
            ".a.env",
            "$env",
            "{env: 1}",
            "{env}",
            "{env, b: 1}",
            "{name, env, port}",
            "{a: [1], env}",
            "{a: 1, env: 2}",
            r#""env""#,
            r#".["env"]"#,
            r#"select(.name == "env")"#,
            "env | keys",
            ".environment",
        ] {
            assert_eq!(reads(filter), Vec::<String>::new(), "{filter}");
        }
    }
}
