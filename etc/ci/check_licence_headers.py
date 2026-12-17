# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fails when a file of ours has no licence header.

Usage: python3 etc/ci/check_licence_headers.py [--self-test] [--upstream REF] [--fetch] [root of the checkout]

CONTRIBUTING.md says that every new file of ours carries the header with the Preck.Dev copyright line and the
Mozilla Public Licence 2.0 notice (docs/licences.md says which files are ours). A file of ours is a file that the
checkout has and the Servo commit that the checkout has merged has not, by path. That commit is `git -c include.path=/root/.hermes/webui/bot-mode/git/browser--developer-matt.gitconfig merge-base HEAD REF`,
where `REF` is Servo's branch `servo-upstream` (default `origin/servo-upstream`): not the tip of the branch, which may be
ahead of a branch that was cut from an older `dev`, and then holds fewer files than the branch has of Servo's. A file of
Servo's is never looked at: it keeps the header it came with. For each file of ours the script exits with 1, naming it, unless one of these holds:

* the first 25 lines hold both the line `Copyright (c) Preck.Dev` and the whole notice of Exhibit A of the licence,
  in any comment style;
* the file is binary (it holds a zero byte), so that it cannot carry a comment;
* a line of `etc/ci/licence_header_exceptions.txt` covers it. A line is `pattern | reason`; the lines hold patterns
  for kinds of file and the paths of files that came from other projects, and the reason says which. A line that
  covers no file of ours any more fails too, so that the list shrinks with the tree.

`REF` has to be in the repository, with the history between it and the checkout (the `Style` workflow fetches the commits,
and `--fetch` then fetches the trees of the one commit that is read, with no file contents). If there is no common
commit the script stops with a message that says so, and does not guess. The script reads the paths of the checked-out commit (`git ls-tree`) and the files themselves, so a
change that is not committed yet is judged by the commit; run it after `git add` and `git commit`, or rely on the
workflow. docs/checks.md says more.

