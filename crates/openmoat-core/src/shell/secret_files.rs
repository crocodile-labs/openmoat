//! Whether a filter of file names (`rg -g '.e*'`, `find -name 'id_r*'`, the
//! `glob` of an agent's own search) may match the file of a secret, so that
//! what is printed is checked although the call names no such file.

use crate::ir::brace_alternatives;
use crate::pattern::GlobPattern;

/// File names of secrets: those the default policy's `secrets-paths` (its
/// hidden files) and `secret-names` give. The policy is the source: a test
/// fails when one of them has no name here, or a name here is in neither.
/// `.env.*` stands for any suffix, so its usual ones are listed.
const NAMES: &[&str] = &[
    ".env",
    ".env.local",
    ".env.development",
    ".env.production",
    ".envrc",
    ".netrc",
    ".npmrc",
    ".pypirc",
    ".git-credentials",
    ".authinfo",
    ".authinfo.gpg",
    ".pgpass",
    ".my.cnf",
    ".mylogin.cnf",
    ".vault-token",
    ".zsh_history",
    ".bash_history",
    "credentials",
    "id_rsa",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
];
/// Extensions of key files, from `secret-names`, with and without their dot.
const EXTENSIONS: &[&str] = &["pem", "key", "p12", "pfx", ".pem", ".key", ".p12", ".pfx"];
/// A longer filter is not matched, since its braces could make very many
/// names: it counts as one that may name a secret.
const MAX_FILTER: usize = 256;

/// Whether the filter `glob` may match a secret's file, in any letter case, as
/// a whole or in one of its alternatives (`{src/a,id_r*}`). One of only `*`
/// keeps the search as wide as it was, one that leaves names out (`!.e*`) asks
/// for none, and one that says next to nothing of a name (`*.p*`, `*token*`)
/// is no search for such a file.
#[must_use]
pub fn may_name_secret(glob: &str) -> bool {
    if glob.starts_with('!') {
        return false;
    }
    if glob.len() > MAX_FILTER {
        return true;
    }
    let names = brace_alternatives(glob);
    // more alternatives than are read, so they stay in their braces
    let unread = glob.contains('{') && names == [glob] && compiled(glob).is_some();
    unread || may_name_env(glob) || names.iter().any(|name| names_secret(file_name(name)))
}

/// Whether the file filter `glob` says more of a name than `*`.
pub(super) fn names_files(glob: &str) -> bool {
    letters(file_name(glob)) > 0
}

/// Whether `glob` matches `.env`, however little it says.
fn may_name_env(glob: &str) -> bool {
    let matches = |glob: &str| names_files(glob) && matches(file_name(glob), &[".env"]);
    matches(glob) || glob.split(['{', '}', ',']).any(matches)
}

/// Whether the name filter `name`, without braces, says enough of a secret's
/// name and matches it.
fn names_secret(name: &str) -> bool {
    let rest = name.trim_start_matches('*');
    let any_start = rest.len() < name.len();
    let said = rest.strip_prefix('.').filter(|_| any_start).unwrap_or(rest);
    if letters(said) < 2 {
        return false;
    }
    if any_start && name.ends_with('*') && !rest.starts_with('.') {
        // `*login*` looks for a word, `*id_rsa*` for the file
        let word = rest.trim_end_matches('*');
        return NAMES
            .iter()
            .any(|secret| word.eq_ignore_ascii_case(secret.trim_start_matches('.')));
    }
    // `server.pem`, `*.pe?`, `*key`
    let ends = [name.rsplit_once('.'), name.rsplit_once('*')];
    let is_key = |end: &str| letters(end) > 1 && matches(end, EXTENSIONS);
    matches(name, NAMES) || ends.into_iter().flatten().any(|(_, end)| is_key(end))
}

fn matches(glob: &str, names: &[&str]) -> bool {
    compiled(glob).is_some_and(|glob| names.iter().any(|name| glob.is_match(name)))
}

fn compiled(glob: &str) -> Option<GlobPattern> {
    GlobPattern::compile(glob, true).ok()
}

/// How much `glob` says besides `*`.
fn letters(glob: &str) -> usize {
    glob.chars().filter(|c| *c != '*').count()
}

fn file_name(glob: &str) -> &str {
    glob.rsplit('/').next().unwrap_or(glob)
}

