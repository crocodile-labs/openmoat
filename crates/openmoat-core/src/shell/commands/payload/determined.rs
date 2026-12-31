//! Python code whose every file is named on its command line. `python3 - a.rs
//! <<'EOF'` with `p=sys.argv[1]; s=open(p).read(); …; open(p,'w').write(s)`
//! opens `a.rs` and nothing else, though the name it hands `open` is a
//! variable: each file it opens is a literal argument of the command or a
//! literal string, so it is read as reads and writes of those files, which
//! every path rule then decides as it does a `cat` or a `>`, instead of as
//! opaque code (`opaque.rs`).
//!
//! Only code read in full counts, and only when what it can reach is known:
//! - the arguments are literal words (no `$`, glob, brace or blank that could
//!   add, drop or change one, `script_args`);
//! - the code is ASCII, holds no f-string, `__`, `$`, backquote or backslash
//!   outside strings (`lex.rs`), and names no API of `opaque::APIS` or
//!   `writes::WRITERS` but `open`, `pathlib.Path` and its `read_text`,
//!   `read_bytes`, `write_text`, `write_bytes`;
//! - it imports only modules of [`MODULES`] and uses only their listed names,
//!   none of the builtins of [`BANNED`], and no private or frame attribute;
//! - every `open(…)` and `Path(…)` takes, as its first argument, a literal
//!   string, `sys.argv[N]` within the arguments, or a name that only ever
//!   holds such an argument: its every use is an assignment `p = sys.argv[N]`
//!   (or `a, b = sys.argv[1:3]`, `a, b = sys.argv[1], sys.argv[2]`) or that
//!   first argument.
//!
//! Anything else (`open(p + "x")`, `def f(p)`, `os.system`, `getattr`,
//! `sys.argv[i]`, `sys.modules`, an argument `$X`) leaves the code to `opaque.rs`.

mod lex;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use super::opaque::{APIS, starts};
use super::writes::WRITERS;
use lex::{
    Lexed, argv_item, argv_slice, attribute_after, before, byte, call_rest, ends_statement, lex,
    name_at, names, placeholder_at, skip, starts_statement,
};

/// The files code opens, as the words that name them: a command-line
/// argument or a literal string.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Opens {
    pub(super) reads: Vec<String>,
    pub(super) writes: Vec<String>,
}

/// One-letter options of Python that change nothing about which file the code
/// opens; any other (`-m`, `-W`, `-X`, a long option) leaves it unread.
const QUIET_OPTIONS: &str = "bBdEiIOPqsSuvx";

/// The arguments the code `python` runs gets (`sys.argv[1:]`): after `-` (its
/// program on stdin), after `-c CODE`, or none when it reads its program from
/// stdin without `-`. `None` for another program, a script file, an option it
/// does not list, or an argument that is not a literal word.
pub(super) fn script_args(argv: &[String], program: &str) -> Option<Vec<String>> {
    if !program.starts_with("python") {
        return None;
    }
    let mut i = 1;
    let operands = loop {
        let Some(word) = argv.get(i) else {
            break &argv[argv.len()..];
        };
        if word == "-" {
            break &argv[i + 1..];
        }
        let letters = word.strip_prefix('-')?;
        let rest = letters.trim_start_matches(|c| QUIET_OPTIONS.contains(c));
        match rest.strip_prefix('c') {
            Some("") => break argv.get(i + 2..).unwrap_or_default(),
            Some(_) => break &argv[i + 1..],
            None if rest.is_empty() => i += 1,
            None => return None,
        }
    };
    operands
        .iter()
        .all(|a| literal_word(a))
        .then(|| operands.to_vec())
}

/// A word the shell hands on as written: no expansion, glob, brace or blank
/// that could change it or the place of the ones after it.
fn literal_word(word: &str) -> bool {
    !word.is_empty()
        && !word.contains(char::is_whitespace)
        && !word.contains(['$', '`', '*', '?', '[', ']', '{', '}', '(', ')', '<', '>'])
}

