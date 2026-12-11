# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fails when a document of the project claims more of screen readers than is true, or when the
honest statement is not where the project describes itself.

Usage: python3 etc/ci/check_accessibility_claims.py [--self-test] [root of the checkout]

While pages cannot be read or filled in with a screen reader (levels 3 and 4 of section 8 of
docs/design/accessibility-page-content.md), no document of the project may say that pages are
"screen-reader ready" or "accessible", or that they work with a named screen reader (issue #159).
The script does two things:

1. It reads the documents and the source that the project wrote itself (the README, the roadmap,
   `docs/`, `preck/`, `etc/` and `.github/`, not Servo's own pages and not the licence texts) and
   looks for the three claims: "screen-reader ready", the word "accessible", and "works with"
   followed by the name of a screen reader. A place where one of them is found must be covered by a
   line of `etc/ci/accessibility_claims_allowed.txt`, which names the file, the words of the line
   and why that use is not a claim about pages (a quotation, the title of someone else's issue,
   the sentence that says the claim would be untrue). A new use fails until it is argued for, and
   a line of the list that covers nothing any more fails, so the list shrinks with the text.
2. It reads the statement of what works, the paragraph that section 8 of that document gives, and
   fails if it is not word for word in each place that describes the project (the README,
   docs/shell.md and docs/design/accessibility-route.md), or if the note that is read at each
   monthly merge (the head of the expected file of the page census, which says to revise the
   statement against it) does not name each of those places.

`--self-test` tries both on made-up input, so that a change that stops the script seeing what it
looks for is noticed.
"""

import re
import subprocess
import sys
from pathlib import Path

ALLOWED = "etc/ci/accessibility_claims_allowed.txt"
SOURCE = "docs/design/accessibility-page-content.md"
# The places where the project describes itself, and the paragraph has to be in each.
PLACES = ["README.md", "docs/shell.md", "docs/design/accessibility-route.md"]
# The note that a monthly merge reads: the head of the expected file of issue #158, which names the
# places where the statement is, so that whoever reads the lines that changed revises it too.
NOTE = "docs/design/accessibility-page-content/census/expected-tree.txt"
# What counts as the project's own words. Servo's pages and sources are not ours, and the texts of
# other people's licences say what they say.
ROOTS = ["README.md", "ROADMAP.md", "CONTRIBUTING.md", "SECURITY.md", "docs/", "preck/", "etc/", ".github/"]
LEFT_OUT = ["docs/third-party-licences/", ALLOWED, "etc/ci/check_accessibility_claims.py"]
EXTENSIONS = {".md", ".txt", ".rs", ".html", ".toml", ".yml", ".yaml", ".py", ".ps1", ".sh", ".csv", ".json", ""}

CLAIMS = [
    ("screen-reader ready", re.compile(r"screen[- ]?reader[- ]?ready", re.IGNORECASE)),
    ("accessible", re.compile(r"\baccessible\b", re.IGNORECASE)),
    ("works with a screen reader", re.compile(r"\bworks? with (NVDA|JAWS|Narrator|VoiceOver|Orca)\b", re.IGNORECASE)),
]


def own_files(root: Path) -> dict[str, str]:
    """The text of every file the project wrote itself, by path from the root."""
    listed = subprocess.run(["git", "ls-files"], cwd=root, capture_output=True, text=True, check=False)
    if listed.returncode == 0:
        names = listed.stdout.splitlines()
    else:
        names = [str(path.relative_to(root)) for path in root.rglob("*") if path.is_file() and ".git" not in path.parts]
    files: dict[str, str] = {}
    for name in names:
        if not any(name == r or (r.endswith("/") and name.startswith(r)) for r in ROOTS):
            continue
        if any(name == left or (left.endswith("/") and name.startswith(left)) for left in LEFT_OUT):
            continue
        if Path(name).suffix.lower() not in EXTENSIONS:
            continue
        try:
            files[name] = (root / name).read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
    return files


def read_allowed(text: str) -> list[tuple[str, str, str]]:
    """The lines of the list: file, words of the line, why. Lines that start with # are comments."""
    entries: list[tuple[str, str, str]] = []
    for line in text.splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        parts = [part.strip() for part in line.split("|", 2)]
        if len(parts) != 3 or not all(parts):
            raise ValueError(f"{ALLOWED}: a line needs `file | words of the line | why`: {line!r}")
        entries.append((parts[0], parts[1], parts[2]))
    return entries


def look_for_claims(files: dict[str, str], allowed: list[tuple[str, str, str]]) -> list[str]:
    problems: list[str] = []
    used = [False] * len(allowed)
    for name, text in sorted(files.items()):
        for number, line in enumerate(text.splitlines(), start=1):
            for claim, pattern in CLAIMS:
                if not pattern.search(line):
                    continue
                covering = [i for i, (path, words, _) in enumerate(allowed) if path == name and words in line]
                for i in covering:
                    used[i] = True
                if not covering:
                    problems.append(
                        f'{name}:{number}: "{claim}": {line.strip()[:140]}\n'
                        f"    A claim about pages that is not true yet. Say what the statement of section 8 says "
                        f"({SOURCE}), or, if this is a quotation or something that is not a claim about pages, "
                        f"add a line to {ALLOWED}."
                    )
    for i, (path, words, _) in enumerate(allowed):
        if not used[i]:
            problems.append(f"{ALLOWED}: the line for {path} ({words!r}) covers nothing any more: take it out.")
    return problems


def squash(text: str) -> str:
    """The words, with the marks of a quotation and the breaks of lines taken out."""
    text = re.sub(r"(?m)^\s*>\s?", "", text)
    return re.sub(r"\s+", " ", text).strip()


def statement(source: str) -> str | None:
    """The paragraph that section 8 offers: the quotation after 'without overstating:'."""
    lines = source.splitlines()
    for index, line in enumerate(lines):
        if line.startswith("Until levels 3 and 4 hold") and line.rstrip().endswith(":"):
            quoted: list[str] = []
            for after in lines[index + 1 :]:
                if after.startswith(">"):
                    quoted.append(after)
                elif quoted:
                    break
            return squash("\n".join(quoted)) or None
    return None


def look_for_statement(files: dict[str, str]) -> list[str]:
    source = files.get(SOURCE)
    if source is None:
        return [f"{SOURCE} is missing: it holds the statement of what works (section 8)."]
    words = statement(source)
    if words is None:
        return [f"{SOURCE}: the statement after 'Until levels 3 and 4 hold ... without overstating:' was not found."]
    problems: list[str] = []
    for place in PLACES:
        text = files.get(place)
        if text is None:
            problems.append(f"{place} is missing: the statement of what works belongs there.")
        elif words not in squash(text):
            problems.append(
                f"{place}: the statement of what works is not there word for word. It is the paragraph of section 8 "
                f"in {SOURCE}:\n    {words}"
            )
    note = files.get(NOTE)
    if note is None:
        problems.append(f"{NOTE} is missing: its head is the note that a monthly merge reads.")
    else:
        head = "\n".join(line for line in note.splitlines() if line.startswith("#"))
        for place in PLACES + [SOURCE]:
            if place not in head:
                problems.append(
                    f"{NOTE}: the note for the monthly merge does not name {place}, where the statement is."
                )
    return problems


def check(files: dict[str, str], allowed_text: str) -> list[str]:
    try:
        allowed = read_allowed(allowed_text)
    except ValueError as error:
        return [str(error)]
    return look_for_claims(files, allowed) + look_for_statement(files)


def self_test() -> int:
    sentence = "Pages give headings and links. Nobody has tested it."
    source = (
        "Until levels 3 and 4 hold, the claim would be untrue. What can be said today without overstating:\n\n"
        f"> {sentence.split('. ')[0]}.\n> {sentence.split('. ')[1]}\n\nNext.\n"
    )
    places = {place: f"Text.\n\n> {sentence}\n" for place in PLACES}
    note = "# The tree.\n# Revise the statement in " + ", ".join(PLACES + [SOURCE]) + ".\nWindow\n"
    good = {SOURCE: source, NOTE: note, **places}
    allowed = "# comment\n"
    wrong = 0

    def expect(name: str, files: dict[str, str], allowed_text: str, fails: bool, mention: str = "") -> None:
        nonlocal wrong
        problems = check(files, allowed_text)
        found = bool(problems) and (mention in "\n".join(problems))
        if fails and not found:
            print(f"WRONG {name}: not noticed ({problems[:1]})")
            wrong += 1
        elif not fails and problems:
            print(f"WRONG {name}: failed, and should not ({problems[:1]})")
            wrong += 1
        else:
            print(f"ok    {name}")

    expect("a good tree", good, allowed, fails=False)
    bad = {**good, "docs/a.md": "The browser is screen-reader ready.\n"}
    expect("the claim in three words", bad, allowed, True, "docs/a.md:1")
    expect(
        "the claim without the hyphen", {**good, "docs/a.md": "Screen reader ready!\n"}, allowed, True, "docs/a.md:1"
    )
    expect("the word accessible", {**good, "docs/a.md": "Pages are accessible.\n"}, allowed, True, "docs/a.md:1")
    expect("works with a named reader", {**good, "docs/a.md": "It works with NVDA.\n"}, allowed, True, "docs/a.md:1")
    expect("inaccessible is another word", {**good, "docs/a.md": "Pages are inaccessible.\n"}, allowed, False)
    covered = "docs/a.md | Pages are accessible | a quotation\n"
    expect("a use that the list covers", {**good, "docs/a.md": "Pages are accessible.\n"}, covered, False)
    expect("a line of the list that covers nothing", good, covered, True, "covers nothing")
    expect("a line of the list without a reason", good, "docs/a.md | words\n", True, "needs `file")
    changed = {**good, "README.md": "Text.\n\n> Pages give headings and links. Everybody has tested it.\n"}
    expect("a changed statement", changed, allowed, True, "README.md: the statement")
    expect(
        "a missing statement", {**good, "docs/shell.md": "Nothing.\n"}, allowed, True, "docs/shell.md: the statement"
    )
    expect("a note that does not name a place", {**good, NOTE: "# The tree.\nWindow\n"}, allowed, True, "does not name")
    wrapped = {**good, "README.md": "> Pages give headings and links.\n> Nobody has\n> tested it.\n"}
    expect("the statement on lines of another length", wrapped, allowed, False)
    if wrong:
        print(f"check_accessibility_claims.py --self-test: {wrong} case(s) went wrong.")
        return 1
    print("check_accessibility_claims.py --self-test: every case was noticed, or passed, as it should.")
    return 0


def main(arguments: list[str]) -> int:
    if "--self-test" in arguments:
        return self_test()
    paths = [argument for argument in arguments if not argument.startswith("-")]
    root = Path(paths[0]) if paths else Path(__file__).resolve().parents[2]
    try:
        allowed_text = (root / ALLOWED).read_text(encoding="utf-8")
    except OSError as error:
        print(f"check_accessibility_claims.py: {ALLOWED} could not be read: {error}")
        return 1
    files = own_files(root)
    problems = check(files, allowed_text)
    if problems:
        print(f"check_accessibility_claims.py: {len(problems)} problem(s):")
        for problem in problems:
            print(f"  {problem}")
        return 1
    print(
        f"check_accessibility_claims.py: {len(files)} files read; no claim of screen-reader readiness or of "
        f"accessibility of pages outside {ALLOWED}, and the statement of what works is in {', '.join(PLACES)}."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