`--self-test` checks the script's own reading and matching on made-up input, and the choice of the Servo commit in two
small repositories that it makes in a temporary directory.
"""

import fnmatch
import os
import re
import subprocess
import sys
from collections.abc import Callable

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_ROOT = os.path.dirname(os.path.dirname(HERE))
EXCEPTIONS = os.path.join("etc", "ci", "licence_header_exceptions.txt")
DEFAULT_UPSTREAM = "origin/servo-upstream"
# How many lines at the top of a file are read for the header.
TOP_LINES = 25
COPYRIGHT = "Copyright (c) Preck.Dev"
NOTICE = (
    "This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. "
    "If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/"
)
# What a comment line starts and ends with, in the languages of the files of ours: `//`, `///`, `//!`, `/*`, ` *`,
# `#`, `;`, `<!--`, `-->` and a `-` that stands for a line inside an HTML comment.
COMMENT_START = re.compile(r"^\s*(?:/\*+|//[/!]?|\*+(?!/)|#+|;+|<!--+|-(?=\s))?\s*")
COMMENT_END = re.compile(r"\s*(?:\*+/|--+>)\s*$")


def uncomment(line: str) -> str:
    """A line of a comment without its comment marks."""
    line = COMMENT_START.sub("", line.rstrip("\n"), count=1)
    return COMMENT_END.sub("", line)


def has_header(text: str) -> bool:
    """Whether the first lines of a text hold the copyright line and the notice."""
    top = text.split("\n")[:TOP_LINES]
    words = " ".join(" ".join(uncomment(line).split()) for line in top)
    words = " ".join(words.split())
    return COPYRIGHT in words and NOTICE in words


def is_binary(data: bytes) -> bool:
    return b"\0" in data[:8192]


def read_exceptions(text: str) -> list[tuple[str, str]]:
    """The lines of the list: (pattern, reason)."""
    entries = []
    for number, line in enumerate(text.split("\n"), start=1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = [part.strip() for part in line.split("|")]
        if len(parts) != 2 or not all(parts):
            raise ValueError(f"{EXCEPTIONS}:{number}: not `pattern | reason`: {line}")
        entries.append((parts[0], parts[1]))
    return entries


def covers(pattern: str, path: str) -> bool:
    """A pattern is matched against the whole path; `*` also crosses `/`."""
    return fnmatch.fnmatchcase(path, pattern)


def judge(
    ours: list[str],
    read: Callable[[str], bytes],
    exceptions: list[tuple[str, str]],
) -> list[str]:
    """The problems: each file of ours without a header, and each line of the list that covers nothing.

    `read(path)` gives the bytes of a file.
    """
    problems = []
    used = set()
    for path in ours:
        covering = [pattern for pattern, _ in exceptions if covers(pattern, path)]
        used.update(covering)
        if covering:
            continue
        data = read(path)
        if is_binary(data):
            continue
        if not has_header(data.decode("utf-8", errors="replace")):
            problems.append(f"{path}: no licence header, and no line of {EXCEPTIONS} covers it")
    for pattern, _ in exceptions:
        if pattern not in used:
            problems.append(f"{EXCEPTIONS}: `{pattern}` covers no file of ours any more: remove the line")
    return problems


def git_paths(root: str, ref: str) -> set[str]:
    result = subprocess.run(
        ["git", "-C", root, "ls-tree", "-r", "-z", "--name-only", ref],
        check=True,
        capture_output=True,
    )
    return {path.decode("utf-8", errors="surrogateescape") for path in result.stdout.split(b"\0") if path}


class NoBase(Exception):
    """There is no Servo commit that the checkout has merged, or it cannot be found."""


def base_commit(root: str, ref: str) -> str:
    """The newest commit of Servo's branch that the checkout holds: `git -c include.path=/root/.hermes/webui/bot-mode/git/browser--developer-matt.gitconfig merge-base HEAD REF`."""
    result = subprocess.run(
        ["git", "-C", root, "merge-base", "HEAD", ref],
        capture_output=True,
        text=True,
    )
    base = result.stdout.strip()
    if result.returncode != 0 or not base:
        raise NoBase(
            f"no commit of {ref} is in the history of HEAD, so the Servo commit that this checkout has merged "
            "cannot be found. Either the history is too short (git fetch --unshallow, and fetch the branch with its "
            "history), or the branch has not got Servo's history at all. Not guessing: the check stops here. "
            f"({result.stderr.strip() or 'git merge-base found nothing'})"
        )
    return base