/// Modules the code may import, each with the only names it may use from it.
/// None of them opens a file, a connection or a program through those names.
const MODULES: &[(&str, &[&str])] = &[
    ("sys", &["stdin", "stdout", "stderr", "exit"]),
    (
        "re",
        &[
            "sub",
            "subn",
            "search",
            "match",
            "fullmatch",
            "findall",
            "finditer",
            "split",
            "escape",
            "compile",
            "M",
            "S",
            "I",
            "X",
            "A",
            "MULTILINE",
            "DOTALL",
            "IGNORECASE",
            "VERBOSE",
            "ASCII",
        ],
    ),
    (
        "json",
        &["loads", "dumps", "load", "dump", "JSONDecodeError"],
    ),
    ("pathlib", &["Path"]),
    (
        "collections",
        &["Counter", "defaultdict", "OrderedDict", "deque"],
    ),
    ("textwrap", &["dedent", "indent", "fill", "wrap", "shorten"]),
    (
        "difflib",
        &[
            "unified_diff",
            "context_diff",
            "ndiff",
            "SequenceMatcher",
            "get_close_matches",
        ],
    ),
    ("html", &["escape", "unescape"]),
];

/// Builtins that run text as code, reach any name, or read stdin as code
/// (Python 2's `input`); `file` and `execfile` are Python 2's.
const BANNED: &[&str] = &[
    "exec",
    "eval",
    "compile",
    "getattr",
    "setattr",
    "delattr",
    "globals",
    "locals",
    "vars",
    "breakpoint",
    "help",
    "input",
    "raw_input",
    "file",
    "execfile",
    "reload",
    "memoryview",
];

/// Attributes that reach a frame, and through it every builtin (`gi_frame.f_builtins`).
const FRAME_PREFIXES: &[&str] = &["gi_", "cr_", "ag_", "f_", "tb_", "co_", "func_", "im_"];

/// The APIs of `opaque::APIS` this module reads itself.
const OWN_APIS: &[&str] = &[
    "open(",
    "open ",
    "Path(",
    "pathlib",
    "read_text",
    "read_bytes",
];

/// What Python `code` opens when it is given `args`, or `None` when it may
/// reach a file, the network, the environment or a program another way.
pub(super) fn opens(code: &str, args: &[String]) -> Option<Opens> {
    let Lexed { bare, literals } = lex(code)?;
    if bare.contains("__") || bare.contains(['$', '`', '\\']) || other_apis(&bare) {
        return None;
    }
    let mut scan = Scan {
        bare: &bare,
        literals: &literals,
        args,
        consumed: Vec::new(),
        assigned: BTreeMap::new(),
        calls: Vec::new(),
    };
    scan.statements()?;
    scan.calls_of_open()?;
    let tainted = scan.free_names()?;
    let mut opens = Opens::default();
    for call in &scan.calls {
        let words = match &call.file {
            File::Word(word) => vec![word.clone()],
            File::Name(name) if !tainted.contains(name) => scan.assigned.get(name)?.clone(),
            File::Name(_) => return None,
        };
        for word in words {
            if call.writes {
                opens.writes.push(word.clone());
            }
            opens.reads.push(word);
        }
    }
    Some(opens)
}

/// Whether `bare` names an API other than this module's own: a call that
/// writes (`os.rename`), the network, the environment or another program.
fn other_apis(bare: &str) -> bool {
    APIS.iter()
        .filter(|api| !OWN_APIS.contains(api))
        .any(|api| starts(bare, api).any(|at| !(*api == "compile(" && bare[..at].ends_with("re."))))
        || WRITERS
            .iter()
            .filter(|w| !matches!(**w, "write_text" | "write_bytes"))
            .any(|w| bare.contains(w))
}

/// The file an `open` or `Path` call opens.
#[derive(Debug)]
enum File {
    /// A command-line argument or a literal string.
    Word(String),
    /// A name, which must hold only arguments.
    Name(String),
}

#[derive(Debug)]
struct Call {
    file: File,
    writes: bool,
}

