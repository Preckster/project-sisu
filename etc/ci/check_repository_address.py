# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fails when the address that the repository had before it moved comes back (issue #1103).

GitHub forwards the old address today, so nothing else would notice: a program or a manifest that
names it works until somebody else makes a repository of that name. The repository is
`preck-dev/project-sisu`.

History keeps the address it had. That is:

- the records under RECORDS (decisions, designs with their results, measurements);
- in Markdown, a link to a numbered issue, pull request or run;
- the sentences in OBSERVED, which say what a command printed at the time.

Usage, from anywhere in a checkout (the files that git tracks are read):
    python3 etc/ci/check_repository_address.py
    python3 etc/ci/check_repository_address.py --self-test
"""

import os
import re
import subprocess
import sys

# Put together, so that this file does not name it.
OLD = "Preckster" + "/project-sisu"
NEW = "preck-dev/project-sisu"

# The old owner and name, also as a part of a query (`%2F`) and in any case of letters.
OWNER, NAME = OLD.split("/")
PATTERN = f"{OWNER}(/|%2F){NAME}"
FOUND = re.compile(PATTERN, re.I)

RECORDS = ("docs/decisions/", "docs/design/", "docs/measurements/")

HISTORY_LINK = re.compile(rf"github\.com/{OLD}/(issues|pull|actions/runs)/[0-9]+", re.I)

# (file, words of one line). Only these words are excused: the address a second time on the line
# is not. An entry that no line holds any more fails the check, so that the list does not grow old.
OBSERVED = (
    ("CONTRIBUTING.md", f"chose `{OLD}`"),
    ("CONTRIBUTING.md", f"gh repo set-default {OLD}`, the same clone chose"),
    ("CONTRIBUTING.md", f"https://github.com/{OLD}/compare` redirects"),
    ("docs/checks/servo-upstream.md", f'gh api "repos/{OLD}/actions/runs?branch=servo-upstream"'),
    ("docs/checks/branch-protection.md", f"read with `gh api repos/{OLD}/rulesets`"),
)


def mistakes(lines: list[tuple[str, int, str]], observed=OBSERVED) -> list[str]:
    """What is wrong with the lines, each (file, number, text), that hold the old address."""
    wrong = []
    used = set()
    for path, number, text in lines:
        if path.startswith(RECORDS):
            continue
        rest = text
        for entry in observed:
            if entry[0] == path and entry[1] in rest:
                rest = rest.replace(entry[1], "", 1)
                used.add(entry)
        if path.endswith(".md"):
            rest = HISTORY_LINK.sub("", rest)
        if FOUND.search(rest):
            wrong.append(f"{path}:{number}: names {OLD}; the repository is {NEW}")
    for entry in observed:
        if entry not in used:
            wrong.append(f"{entry[0]}: no line holds `{entry[1]}` any more: take it out of OBSERVED")
    return wrong


def lines_of_the_checkout(root: str) -> list[tuple[str, int, str]]:
    """Every line of a tracked text file that holds the old address."""
    command = ["git", "-C", root, "grep", "--full-name", "-z", "-n", "-I", "-i", "-E", PATTERN]
    done = subprocess.run(command, capture_output=True, text=True, encoding="utf-8", errors="replace")
    # 1 says that nothing was found.
    if done.returncode not in (0, 1):
        raise SystemExit(f"git grep failed (exit {done.returncode}): {done.stderr}")
    lines = []
    for record in done.stdout.split("\n"):
        if record:
            path, number, text = record.split("\0", 2)
            lines.append((path, int(number), text))
    return lines


def self_test() -> int:
    link = f"https://github.com/{OLD}"

    def fails(path: str, text: str) -> bool:
        return bool(mistakes([(path, 1, text)], observed=()))

    # A program, a manifest, a workflow and a document that is in use, in other spellings too.
    for path, text in (
        ("preck/shell/src/cli.rs", f"Source code: {link}"),
        ("preck/js/Cargo.toml", f'repository = "{link}"'),
        (".github/workflows/build-windows.yml", f"Built from {link.lower()}"),
        ("etc/about.hbs", f'<a href="{link}/blob/dev/docs/licences-native.md">'),
        ("SECURITY.md", f"[direct link]({link}/security/advisories/new)"),
        ("docs/releasing.md", f"repo={OLD}"),
        ("docs/shell.md", f"{link}/issues/new"),
        ("a.py", f"q={OWNER}%2F{NAME}"),
        # A link to history is excused in Markdown only, and does not excuse what else is on the line.
        ("preck/shell/src/lib.rs", f"// {link}/issues/12"),
        ("docs/checks.md", f"[#12]({link}/issues/12), at {link}"),
    ):
        assert fails(path, text), f"{path}: {text}"
    for path, text in (
        ("docs/checks.md", f"[#12]({link}/issues/12) and {link}/pull/3, {link}/actions/runs/45/job/6"),
        ("docs/decisions/0001-x.md", f"git clone {link}"),
        ("docs/design/x/results/environment.txt", OLD),
        ("docs/measurements/x.md", OLD),
    ):
        assert not fails(path, text), f"{path}: {text}"
    entry = ("a.md", f"chose `{OLD}`")
    said = f"it chose `{OLD}`."
    assert mistakes([("a.md", 1, said)], observed=(entry,)) == []
    assert mistakes([("a.md", 1, f"{said} {link}")], observed=(entry,)) != []
    assert mistakes([("b.md", 1, said)], observed=(entry,)) != []
    assert any("any more" in problem for problem in mistakes([], observed=(entry,)))
    print("check_repository_address.py self-test: ok")
    return 0


def main(arguments: list[str]) -> int:
    if arguments == ["--self-test"]:
        return self_test()
    if arguments:
        print(__doc__, file=sys.stderr)
        return 2
    root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    wrong = mistakes(lines_of_the_checkout(root))
    for problem in wrong:
        print(problem, file=sys.stderr)
    if wrong:
        return 1
    print("repository address: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
