#!/usr/bin/env python3
"""Fail when a file holds a hand copy of a fact that spec/facts/ owns (ADR-160).

The facts files are generated from the code (hosts, release, cli, rules) or are the
source themselves (brand, errors). This script reads them and checks the Markdown,
TypeScript, TSX and Astro files git tracks for:

- a count of the whole list of agents ("14 agents", "Fourteen agents": 10 or more;
  a smaller number names a part of it) that is not hosts.json's `count`, outside
  fenced code blocks (Markdown and Astro);
- an `openmoat ...` or `moat ...` code span naming a subcommand or flag cli.json
  does not have;
- an openmoat.dev hostname in TypeScript, TSX or Astro outside the facts files and
  HOSTNAME_ALLOWED;
- a `rule:` or `rules:` literal in the console's sources that rules.json does not
  have (team and repository rules, `team:...` and `repo:...`, are the person's own);
- commands that are wrong wherever they appear: `cloud enrol ... && ... doctor
  --accept` on one line, `team keygen`, an openmoat.dev `/device` page.

It also reads every text file git tracks, of any kind, for a screen id of the private
design files (`F-<chapter>-<screen>`): code, tests and docs describe the screen itself.

Accepted ADRs, CHANGELOG.md and its fragments are history and are not checked (the
screen-id check reads the ADRs too). A line that must name something else on purpose
ends with `check-facts: ignore`.

    python3 scripts/ci/check-facts.py
"""

import json
import re
import shlex
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FACTS = ROOT / "spec" / "facts"

EXTENSIONS = (".md", ".ts", ".tsx", ".astro")
SKIPPED = ("docs/adr/", "CHANGELOG.md", "changelog.d/", "spec/", "node_modules/")
IGNORE = "check-facts: ignore"

# Files that may name an openmoat.dev host in code. Keep this short: a reader should
# import @openmoat/facts/brand.json instead.
HOSTNAME_ALLOWED = ()

NUMBER_WORDS = {
    word: n
    for n, word in enumerate(
        "zero one two three four five six seven eight nine ten eleven twelve thirteen "
        "fourteen fifteen sixteen seventeen eighteen nineteen twenty".split()
    )
}
# Counts from here up name the whole list of agents; smaller ones name a part of it.
WHOLE_LIST = 10
AGENT_COUNT = re.compile(r"\b(\d+|" + "|".join(NUMBER_WORDS) + r")\s+agents\b", re.IGNORECASE)
CODE_SPAN = re.compile(r"`((?:openmoat|moat) [^`\n]*)`")
HOSTNAME = re.compile(r"\b(?:[a-z0-9-]+\.)*openmoat\.dev\b")
RULE_FIELD = re.compile(r"\brules?\s*:\s*(\[[^\]\n]*\]|'[^'\n]*'|\"[^\"\n]*\")")
RULE_SHAPE = re.compile(r"^[a-z0-9]+(?:[-.][a-z0-9]+)*$")
QUOTED = re.compile(r"'([^']*)'|\"([^\"]*)\"")
BANNED = (
    (
        re.compile(r"cloud enrol\b[^\n]*&&[^\n]*doctor --accept"),
        "enrolment and `doctor --accept` are two steps a person runs one after the other",
    ),
    (re.compile(r"\bteam keygen\b"), "there is no `team keygen` command"),
    (
        re.compile(r"openmoat\.dev/device\b"),
        "the device page's address is Cloud's to give (verification_uri), never written here",
    ),
)
SHELL_STOPS = {"|", "||", "&&", ";", ">", ">>", "<", "2>&1", "&"}
# A screen id of the private design files: the letter F, a chapter and a screen number.
DESIGN_ID = re.compile(r"\bF-\d+-\d+\b")
DESIGN_ID_SKIPPED = ("CHANGELOG.md", "changelog.d/")


def load(name):
    return json.loads((FACTS / name).read_text(encoding="utf-8"))


def all_tracked_files():
    out = subprocess.run(
        ["git", "-C", str(ROOT), "ls-files", "-z"], check=True, capture_output=True
    ).stdout.decode("utf-8")
    return [name for name in out.split("\0") if name]


def tracked_files():
    for name in all_tracked_files():
        if name.endswith(EXTENSIONS) and not name.startswith(SKIPPED):
            yield name


def check_design_ids(text):
    """(line number, problem) for each screen id of the design files in `text`."""
    problems = []
    for number, line in enumerate(text.splitlines(), 1):
        if IGNORE in line:
            continue
        for match in DESIGN_ID.finditer(line):
            problems.append(
                (number, f"'{match.group(0)}' is a design screen id: describe the screen instead")
            )
    return problems


def design_id_failures():
    """Every screen id of the design files in a tracked text file, as `file:line: problem`."""
    failures = []
    for name in all_tracked_files():
        if name.startswith(DESIGN_ID_SKIPPED):
            continue
        try:
            text = (ROOT / name).read_text(encoding="utf-8")
        except (UnicodeDecodeError, FileNotFoundError, IsADirectoryError):
            continue  # a binary file, or one deleted but not yet staged
        failures += [f"{name}:{n}: {p}" for n, p in check_design_ids(text)]
    return failures


def prose_lines(text):
    """(line number, line) outside fenced code blocks."""
    fenced = False
    for number, line in enumerate(text.splitlines(), 1):
        if line.lstrip().startswith(("```", "~~~")):
            fenced = not fenced
            continue
        if not fenced:
            yield number, line


