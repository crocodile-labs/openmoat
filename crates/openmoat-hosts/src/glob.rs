//! Where a search tool's glob pattern reaches when its `..` segments climb out
//! of the directory it is searched from.

use openmoat_core::{Action, may_name_secret, names_in_glob};
use serde_json::Value;

use crate::wire::mcp::strings;

/// Keys whose value limits a search of files' contents to the file names it
/// matches: `glob` (Claude Code, Copilot CLI, pi), `include` (OpenCode),
/// `include_pattern` (Gemini CLI, Cursor), `file_glob` (Hermes) and `Includes`
/// (Antigravity CLI).
const FILTER_KEYS: &[&str] = &[
    "glob",
    "include",
    "include_pattern",
    "file_glob",
    "Includes",
];

/// Where a glob `pattern` with `..` reaches: for a relative pattern, where it
/// climbs out of the directory it is searched from, relative to that
/// directory (`../../x`); for an absolute one, the directory it lands in.
/// `None` when it has no `..` or stays below its search directory. Glob
/// libraries walk a `..` after a wildcard too (`*/../..`): a segment with a
/// wildcard matches one directory that the `..` undoes, and `**` may match
/// none, so the highest directory the pattern can reach is taken, up to its
/// first wildcard left over (the whole path when none is).
fn glob_climb(pattern: &str) -> Option<String> {
    const WILD: &str = "*";
    let root = if pattern.starts_with(['/', '\\']) {
        "/"
    } else if pattern == "~" || pattern.starts_with("~/") || pattern.starts_with("~\\") {
        "~/"
    } else if pattern.as_bytes().get(1) == Some(&b':')
        && pattern.as_bytes()[0].is_ascii_alphabetic()
    {
        &pattern[..2]
    } else {
        ""
    };
    if !pattern.contains("..") {
        return None;
    }
    let mut stack: Vec<&str> = Vec::new();
    let rest = pattern[root.len().min(pattern.len())..].trim_start_matches(['/', '\\']);
    for seg in rest.split(['/', '\\']) {
        // A segment that may expand to `..` (`{..,x}`) climbs as `..` does.
        let seg = if seg.contains("..") { ".." } else { seg };
        match seg {
            "" | "." | "**" => {}
            ".." => match stack.last() {
                Some(&last) if last != ".." => {
                    stack.pop();
                }
                // `..` at a filesystem root is the root; at `~` it is above it.
                _ if root == "/" || root.ends_with(':') => {}
                _ => stack.push(".."),
            },
            s if s.contains(['*', '?', '[', '{']) => stack.push(WILD),
            s => stack.push(s),
        }
    }
    let end = stack.iter().position(|s| *s == WILD).unwrap_or(stack.len());
    let reached = stack[..end].join("/");
    match root {
        "" => reached.starts_with("..").then_some(reached),
        "~/" => Some(format!("~/{reached}")),
        drive if drive.ends_with(':') => Some(format!("{drive}/{reached}")),
        _ => Some(format!("/{reached}")),
    }
}

/// Whether how far `pattern` reaches cannot be worked out by [`glob_climb`]:
/// a brace group (`{a,b}`) holding a separator, a `..` or another brace group,
/// or a bracket expression (`[…]`) holding a separator. Glob libraries expand
/// braces before they walk (Gemini CLI's npm `glob` does), so such a group may
/// name a path that climbs further than its segment shows (`{x/../..,y}`).
pub(crate) fn reach_unknown(pattern: &str) -> bool {
    let mut braces = 0_usize;
    let mut bracket = false;
    let mut previous = '\0';
    for c in pattern.chars() {
        match c {
            '/' | '\\' if braces > 0 || bracket => return true,
            '.' if braces > 0 && previous == '.' => return true,
            '{' if braces > 0 => return true,
            '{' if !bracket => braces += 1,
            '}' if !bracket => braces = braces.saturating_sub(1),
            '[' if braces == 0 => bracket = true,
            ']' => bracket = false,
            _ => {}
        }
        previous = c;
    }
    false
}

/// `action`, needing review at least when one of `patterns` reaches where OpenMoat
/// cannot work out ([`reach_unknown`]): what it reads is then not all checked.
pub(crate) fn bounded<'a>(action: Action, patterns: impl IntoIterator<Item = &'a str>) -> Action {
    let mut patterns = patterns.into_iter();
    match patterns.find(|p| reach_unknown(p)) {
        Some(pattern) => Action::unchecked(
            action,
            format!(
                "the glob pattern `{pattern}` holds a brace or bracket group that may reach \
                 further than OpenMoat can work out"
            ),
        ),
        None => action,
    }
}

/// `action`, a search that prints what the files under the paths it reads hold,
/// with the name filters of its `input`: each hidden file a filter names
/// (`.env`, `**/.env*`) is read too, since the search opens it whatever git
/// ignores, and a filter that may match a secret's file (`.e*`, `id_r*`) needs
/// review, as `rg -g '.e*'` does.
pub(crate) fn filtered(action: Action, input: &Value) -> Action {
    let filters = FILTER_KEYS.iter().filter_map(|key| input.get(key));
    let filters: Vec<String> = filters.flat_map(strings).collect();
    let names: Vec<&str> = filters.iter().flat_map(|f| names_in_glob(f)).collect();
    let action = with_files(action, &names);
    match filters.iter().find(|f| may_name_secret(f)) {
        Some(filter) => Action::unchecked(
            action,
            format!(
                "the name filter `{filter}` may match a file that holds a secret, which it \
                 would print"
            ),
        ),
        None => action,
    }
}

/// `action` reading also each of `names` below every path it reads.
fn with_files(action: Action, names: &[&str]) -> Action {
    let mut paths = match action {
        Action::Unchecked { action, reason } => {
            return Action::unchecked(with_files(*action, names), reason);
        }
        Action::FsRead { path } if !names.is_empty() => vec![path],
        Action::ReadFiles { paths } => paths,
        other => return other,
    };
    let files: Vec<String> = paths
        .iter()
        .flat_map(|dir| names.iter().map(|name| below(dir, name)))
        .collect();
    paths.extend(files);
    Action::ReadFiles { paths }
}

/// `dir` joined with the relative `rel`.
pub(crate) fn below(dir: &str, rel: &str) -> String {
    format!("{}/{rel}", dir.trim_end_matches(['/', '\\']))
}

/// [`glob_climb`] for `pattern` searched from `root`, as a path to check.
pub(crate) fn glob_reach(root: &str, pattern: &str) -> Option<String> {
    let reach = glob_climb(pattern)?;
    Some(if reach.starts_with("..") {
        below(root, &reach)
    } else {
        reach
    })
}

#[cfg(test)]
mod tests;