#[cfg(test)]
mod tests {
    use super::{EXTENSIONS, MAX_FILTER, NAMES, may_name_secret};
    use crate::ir::brace_alternatives;
    use crate::pattern::GlobPattern;
    use crate::{DEFAULT_POLICY, Policy};

    /// The file names the two rules of the default policy give, as globs.
    fn in_the_policy() -> Vec<String> {
        let policy = Policy::parse(DEFAULT_POLICY).unwrap();
        let hidden = policy
            .deny
            .iter()
            .filter(|group| group.id == "secrets-paths");
        let hidden = hidden
            .flat_map(|group| &group.fs_read)
            .filter(|path| !path.starts_with('!'))
            .filter_map(|path| path.rsplit('/').next())
            .filter(|name| name.starts_with('.'));
        let named = policy
            .review
            .iter()
            .filter(|group| group.id == "secret-names");
        let named = named
            .flat_map(|group| &group.shell)
            .filter_map(|line| line.strip_prefix("@unknown-path *"))
            // public keys are no secret
            .filter(|name| name.strip_suffix(".pub").is_none());
        let globs: Vec<String> = hidden.chain(named).flat_map(brace_alternatives).collect();
        assert!(globs.len() > NAMES.len(), "{globs:?}");
        globs
    }

    #[test]
    fn the_names_are_the_default_policy_s() {
        let globs = in_the_policy();
        let matches =
            |glob: &str, name: &str| GlobPattern::compile(glob, false).unwrap().is_match(name);
        let here: Vec<String> = NAMES
            .iter()
            .map(|name| (*name).to_owned())
            .chain(
                EXTENSIONS
                    .iter()
                    .map(|end| format!(".{}", end.trim_start_matches('.'))),
            )
            .collect();
        for glob in &globs {
            assert!(here.iter().any(|name| matches(glob, name)), "{glob}");
        }
        for name in &here {
            assert!(globs.iter().any(|glob| matches(glob, name)), "{name}");
        }
    }

    #[test]
    fn filters_that_may_match_a_secret() {
        for glob in [
            ".e*",
            "**/.en?",
            "{.e*,*.ts}",
            "{src/a,.e*}",
            ".E*",
            "*.*",
            "id_r*",
            "ID_R*",
            "id_rsa",
            "**/id_*",
            "*id_rsa*",
            "*_rsa",
            "*.pem",
            "server*.pem",
            "certs/*.key",
            "*.pe?",
            "*key",
            "*[.]pem",
            "*.{ts,pem}",
            "{*.ts,*.p12}",
            "*.{tar.gz,pem}",
            ".npm*",
            "*npmrc",
            ".npmrc",
            "*.npm*",
            "*.local",
            "*.loc*",
            ".env.*",
            "*.env.*",
            "*.production",
            "cred*",
            ".pg*",
            ".*",
            "*rc",
        ] {
            assert!(may_name_secret(glob), "{glob}");
        }
        assert!(may_name_secret(&"a".repeat(MAX_FILTER + 1)));
        assert!(may_name_secret(&format!("{}x", "{a,b}".repeat(8))));
        assert!(may_name_secret(&"{a}".repeat(MAX_FILTER)));
    }

    #[test]
    fn ordinary_filters() {
        for glob in [
            "*",
            "**",
            "**/*",
            "*.ts",
            "src/**",
            "*.json",
            "*.{ts,tsx}",
            "**/*.{js,mjs,cjs}",
            "*.py",
            "*.p*",
            "*.c*",
            "*.k*",
            "*.md",
            "*.lock",
            "*.log",
            "*.toml",
            "*.y*ml",
            "*.yaml",
            "*.cs",
            "*.config.*",
            "*.test.*",
            "*.d.ts",
            "index.*",
            "server.*",
            "*login*",
            "*token*",
            "*auth*",
            "*pass*",
            "*credential*",
            "*local*",
            "*id_*",
            "*_test.go",
            "test_*",
            "Makefile",
            ".github/**",
            ".eslintrc*",
            ".prettierrc*",
            ".gitignore",
            "*.example",
            "*.pub",
            "*.sh",
            "package*.json",
            "tsconfig*.json",
            "Dockerfile*",
            "*.env.example",
            "!.e*",
            "!*.pem",
            "",
        ] {
            assert!(!may_name_secret(glob), "{glob}");
        }
    }
}
