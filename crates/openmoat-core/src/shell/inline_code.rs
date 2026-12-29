//! The code an interpreter is given on its command line, in each spelling its
//! option takes: a word of its own (`python3 -c CODE`), after other one-letter
//! options (`python3 -Ic CODE`, `perl -lne CODE`), or glued to the option
//! (`python3 -c'CODE'`, `node --eval=CODE`).

use super::tables::inline_interpreter;

/// The inline code in `argv` and the index of the word that holds it, when
/// `program` is an interpreter that takes some.
pub(super) fn find<'a, S: AsRef<str>>(argv: &'a [S], program: &str) -> Option<(usize, &'a str)> {
    let (flags, bundled) = inline_interpreter(program)?;
    let word = |i: usize| argv.get(i).map(AsRef::as_ref);
    let own = (1..argv.len()).find(|&i| word(i).is_some_and(|w| flags.contains(&w)));
    if let Some(i) = own {
        return word(i + 1).map(|code| (i + 1, code));
    }
    // options glued to one another or to the code count up to the script operand
    let options = (1..argv.len()).take_while(|&i| word(i).is_some_and(|w| w.starts_with('-')));
    for i in options {
        let arg = argv[i].as_ref();
        if let Some((name, code)) = arg.split_once('=')
            && name.starts_with("--")
            && flags.contains(&name)
        {
            return Some((i, code));
        }
        let cluster = arg[1..].trim_start_matches(|c| bundled.contains(c));
        let Some(letter) = cluster.chars().next() else {
            continue;
        };
        if flags.contains(&format!("-{letter}").as_str()) {
            return match &cluster[letter.len_utf8()..] {
                "" => word(i + 1).map(|code| (i + 1, code)),
                code => Some((i, code)),
            };
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::find;

    #[test]
    fn code_in_each_spelling() {
        for (line, code) in [
            ("python3 -c CODE", Some((2, "CODE"))),
            ("python3 -Ic CODE", Some((2, "CODE"))),
            ("python3 -u -cCODE x", Some((2, "CODE"))),
            ("python3.12 -Bc CODE", Some((2, "CODE"))),
            ("perl -lne CODE f", Some((2, "CODE"))),
            ("perl -0777 -pe CODE", Some((3, "CODE"))),
            ("node -pe CODE", Some((2, "CODE"))),
            ("node --eval=CODE", Some((1, "CODE"))),
            ("tsx -e CODE", Some((2, "CODE"))),
            // `-i` and `-m` take the rest of the word, and a script's options are its own
            ("perl -pie x", None),
            ("python3 -mcompileall x", None),
            ("python3 x.py -vc y", None),
            ("python3 -", None),
            ("cat -c x", None),
        ] {
            let argv: Vec<&str> = line.split(' ').collect();
            assert_eq!(find(&argv, argv[0]), code, "{line}");
        }
    }
}