#[derive(Debug)]
struct Scan<'a> {
    bare: &'a str,
    literals: &'a [String],
    args: &'a [String],
    /// Spans whose names are read already (imports, assignments, calls).
    consumed: Vec<Range<usize>>,
    /// Each name assigned from the arguments, with every argument it may hold.
    assigned: BTreeMap<String, Vec<String>>,
    calls: Vec<Call>,
}

impl Scan<'_> {
    fn is_consumed(&self, at: usize) -> bool {
        self.consumed.iter().any(|span| span.contains(&at))
    }

    /// `sys.argv[n]`, when `n` is one of the arguments.
    fn arg(&self, n: usize) -> Option<String> {
        self.args.get(n.checked_sub(1)?).cloned()
    }

    /// Read every import and every assignment from the arguments.
    fn statements(&mut self) -> Option<()> {
        let bare = self.bare;
        for (at, name) in names(bare) {
            if self.is_consumed(at) || !starts_statement(bare, at) {
                continue;
            }
            let end = bare[at..].find(['\n', ';']).map_or(bare.len(), |e| at + e);
            match name {
                "import" | "from" => {
                    import_allowed(name, &bare[at..end])?;
                    self.consumed.push(at..end);
                }
                _ => {
                    if let Some(span) = self.assignment(at) {
                        self.consumed.push(span);
                    }
                }
            }
        }
        Some(())
    }

    /// `a, b = sys.argv[1], sys.argv[2]` (or `sys.argv[1:3]`) at `at`: the
    /// names noted with the arguments they hold, and the statement's span.
    fn assignment(&mut self, at: usize) -> Option<Range<usize>> {
        let bare = self.bare;
        let mut targets = Vec::new();
        let mut pos = at;
        loop {
            let (name, end) = name_at(bare, pos)?;
            targets.push(name.to_owned());
            pos = skip(bare, end, false);
            if byte(bare, pos) != Some(b',') {
                break;
            }
            pos = skip(bare, pos + 1, false);
        }
        if byte(bare, pos) != Some(b'=') || byte(bare, pos + 1) == Some(b'=') {
            return None;
        }
        pos = skip(bare, pos + 1, false);
        let mut values = Vec::new();
        if let Some((range, end)) = argv_slice(bare, pos, self.args.len() + 1) {
            if range.start == 0 {
                return None;
            }
            values.extend(range.map(|n| self.arg(n)));
            pos = end;
        } else {
            loop {
                let (n, end) = argv_item(bare, pos)?;
                values.push(self.arg(n));
                pos = skip(bare, end, false);
                if byte(bare, pos) != Some(b',') {
                    break;
                }
                pos = skip(bare, pos + 1, false);
            }
        }
        if values.len() != targets.len() || !ends_statement(bare, pos) {
            return None;
        }
        for (name, value) in targets.into_iter().zip(values) {
            self.assigned.entry(name).or_default().push(value?);
        }
        Some(at..pos)
    }

    /// Read every `open(…)` and `Path(…)`; `None` when one opens a file the
    /// scan cannot name.
    fn calls_of_open(&mut self) -> Option<()> {
        let bare = self.bare;
        for (at, name) in names(bare) {
            if self.is_consumed(at) || !matches!(name, "open" | "Path") {
                continue;
            }
            let start = match before(bare, at, true) {
                Some(b'.') if name == "Path" && bare[..at].trim_end().ends_with("pathlib.") => {
                    bare[..at].trim_end().len() - "pathlib.".len()
                }
                Some(b'.') => return None,
                _ => at,
            };
            let preceding = bare[..start].trim_end();
            if preceding.ends_with("def") || preceding.ends_with("class") {
                return None;
            }
            let end = self.call(name, at + name.len())?;
            self.consumed.push(start..end);
        }
        Some(())
    }

    /// The call of `open` or `Path` whose name ends at `at`: noted, with
    /// where its first argument ends.
    fn call(&mut self, name: &str, at: usize) -> Option<usize> {
        let bare = self.bare;
        let paren = skip(bare, at, true);
        if byte(bare, paren) != Some(b'(') {
            return None;
        }
        let first = skip(bare, paren + 1, true);
        let (file, end) = if let Some((n, end)) = placeholder_at(bare, first) {
            let text = self.literals.get(n)?;
            // `'\x7e/.ssh/x'` is not the name Python opens
            (!text.contains('\\')).then_some(())?;
            (File::Word(text.clone()), end)
        } else if let Some((n, end)) = argv_item(bare, first) {
            (File::Word(self.arg(n)?), end)
        } else {
            let (word, end) = name_at(bare, first)?;
            (File::Name(word.to_owned()), end)
        };
        let next = skip(bare, end, true);
        let writes = match (name, byte(bare, next)) {
            ("open", Some(b')')) => false,
            ("open", Some(b',')) => !reads_only(call_rest(bare, next + 1), self.literals),
            ("Path", Some(b')')) => match attribute_after(bare, next + 1)? {
                "read_text" | "read_bytes" => false,
                "write_text" | "write_bytes" => true,
                _ => return None,
            },
            _ => return None,
        };
        self.calls.push(Call { file, writes });
        Some(end)
    }

    /// Check every name no import, assignment or call read: a builtin of
    /// [`BANNED`], a module used beyond its names, a private or frame
    /// attribute give `None`. The names assigned from the arguments that are
    /// also used some other way are returned: what they hold is not known.
    fn free_names(&self) -> Option<BTreeSet<String>> {
        let mut tainted = BTreeSet::new();
        for (at, name) in names(self.bare) {
            if self.is_consumed(at) {
                continue;
            }
            if before(self.bare, at, true) == Some(b'.') {
                let private =
                    name.starts_with('_') || FRAME_PREFIXES.iter().any(|p| name.starts_with(p));
                if private {
                    return None;
                }
                continue;
            }
            if BANNED.contains(&name)
                || matches!(name, "open" | "Path" | "pathlib" | "argv" | "import")
            {
                return None;
            }
            if let Some((_, allowed)) = MODULES.iter().find(|(m, _)| *m == name) {
                let attribute = attribute_after(self.bare, at + name.len())?;
                if !allowed.contains(&attribute) {
                    return None;
                }
            }
            if self.assigned.contains_key(name) {
                tainted.insert(name.to_owned());
            }
        }
        Some(tainted)
    }
}

