//! Python source read far enough to tell its code from its text: comments
//! taken out and each string literal replaced by a numbered placeholder
//! (`'0'`, `'1'`, …), so that what is left is only code. A string Python
//! builds from code (an f-string, a t-string) and anything the reading cannot
//! follow (an unterminated string, a name glued to a quote) give `None`.

/// Code with its comments taken out and its strings numbered.
#[derive(Debug)]
pub(super) struct Lexed {
    /// The code, each string literal written `'<n>'`.
    pub(super) bare: String,
    /// The body of string `n`, as written (escapes not read).
    pub(super) literals: Vec<String>,
}

/// The letters a plain string literal may start with: raw, bytes, unicode.
const PLAIN_PREFIXES: &str = "rRbBuU";

/// Lex ASCII Python `code`; `None` when it holds a string that runs code or
/// one the reading cannot follow.
pub(super) fn lex(code: &str) -> Option<Lexed> {
    if !code.is_ascii() {
        // Python reads `ｅｘｅｃ` as `exec` (NFKC): only ASCII names are compared
        return None;
    }
    let bytes = code.as_bytes();
    let mut bare = String::with_capacity(code.len());
    let mut literals = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let quote = bytes[i];
        if quote == b'#' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if quote != b'\'' && quote != b'"' {
            bare.push(char::from(quote));
            i += 1;
            continue;
        }
        let prefix = bare.bytes().rev().take_while(|b| is_name_byte(*b)).count();
        if prefix > 0 {
            let letters = &bare[bare.len() - prefix..];
            if prefix > 2 || !letters.chars().all(|c| PLAIN_PREFIXES.contains(c)) {
                // `f"{x}"` runs what its braces hold; `in"x"` is a name glued to a string
                return None;
            }
            bare.truncate(bare.len() - prefix);
        }
        let triple = bytes.get(i..i + 3) == Some(&[quote; 3][..]);
        let open = if triple { 3 } else { 1 };
        let mut j = i + open;
        let closes = |at: usize| !triple || bytes.get(at..at + 3) == Some(&[quote; 3][..]);
        let end = loop {
            match bytes.get(j) {
                // unterminated, or a one-line string across a line: Python runs nothing
                None => return None,
                Some(b'\n') if !triple => return None,
                Some(b'\\') => j += 2,
                Some(&b) if b == quote && closes(j) => break j,
                Some(_) => j += 1,
            }
        };
        literals.push(code[i + open..end].to_owned());
        bare.push('\'');
        bare.push_str(&(literals.len() - 1).to_string());
        bare.push('\'');
        i = end + open;
    }
    Some(Lexed { bare, literals })
}

/// A byte of a Python name.
pub(super) fn is_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Each name of `bare` with the offset it starts at; numbers and string
/// placeholders are left out.
pub(super) fn names(bare: &str) -> Vec<(usize, &str)> {
    let bytes = bare.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if !is_name_byte(bytes[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && is_name_byte(bytes[i]) {
            i += 1;
        }
        if !bytes[start].is_ascii_digit() {
            out.push((start, &bare[start..i]));
        }
    }
    out
}

/// Whether `b` is a blank between tokens: a space or a tab, and a line break
/// too when `lines` (inside brackets a line break does not end a statement).
fn blank(b: u8, lines: bool) -> bool {
    matches!(b, b' ' | b'\t' | b'\r') || (lines && b == b'\n')
}

/// The last byte before `at` that is not blank.
pub(super) fn before(bare: &str, at: usize, lines: bool) -> Option<u8> {
    bare.as_bytes()[..at]
        .iter()
        .rev()
        .copied()
        .find(|b| !blank(*b, lines))
}

/// The offset of the first byte at or after `at` that is not blank.
pub(super) fn skip(bare: &str, at: usize, lines: bool) -> usize {
    let bytes = bare.as_bytes();
    let mut i = at;
    while i < bytes.len() && blank(bytes[i], lines) {
        i += 1;
    }
    i
}

/// The byte at `at`, when there is one.
pub(super) fn byte(bare: &str, at: usize) -> Option<u8> {
    bare.as_bytes().get(at).copied()
}

/// The name that starts at `at`, and where it ends.
pub(super) fn name_at(bare: &str, at: usize) -> Option<(&str, usize)> {
    let bytes = bare.as_bytes();
    if !bytes
        .get(at)
        .is_some_and(|b| is_name_byte(*b) && !b.is_ascii_digit())
    {
        return None;
    }
    let end = at + bytes[at..].iter().take_while(|b| is_name_byte(**b)).count();
    Some((&bare[at..end], end))
}

/// The name after the `.` that follows `at` (`sys .stdin`), blanks allowed.
pub(super) fn attribute_after(bare: &str, at: usize) -> Option<&str> {
    let dot = skip(bare, at, true);
    (byte(bare, dot) == Some(b'.'))
        .then(|| name_at(bare, skip(bare, dot + 1, true)))
        .flatten()
        .map(|(name, _)| name)
}

/// Whether `at` starts a statement: nothing but blanks since the start, a
/// line break or a `;`.
pub(super) fn starts_statement(bare: &str, at: usize) -> bool {
    matches!(before(bare, at, false), None | Some(b'\n' | b';'))
}

/// Whether a statement ends at `at`: only blanks until the end, a line break
/// or a `;`.
pub(super) fn ends_statement(bare: &str, at: usize) -> bool {
    matches!(byte(bare, skip(bare, at, false)), None | Some(b'\n' | b';'))
}

/// The string placeholder `'<n>'` at `at`: `n` and where it ends.
pub(super) fn placeholder_at(bare: &str, at: usize) -> Option<(usize, usize)> {
    let rest = bare.get(at..)?.strip_prefix('\'')?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let n = rest[..digits].parse().ok()?;
    rest[digits..]
        .starts_with('\'')
        .then_some((n, at + digits + 2))
}

/// `sys.argv[N]` at `at`: `N` and where it ends.
pub(super) fn argv_item(bare: &str, at: usize) -> Option<(usize, usize)> {
    let rest = bare.get(at..)?.strip_prefix(ARGV)?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let n = rest[..digits].parse().ok()?;
    rest[digits..]
        .starts_with(']')
        .then_some((n, at + ARGV.len() + digits + 1))
}

/// `sys.argv[A:B]` at `at`, with `argc` the length of `sys.argv`: the
/// indices it takes and where it ends.
pub(super) fn argv_slice(
    bare: &str,
    at: usize,
    argc: usize,
) -> Option<(std::ops::Range<usize>, usize)> {
    let rest = bare.get(at..)?.strip_prefix(ARGV)?;
    let close = rest.find(']')?;
    let (from, to) = rest[..close].split_once(':')?;
    let from = if from.is_empty() {
        0
    } else {
        from.parse().ok()?
    };
    let to = if to.is_empty() {
        argc
    } else {
        to.parse().ok()?
    };
    (from <= to).then_some((from..to, at + ARGV.len() + close + 1))
}

/// How the code names its command line's arguments.
const ARGV: &str = "sys.argv[";

/// The text from `at` to the `)` that closes the call it is inside.
pub(super) fn call_rest(bare: &str, at: usize) -> &str {
    let mut depth = 0usize;
    for (i, c) in bare[at..].char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => return &bare[at..at + i],
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
    }
    &bare[at..]
}
