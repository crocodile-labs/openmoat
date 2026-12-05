#!/usr/bin/env python3
"""Fail unless every commit of a pull request is signed off by its author (ADR-159).

Each commit between BASE and HEAD, merges left out, must carry a trailer line
`Signed-off-by: <author name> <<author e-mail>>` matching the commit's author, as
`git commit -s` writes it (CONTRIBUTING.md, "Developer Certificate of Origin"). It reads
only the local repository: no network, no token.

A bot's commits carry no sign-off: the certificate is a person's. A commit is exempt only
when both hold, so a contributor cannot skip the check by naming a bot as author:
- the pull request was opened by that bot (`PR_AUTHOR`, which GitHub sets from the account
  that opened it, not from anything in the commits), and
- the commit's author is that bot's exact name and e-mail.

    PR_AUTHOR=<login> python3 scripts/ci/dco-check.py <base-sha> <head-sha>
"""

import os

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SIGN_OFF = re.compile(r"^Signed-off-by:\s*(.+?)\s*<([^<>\s]+)>\s*$", re.M)
FIX = "Add it with `git rebase --signoff <base>` and `git push --force-with-lease`."
# Bots whose pull requests need no sign-off: login -> (author name, author e-mail).
BOTS = {
    "dependabot[bot]": ("dependabot[bot]", "49699333+dependabot[bot]@users.noreply.github.com"),
}


def exempt(pr_author, author_name, author_email):
    """Whether a commit is a bot's own, in a pull request that bot opened."""
    bot = BOTS.get(pr_author or "")
    return bot is not None and author_name.strip() == bot[0] and author_email.strip().lower() == bot[1]


def signed_off(author_name, author_email, message):
    """Whether `message` has a sign-off by the author (e-mail compared without case)."""
    for name, email in SIGN_OFF.findall(message):
        if name.strip() == author_name.strip() and email.lower() == author_email.strip().lower():
            return True
    return False


def commits(base, head):
    """(sha, author name, author e-mail, message) of each non-merge commit in base..head."""
    out = subprocess.run(
        ["git", "-C", str(ROOT), "log", "--no-merges", "--format=%H%x00%an%x00%ae%x00%B%x1e", f"{base}..{head}"],
        check=True,
        capture_output=True,
    ).stdout.decode("utf-8", "replace")
    for record in out.split("\x1e"):
        record = record.strip("\n")
        if record:
            sha, name, email, message = record.split("\x00", 3)
            yield sha, name, email, message


def main(argv):
    if len(argv) != 3:
        print(__doc__.strip().splitlines()[-1].strip(), file=sys.stderr)
        return 64
    pr_author = os.environ.get("PR_AUTHOR", "")
    missing = [
        f"{sha[:12]} by {name} <{email}>: no 'Signed-off-by: {name} <{email}>'"
        for sha, name, email, message in commits(argv[1], argv[2])
        if not signed_off(name, email, message) and not exempt(pr_author, name, email)
    ]
    if missing:
        print("\n".join(missing))
        print(f"\n{len(missing)} commit(s) without the author's sign-off. {FIX}")
        return 1
    print("every commit is signed off by its author")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