/// Whether the `import …` or `from … import …` statement `text` imports only
/// modules of [`MODULES`], and from one only its listed names (never from
/// `sys`), without `as`.
fn import_allowed(keyword: &str, text: &str) -> Option<()> {
    let module = |m: &str| MODULES.iter().find(|(name, _)| *name == m.trim());
    if keyword == "import" {
        let rest = text.strip_prefix("import")?;
        return rest.split(',').all(|m| module(m).is_some()).then_some(());
    }
    let (from, imported) = text.strip_prefix("from")?.split_once(" import ")?;
    let (name, allowed) = module(from)?;
    (*name != "sys" && imported.split(',').all(|n| allowed.contains(&n.trim()))).then_some(())
}

/// Whether the arguments of `open` after its file, `rest`, keep it read only:
/// a mode of `r`, `rb`, `rt`, and `encoding=`, `errors=`, `newline=` given a
/// string. Anything else may write: conservative.
fn reads_only(rest: &str, literals: &[String]) -> bool {
    let literal = |value: &str| {
        let value = value.trim();
        placeholder_at(value, 0)
            .filter(|(_, end)| *end == value.len())
            .and_then(|(n, _)| literals.get(n))
    };
    let read_mode = |value: &str| {
        literal(value).is_some_and(|m| matches!(m.as_str(), "r" | "rb" | "rt" | "br" | "tr"))
    };
    rest.split(',').all(|part| {
        let part = part.trim();
        if part.is_empty() {
            return true;
        }
        match part.split_once('=') {
            Some((key, value)) if matches!(key.trim(), "encoding" | "errors" | "newline") => {
                literal(value).is_some()
            }
            Some((key, value)) if key.trim() == "mode" => read_mode(value),
            Some(_) => false,
            None => read_mode(part),
        }
    })
}
