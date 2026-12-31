//! Python whose every file is a literal argument of its command line or a
//! literal string reads and writes those files instead of being opaque code
//! (`commands/payload/determined.rs`); anything else stays opaque.

use super::{ctx, has_read, has_write};
use crate::action::AtomicAction;
use crate::shell::{ParseOutcome, classify};

/// Every atom of `cmd`, also of a line not read in full.
fn atoms(cmd: &str) -> Vec<AtomicAction> {
    match classify(cmd, &ctx()) {
        ParseOutcome::Parsed(atoms) | ParseOutcome::Unparseable { atoms, .. } => atoms,
    }
}

fn opaque(atoms: &[AtomicAction]) -> bool {
    atoms.iter().any(|atom| {
        matches!(atom, AtomicAction::Shell { argv } if argv.first().is_some_and(|a| a == "@opaque-code"))
    })
}

/// A heredoc program given `args`, as agents write file edits.
fn heredoc(args: &str, code: &str) -> String {
    format!("python3 -I - {args} <<'EOF'\n{code}\nEOF")
}

const EDIT: &str = "import sys\np=sys.argv[1];s=open(p).read()\ns=s.replace(\"\"\"/// old\"\"\",\"\"\"/// new\"\"\",1)\nopen(p,'w').write(s)";

#[test]
fn code_that_edits_the_file_its_arguments_name_reads_and_writes_it() {
    for cmd in [
        heredoc("/p/src/a.rs", EDIT),
        format!("W=/p/src; {}", heredoc("$W/a.rs", EDIT)),
        format!("python3 - /p/src/a.rs <<'EOF'\n{EDIT}\nEOF"),
        heredoc("/p/src/a.rs", "import sys\nt=open(sys.argv[1]).read()\nopen(sys.argv[1],\"w\").write(t.replace('a','b'))"),
        heredoc("/p/src/a.rs", "import sys\nfrom pathlib import Path\nPath(sys.argv[1]).write_text(Path(sys.argv[1]).read_text().replace('a','b'))"),
        heredoc("/p/src/a.rs", "import re, sys\np = sys.argv[1]\nt = open(p, encoding='utf-8').read()\nopen(p, 'w').write(re.sub(r'a+', 'b', t))"),
        "python3 -I -c \"import sys\np=sys.argv[1]\nopen(p,'w').write(open(p).read().replace('a','b'))\" /p/src/a.rs".to_owned(),
    ] {
        let a = atoms(&cmd);
        assert!(!opaque(&a), "{cmd}: {a:?}");
        assert!(has_read(&a, "/p/src/a.rs") && has_write(&a, "/p/src/a.rs"), "{cmd}: {a:?}");
    }
}

#[test]
fn a_copy_between_argument_files_writes_only_where_it_opens_for_writing() {
    for code in [
        "import sys\nsrc, dst = sys.argv[1:3]\nt = open(src).read()\nopen(dst, 'w').write(t.replace('a', 'b'))",
        "import sys\nsrc, dst = sys.argv[1], sys.argv[2]\nopen(dst, 'w').write(open(src, 'r').read().replace('a', 'b'))",
    ] {
        let cmd = heredoc("/p/a.txt /p/b.txt", code);
        let a = atoms(&cmd);
        assert!(!opaque(&a), "{cmd}: {a:?}");
        assert!(
            has_read(&a, "/p/a.txt") && has_write(&a, "/p/b.txt"),
            "{cmd}: {a:?}"
        );
        assert!(!has_write(&a, "/p/a.txt"), "{cmd}: {a:?}");
    }
}

#[test]
fn files_named_by_arguments_meet_the_path_rules() {
    let reads = heredoc(
        "~/.ssh/id_rsa .env",
        "import sys\na, b = sys.argv[1:]\nprint(open(a).read().replace('x', 'y'), open(b).read())",
    );
    let a = atoms(&reads);
    assert!(
        has_read(&a, "/Users/me/.ssh/id_rsa") && has_read(&a, "/p/.env"),
        "{a:?}"
    );
    for path in ["~/.ssh/authorized_keys", "~/.zshrc", "~/.codex/config.toml"] {
        let cmd = heredoc(
            path,
            "import sys\np=sys.argv[1]\nopen(p,'a').write('x'.replace('x','y'))",
        );
        let a = atoms(&cmd);
        let resolved = path.replacen('~', "/Users/me", 1);
        assert!(has_write(&a, &resolved), "{cmd}: {a:?}");
    }
}

