"""Tests for check-facts.py: each check finds the hand copy it is for and leaves the
rest alone. Runs with `python3 -m unittest discover -s scripts/ci -p 'test_check_facts.py'`.
"""

import importlib.util
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location(
    "check_facts", Path(__file__).resolve().parent / "check-facts.py"
)
check_facts = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(check_facts)

CLI = {
    "commands": [
        {"path": "openmoat", "aliases": [], "flags": ["--help", "--version"], "positionals": []},
        {"path": "openmoat doctor", "aliases": [], "flags": ["--accept", "--help"], "positionals": []},
        {"path": "openmoat team", "aliases": [], "flags": ["--help"], "positionals": []},
        {"path": "openmoat team join", "aliases": ["j"], "flags": ["--help"], "positionals": ["url"]},
        {"path": "openmoat why", "aliases": [], "flags": ["--last", "--help"], "positionals": ["id"]},
    ]
}
FACTS = {
    "count": 14,
    "grammar": check_facts.Grammar(CLI),
    "rule_ids": {"secrets-paths", "default", "default.net"},
}


def problems(name, text):
    return [p for _, p in check_facts.check_file(name, text, FACTS)]


class Counts(unittest.TestCase):
    def test_a_wrong_count_fails_in_words_or_digits(self):
        self.assertEqual(len(problems("README.md", "Fifteen agents on macOS.\n")), 1)
        self.assertEqual(len(problems("docs/X.md", "all 13 agents' payloads\n")), 1)

    def test_the_right_count_passes(self):
        self.assertEqual(problems("README.md", "Fourteen agents, and all 14 agents.\n"), [])

    def test_a_part_of_the_list_passes(self):
        self.assertEqual(problems("docs/X.md", "Three agents get no command; eight agents' folders.\n"), [])

    def test_code_blocks_and_ignored_lines_pass(self):
        text = "```\nfound 3 agents\n```\n3 agents here check-facts: ignore\n"
        self.assertEqual(problems("README.md", text), [])

    def test_typescript_counts_are_not_checked(self):
        self.assertEqual(problems("packages/x/src/a.ts", "'found 3 agents'\n"), [])


class Spans(unittest.TestCase):
    def test_known_commands_and_flags_pass(self):
        text = "Run `openmoat doctor --accept`, `moat why --last`, `openmoat team j <url>`.\n"
        self.assertEqual(problems("docs/X.md", text), [])

    def test_an_unknown_flag_fails(self):
        self.assertEqual(
            problems("docs/X.md", "`openmoat doctor --fix`\n"),
            ["`openmoat doctor` has no flag `--fix`"],
        )

    def test_an_unknown_subcommand_fails(self):
        self.assertEqual(
            problems("docs/X.md", "`openmoat team keyring`\n"),
            ["`openmoat team` has no subcommand `keyring`"],
        )

    def test_placeholders_values_and_pipes_pass(self):
        text = "`openmoat why <id>` and `openmoat why --last | less --foo` and `openmoat why --last=1`\n"
        self.assertEqual(problems("docs/X.md", text), [])

    def test_spans_in_typescript_are_checked(self):
        self.assertEqual(len(problems("packages/console/src/m.ts", "'run `openmoat doctor --nope`'\n")), 1)


class Hostnames(unittest.TestCase):
    def test_a_hostname_in_typescript_fails(self):
        self.assertEqual(len(problems("packages/console/src/a.tsx", "href: 'https://openmoat.dev/docs/'\n")), 1)
        self.assertEqual(len(problems("packages/console/src/a.ts", "'app.openmoat.dev'\n")), 1)

    def test_a_hostname_in_markdown_prose_passes(self):
        self.assertEqual(problems("docs/X.md", "See https://openmoat.dev/docs/.\n"), [])


class Rules(unittest.TestCase):
    def test_an_unknown_rule_id_in_the_console_fails(self):
        self.assertEqual(
            problems("packages/console/src/data/f.ts", "{ rule: 'token-egress' }\n"),
            ["rule id 'token-egress' is not in rules.json"],
        )
        self.assertEqual(len(problems("packages/console/src/data/f.ts", "rules: ['nope-rule']\n")), 1)

    def test_known_ids_team_rules_and_labels_pass(self):
        text = "rule: 'secrets-paths', rules: ['default.net'], rule: 'team:acme:x', rule: 'New rule'\n"
        self.assertEqual(problems("packages/console/src/data/f.ts", text), [])

    def test_rules_outside_the_console_are_not_checked(self):
        self.assertEqual(problems("packages/ui/src/f.ts", "rule: 'whatever-id'\n"), [])


class Banned(unittest.TestCase):
    def test_each_banned_command_fails(self):
        for text in (
            "openmoat cloud enrol acme && openmoat doctor --accept\n",
            "run openmoat team keygen\n",
            "open https://app.openmoat.dev/device\n",
        ):
            self.assertTrue(problems("docs/X.md", text), text)

    def test_two_lines_pass(self):
        text = "openmoat cloud enrol acme\nopenmoat doctor --accept\n"
        self.assertEqual(problems("docs/X.md", text), [])


# Built from parts so this file holds no screen id itself.
SCREEN_ID = "F-" + "5-10"


class DesignIds(unittest.TestCase):
    def test_a_screen_id_fails_anywhere_on_the_line(self):
        for text in (
            f"// the machines list ({SCREEN_ID})\n",
            f"describe('{SCREEN_ID} machines', () => {{\n",
            f"/// {SCREEN_ID}: the token is refused\n",
        ):
            self.assertEqual(len(check_facts.check_design_ids(text)), 1, text)

    def test_other_ids_and_ignored_lines_pass(self):
        text = (
            "ADR-152, CVE-2024-1234, F-35, GHSA-abcd-efgh, ref-1-2\n"
            f"{SCREEN_ID} on purpose check-facts: ignore\n"
        )
        self.assertEqual(check_facts.check_design_ids(text), [])


class Repository(unittest.TestCase):
    def test_the_repository_passes(self):
        facts = check_facts.load_facts()
        failures = []
        for name in check_facts.tracked_files():
            text = (check_facts.ROOT / name).read_text(encoding="utf-8")
            failures += [f"{name}:{n}: {p}" for n, p in check_facts.check_file(name, text, facts)]
        self.assertEqual(failures, [])

    def test_no_tracked_file_names_a_design_screen(self):
        self.assertEqual(check_facts.design_id_failures(), [])


if __name__ == "__main__":
    unittest.main()