def count_value(token):
    return int(token) if token.isdigit() else NUMBER_WORDS[token.lower()]


def check_counts(text, count):
    problems = []
    for number, line in prose_lines(text):
        if IGNORE in line:
            continue
        for match in AGENT_COUNT.finditer(line):
            value = count_value(match.group(1))
            # A smaller number is a part of the list ("three agents get no command").
            if value >= WHOLE_LIST and value != count:
                problems.append(
                    (number, f"'{match.group(0)}': hosts.json counts {count} agents")
                )
    return problems


class Grammar:
    """cli.json as command paths, each with its flags and whether it takes words."""

    def __init__(self, cli):
        self.commands = {}
        for command in cli["commands"]:
            names = [command["path"]]
            parent = command["path"].rsplit(" ", 1)[0] if " " in command["path"] else None
            for alias in command.get("aliases", []):
                if parent:
                    names.append(f"{parent} {alias}")
            for name in names:
                self.commands[name] = command
        self.children = {}
        for path in self.commands:
            if " " in path:
                parent, leaf = path.rsplit(" ", 1)
                self.children.setdefault(parent, set()).add(leaf)

    def check(self, span):
        """None when `span` names a known command and flags, else what is wrong."""
        words = shell_words(span)
        path = "openmoat"
        at = 1
        while at < len(words) and words[at] in self.children.get(path, ()):
            path = f"{path} {words[at]}"
            at += 1
        command = self.commands[path]
        for word in words[at:]:
            # `--` ends the options: what follows is another program's (`openmoat run -- sh -c`).
            if word in SHELL_STOPS or word == "--":
                break
            problem = self.word(path, command, word.rstrip(";"))
            if problem or word.endswith(";"):
                return problem
        return None

    def word(self, path, command, word):
        """What is wrong with one word after the command path, or None."""
        if placeholder(word) or not word:
            return None
        if not word.startswith("-") or word == "-":
            if not command["positionals"] and self.children.get(path):
                return f"`{path}` has no subcommand `{word}`"
            return None
        flag = word.split("=", 1)[0].rstrip(",.:)")
        if flag not in command["flags"]:
            return f"`{path}` has no flag `{flag}`"
        return None


def shell_words(span):
    """`span` split as a shell would, quotes kept together; plain split if unbalanced."""
    try:
        return shlex.split(span)
    except ValueError:
        return span.split()


# A word with one of these stands for something rather than naming it: `<agent-id>`,
# `…`, `${x}`, or alternatives and paths (`accept/wrap/unwrap`, `./policy.yaml`).
PLACEHOLDER_MARKS = ("<", ">", "…", "...", "${", "[", "]", "{", "}", "*", "$", "|", "/")


def placeholder(word):
    """Whether `word` stands for something rather than naming it (`<agent-id>`, `…`)."""
    return any(mark in word for mark in PLACEHOLDER_MARKS)


def check_spans(text, grammar):
    problems = []
    for number, line in enumerate(text.splitlines(), 1):
        if IGNORE in line:
            continue
        for match in CODE_SPAN.finditer(line):
            problem = grammar.check(match.group(1))
            if problem:
                problems.append((number, problem))
    return problems


def check_hostnames(text):
    problems = []
    for number, line in enumerate(text.splitlines(), 1):
        if IGNORE in line:
            continue
        for match in HOSTNAME.finditer(line):
            problems.append(
                (number, f"'{match.group(0)}': import it from @openmoat/facts/brand.json")
            )
    return problems


def check_rules(text, rule_ids):
    problems = []
    for number, line in enumerate(text.splitlines(), 1):
        if IGNORE in line:
            continue
        for match in RULE_FIELD.finditer(line):
            for quoted in QUOTED.finditer(match.group(1)):
                value = quoted.group(1) if quoted.group(1) is not None else quoted.group(2)
                if RULE_SHAPE.match(value) and value not in rule_ids:
                    problems.append((number, f"rule id '{value}' is not in rules.json"))
    return problems


def check_banned(text):
    problems = []
    for number, line in enumerate(text.splitlines(), 1):
        if IGNORE in line:
            continue
        for pattern, why in BANNED:
            if pattern.search(line):
                problems.append((number, why))
    return problems


def check_file(name, text, facts):
    problems = check_banned(text) + check_spans(text, facts["grammar"])
    if name.endswith((".md", ".astro")):
        problems += check_counts(text, facts["count"])
    if name.endswith((".ts", ".tsx", ".astro")) and name not in HOSTNAME_ALLOWED:
        problems += check_hostnames(text)
    if name.startswith("packages/console/src/"):
        problems += check_rules(text, facts["rule_ids"])
    return problems


def load_facts():
    return {
        "count": load("hosts.json")["count"],
        "grammar": Grammar(load("cli.json")),
        "rule_ids": {rule["id"] for rule in load("rules.json")["rules"]},
    }


def main():
    facts = load_facts()
    failures = []
    for name in tracked_files():
        text = (ROOT / name).read_text(encoding="utf-8")
        for number, problem in check_file(name, text, facts):
            failures.append(f"{name}:{number}: {problem}")
    failures += design_id_failures()
    if failures:
        print("\n".join(failures))
        print(f"\n{len(failures)} hand-copied fact(s); see ADR-160 and spec/facts/.")
        return 1
    print("facts ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
