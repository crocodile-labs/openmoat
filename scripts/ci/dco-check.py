#!/usr/bin/env python3
"""Fail unless every commit of a pull request is signed off by its author (ADR-159).

Each commit between BASE and HEAD, merges left out, must carry a trailer line
`Signed-off-by: <author name> <<author e-mail>>` matching the commit's author, as
`git commit -s` writes it (CONTRIBUTING.md, "Developer Certificate of Origin"). It reads
only the local repository: no network, no token.

    python3 scripts/ci/dco-check.py <base-sha> <head-sha>
"""

import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SIGN_OFF = re.compile(r"^Signed-off-by:\s*(.+?)\s*<([^<>\s]+)>\s*$", re.M)
FIX = "Add it with `git rebase --signoff <base>` and `git push --force-with-lease`."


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
    missing = [
        f"{sha[:12]} by {name} <{email}>: no 'Signed-off-by: {name} <{email}>'"
        for sha, name, email, message in commits(argv[1], argv[2])
        if not signed_off(name, email, message)
    ]
    if missing:
        print("\n".join(missing))
        print(f"\n{len(missing)} commit(s) without the author's sign-off. {FIX}")
        return 1
    print("every commit is signed off by its author")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