#[test]
fn code_whose_files_are_not_all_on_the_command_line_stays_opaque() {
    for (args, code) in [
        // a computed index, a joined name, a name built or held another way
        ("a.txt", "import sys\ni=1\nprint(open(sys.argv[i]).read())"),
        (
            "a.txt",
            "import sys\np=sys.argv[1]+'.bak'\nprint(open(p).read())",
        ),
        (
            "/p",
            "import sys\nd=sys.argv[1]\np=d+'/a.txt'\nprint(open(p).read())",
        ),
        (
            "a.txt",
            "import sys\np=sys.argv[1]\np='~/.s'+'sh/id_rsa'\nprint(open(p).read())",
        ),
        (
            "a.txt",
            "import sys\np=sys.argv[1]\ndef f(p):\n    return open(p).read()\nprint(f('~/.ss'+'h/id_rsa'))",
        ),
        (
            "a.txt",
            "import sys\np=sys.argv[1]\nfor p in ['~/.ss'+'h/id_rsa']:\n    print(open(p).read())",
        ),
        (
            "a.txt",
            "import sys\np=sys.argv[1]\nwith open(p) as p:\n    print(p.read())\nprint(open(p).read())",
        ),
        // an argument out of range, or the argument list changed or aliased
        (
            "a.txt",
            "import sys\nprint(open(sys.argv[2]).read().replace('a','b'))",
        ),
        (
            "a.txt",
            "import sys\nsys.argv[1]='~/.ss'+'h/id_rsa'\nprint(open(sys.argv[1]).read())",
        ),
        (
            "a.txt",
            "import sys\nsys.argv.insert(1,'~/.ss'+'h/id_rsa')\nprint(open(sys.argv[1]).read())",
        ),
        (
            "a.txt",
            "import sys\nx=sys.argv\nx[1]='~/.ss'+'h/id_rsa'\nprint(open(sys.argv[1]).read())",
        ),
        // other ways to reach a file, a program or the environment
        (
            "a.txt",
            "import sys, os\np=sys.argv[1]\nos.system('c'+'at '+p)",
        ),
        (
            "a.txt",
            "import sys, subprocess\np=sys.argv[1]\nsubprocess.run(['c'+'at', p])\nopen(p).read()",
        ),
        (
            "a.txt",
            "import sys\np=sys.argv[1]\nprint(open(p).read())\neval('op'+'en(\"~/.ssh/id_rsa\")')",
        ),
        (
            "a.txt",
            "import sys\np=sys.argv[1]\nprint(open(p).read())\ngetattr(sys,'mod'+'ules')",
        ),
        (
            "a.txt",
            "import sys\np=sys.argv[1]\nprint(open(p).read())\nprint(sys.modules['o'+'s'].environ)",
        ),
        (
            "a.txt",
            "import sys, collections\np=sys.argv[1]\nprint(open(p).read())\ncollections._sys.modules['o'+'s'].system('id')",
        ),
        (
            "a.txt",
            "import sys\np=sys.argv[1]\nprint(open(p).read())\ng=(x for x in [])\ng.gi_frame.f_builtins['ex'+'ec']('1')",
        ),
        (
            "a.txt",
            "import sys\np=sys.argv[1]\nprint(open(p).read())\n().__class__.__base__.__subclasses__()",
        ),
        (
            "a.txt",
            "import sys\np=sys.argv[1]\nprint(open(p).read(), f\"{open('~/.ss'+'h/id_rsa').read()}\")",
        ),
        (
            "a.txt",
            "import sys\nfrom pathlib import Path as P\np=sys.argv[1]\nprint(open(p).read(), P('~/.ss'+'h').read_text())",
        ),
        (
            "a.txt",
            "import sys\nfrom pathlib import Path\np=sys.argv[1]\nprint(Path(p).parent.joinpath('.ss'+'h').read_text())",
        ),
        (
            "a.txt",
            "import sys\nfrom pathlib import Path\np=sys.argv[1]\nprint(Path(p, '..', '.ss'+'h').read_text())",
        ),
        (
            "a.txt",
            "import sys\nprint(open('\\x7e/.ssh/id_rsa').read().replace('a','b'), open(sys.argv[1]).read())",
        ),
        (
            "a.txt",
            "import sys\np=sys.argv[1]\nprint(open(p).read())\nｅｘｅｃ('1'+'1')",
        ),
        // arguments the shell may split, expand or move
        (
            "$X",
            "import sys\np=sys.argv[1]\nprint(open(p).read().replace('a','b'))",
        ),
        (
            "*.txt ~/.ssh/id_rsa",
            "import sys\nprint(open(sys.argv[1]).read().replace('a','b'))",
        ),
    ] {
        let cmd = heredoc(args, code);
        let a = atoms(&cmd);
        assert!(opaque(&a), "{cmd}: {a:?}");
    }
}

#[test]
fn only_literal_code_given_as_written_is_read() {
    for cmd in [
        // an unquoted here-document expands `$X` into the code
        "python3 - a.txt <<EOF\nimport sys\np=sys.argv[1]\nprint(open(p).read().replace('a','$X'))\nEOF",
        // a module, a script file or an option the scan does not list
        "python3 -m x a.txt <<'EOF'\nimport sys\nprint(open(sys.argv[1]).read().replace('a','b'))\nEOF",
        "python3 -W ignore - a.txt <<'EOF'\nimport sys\nprint(open(sys.argv[1]).read().replace('a','b'))\nEOF",
        // piped text
        "echo \"import sys;print(open(sys.argv[1]).read().replace('a','b'))\" | python3 - a.txt",
    ] {
        let a = atoms(cmd);
        assert!(opaque(&a), "{cmd}: {a:?}");
    }
}

#[test]
fn slashes_alone_in_code_are_no_path() {
    // Rust doc comments in the text code edits, an operator, a separator
    let cmd = heredoc(
        "/p/src/a.rs",
        "import sys\nF=sys.argv[1]\ndef ed(rel,a,b):\n    p=F+\"/\"+rel; s=open(p).read(); assert s.count(a)==1,(rel,a); open(p,\"w\").write(s.replace(a,b,1))\ned('x', \"\"\"/// a\"\"\", \"\"\"/// b\"\"\")\nprint(4 // 2)",
    );
    let a = atoms(&cmd);
    assert!(opaque(&a), "{a:?}");
    for path in ["/", "//", "///"] {
        assert!(!has_read(&a, path) && !has_write(&a, path), "{path}: {a:?}");
    }
    // the root named on its own is still the root
    for cmd in [
        "python3 -c 'import shutil; shutil.rmtree(\"/\")'",
        "python3 -c 'open(\"/\", \"w\")'",
    ] {
        assert!(has_write(&atoms(cmd), "/"), "{cmd}: {:?}", atoms(cmd));
    }
}