def fetch_trees(root: str, commit: str) -> None:
    """In a clone that holds commits only, fetch the trees of one commit (no file contents)."""
    result = subprocess.run(
        ["git", "-C", root, "fetch", "--no-tags", "--depth=1", "--filter=blob:none", "origin", commit],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        raise NoBase(f"could not fetch the files of {commit} from origin: {result.stderr.strip()}")


def self_test_repository() -> list[str]:
    """Two small repositories: a branch from an older `dev` while servo-upstream is ahead, and one without history."""
    import tempfile

    failures: list[str] = []

    def git(cwd: str, *args: str) -> str:
        env = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@example.org")
        env.update(GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@example.org", GIT_CONFIG_GLOBAL=os.devnull)
        return subprocess.run(
            ["git", "-C", cwd, "-c", "commit.gpgsign=false", *args],
            check=True,
            capture_output=True,
            text=True,
            env=env,
        ).stdout.strip()

    def write(cwd: str, name: str, text: str) -> None:
        with open(os.path.join(cwd, name), "w", encoding="utf-8") as file:
            file.write(text)

    with tempfile.TemporaryDirectory() as tmp:
        git(tmp, "init", "-q", "-b", "servo")
        write(tmp, "old.rs", "fn old() {}\n")  # Servo's, no header
        git(tmp, "add", "-A")
        git(tmp, "commit", "-q", "-m", "servo one")
        one = git(tmp, "rev-parse", "HEAD")
        # Servo moves on: it removes `old.rs` and adds `new.rs`.
        os.remove(os.path.join(tmp, "old.rs"))
        write(tmp, "new.rs", "fn new() {}\n")
        git(tmp, "add", "-A")
        git(tmp, "commit", "-q", "-m", "servo two")
        git(tmp, "update-ref", "refs/remotes/origin/servo-upstream", "HEAD")
        # Our branch was cut from the first Servo commit; it has `old.rs` and a file of ours.
        git(tmp, "checkout", "-q", "-b", "dev", one)
        write(tmp, "ours.rs", "// " + COPYRIGHT + "\n")
        git(tmp, "add", "-A")
        git(tmp, "commit", "-q", "-m", "ours")
        got = base_commit(tmp, "origin/servo-upstream")
        if got != one:
            failures.append(f"base of a branch from older dev: got {got}, wanted {one}")
        ours = git_paths(tmp, "HEAD") - git_paths(tmp, got)
        if ours != {"ours.rs"}:
            failures.append(f"files of ours with the merge-base: got {sorted(ours)}")
        # What the check did before: compared with the tip. `old.rs` then looked like ours, and has no header.
        tip = git_paths(tmp, "HEAD") - git_paths(tmp, "origin/servo-upstream")
        if "old.rs" not in tip:
            failures.append("the tip of servo-upstream no longer shows the problem that the merge-base cures")

    with tempfile.TemporaryDirectory() as tmp:
        git(tmp, "init", "-q", "-b", "servo")
        write(tmp, "a.rs", "fn a() {}\n")
        git(tmp, "add", "-A")
        git(tmp, "commit", "-q", "-m", "servo")
        git(tmp, "update-ref", "refs/remotes/origin/servo-upstream", "HEAD")
        git(tmp, "checkout", "-q", "--orphan", "alone")
        git(tmp, "commit", "-q", "-m", "no history in common", "--allow-empty")
        try:
            base_commit(tmp, "origin/servo-upstream")
            failures.append("a branch with no common history was accepted")
        except NoBase as error:
            if "Not guessing" not in str(error):
                failures.append(f"the message of the failure does not say what to do: {error}")
        try:
            base_commit(tmp, "origin/does-not-exist")
            failures.append("a missing reference was accepted")
        except NoBase:
            pass
    return failures


def self_test() -> int:
    failures = []

    def expect(name: str, got, want) -> None:
        if got != want:
            failures.append(f"{name}: got {got!r}, wanted {want!r}")

    rust = f"// {COPYRIGHT}\n//\n// This Source Code Form is subject to the terms of the Mozilla Public\n// License, v. 2.0. If a copy of the MPL was not distributed with this\n// file, You can obtain one at https://mozilla.org/MPL/2.0/.\n\nfn main() {{}}\n"
    block = "/* Copyright (c) Preck.Dev\n *\n * This Source Code Form is subject to the terms of the Mozilla Public\n * License, v. 2.0. If a copy of the MPL was not distributed with this\n * file, You can obtain one at https://mozilla.org/MPL/2.0/. */\n"
    html = "<!doctype html>\n<!-- Copyright (c) Preck.Dev\n\n     This Source Code Form is subject to the terms of the Mozilla Public\n     License, v. 2.0. If a copy of the MPL was not distributed with this\n     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->\n<p>x\n"
    shebang = "#!/bin/sh\n\n# Copyright (c) Preck.Dev\n#\n# This Source Code Form is subject to the terms of the Mozilla Public\n# License, v. 2.0. If a copy of the MPL was not distributed with this\n# file, You can obtain one at https://mozilla.org/MPL/2.0/.\n"
    expect("rust header", has_header(rust), True)
    expect("block comment header", has_header(block), True)
    expect("html comment header", has_header(html), True)
    expect("header after a shebang", has_header(shebang), True)
    dashes = "<!DOCTYPE html>\n<!-- Copyright (c) Preck.Dev\n\n   - This Source Code Form is subject to the terms of the Mozilla Public\n   - License, v. 2.0. If a copy of the MPL was not distributed with this\n   - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->\n"
    expect("html comment with a dash on each line", has_header(dashes), True)
    expect("no header", has_header("fn main() {}\n"), False)
    expect("notice without copyright line", has_header(rust.replace("// " + COPYRIGHT, "// Someone else")), False)
    expect("copyright line without notice", has_header(f"// {COPYRIGHT}\n\nfn main() {{}}\n"), False)
    short = "<!-- Copyright (c) Preck.Dev. MPL 2.0. A probe. -->\n"
    expect("the shortened notice", has_header(short), False)
    expect("a header below the top", has_header("\n" * 30 + rust), False)
    expect("binary", is_binary(b"\x89PNG\r\n\x1a\n\0\0\0"), True)
    expect("text", is_binary(b"hello\n"), False)

    entries = read_exceptions("# a comment\n\n*.csv | data file\ndocs/x/*.txt | third party\n")
    expect("list", entries, [("*.csv", "data file"), ("docs/x/*.txt", "third party")])
    try:
        read_exceptions("*.csv\n")
        failures.append("a line without a reason was accepted")
    except ValueError:
        pass
    expect("star crosses a slash", covers("*.csv", "a/b/c.csv"), True)
    expect("a directory pattern", covers("docs/x/*", "docs/x/y/z.txt"), True)
    expect("another directory", covers("docs/x/*", "docs/y/z.txt"), False)

    files = {
        "a.rs": rust.encode(),
        "b.rs": b"fn main() {}\n",
        "c.md": b"# Title\n",
        "d.png": b"\x89PNG\0\0",
        "e.csv": b"a,b\n",
    }
    got = judge(sorted(files), files.__getitem__, [("*.csv", "data"), ("*.zip", "archives")])
    expect("judge count", len(got), 3)
    expect("judge names b.rs", any(line.startswith("b.rs: ") for line in got), True)
    expect("judge names c.md", any(line.startswith("c.md: ") for line in got), True)
    expect("judge names the unused line", any("`*.zip`" in line for line in got), True)
    expect("judge passes", judge(["a.rs", "d.png", "e.csv"], files.__getitem__, [("*.csv", "data")]), [])

    failures.extend(self_test_repository())

    for failure in failures:
        print("self-test failed:", failure, file=sys.stderr)
    if not failures:
        print("self-test passed")
    return 1 if failures else 0


def main(argv: list[str]) -> int:
    args = argv[1:]
    if "--self-test" in args:
        return self_test()
    upstream = DEFAULT_UPSTREAM
    if "--upstream" in args:
        index = args.index("--upstream")
        upstream = args[index + 1]
        del args[index : index + 2]
    fetch = "--fetch" in args
    if fetch:
        args.remove("--fetch")
    root = args[0] if args else DEFAULT_ROOT

    with open(os.path.join(root, EXCEPTIONS), encoding="utf-8") as file:
        exceptions = read_exceptions(file.read())
    # Servo's files are those of the Servo commit that this checkout has merged, not of the tip of the branch.
    try:
        base = base_commit(root, upstream)
        if fetch:
            fetch_trees(root, base)
    except NoBase as error:
        print(f"error: {error}")
        return 1
    print(f"Servo commit merged by this checkout: {base} (merge base with {upstream})")
    ours = sorted(git_paths(root, "HEAD") - git_paths(root, base))

    def read(path: str) -> bytes:
        with open(os.path.join(root, path), "rb") as file:
            return file.read(8192 * 2)

    # A path that is a link or is not in the working tree (a sparse checkout) cannot be read.
    readable = [
        path
        for path in ours
        if os.path.isfile(os.path.join(root, path)) and not os.path.islink(os.path.join(root, path))
    ]
    skipped = len(ours) - len(readable)
    problems = judge(readable, read, exceptions)
    for problem in problems:
        print(problem)
    print(
        f"{len(readable)} files of ours read, {len(problems)} problems"
        + (f", {skipped} links or missing files skipped" if skipped else "")
    )
    if problems:
        print(
            'Put the header of CONTRIBUTING.md ("Licence and file header") on the file, or, if it is binary data, '
            f"a result or a file from another project, add a line to {EXCEPTIONS} that says which."
        )
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
