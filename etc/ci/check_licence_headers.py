# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fails when a file of ours has no licence header.

Usage: python3 etc/ci/check_licence_headers.py [--self-test] [--upstream REF] [--history GIT_DIR] [root of the checkout]

CONTRIBUTING.md says that every new file of ours carries the header with the Preck.Dev copyright line and the
Mozilla Public Licence 2.0 notice (docs/licences.md says which files are ours). A file of ours is a file that the
checkout has and the Servo commit it contains has not, by path. The Servo commit a checkout contains is the
merge-base of `HEAD` and Servo's branch `servo-upstream`, not the tip of that branch: the tip moves ahead of `dev`
at the start of every monthly merge, and the files that Servo deleted or moved since would then look like ours. A
file of Servo's is never looked at: it keeps the header it came with. For each file of ours the script exits with 1,
naming it, unless one of these holds:

* the first 25 lines hold both the line `Copyright (c) Preck.Dev` and the whole notice of Exhibit A of the licence,
  in any comment style;
* the file is binary (it holds a zero byte), so that it cannot carry a comment;
* a line of `etc/ci/licence_header_exceptions.txt` covers it. A line is `pattern | reason`; the lines hold patterns
  for kinds of file and the paths of files that came from other projects, and the reason says which. A line that
  covers no file of ours any more fails too, so that the list shrinks with the tree.

`REF` (default `origin/servo-upstream`) has to be in the repository, with enough history to find the merge-base: the
`Style` workflow fetches the whole history of `HEAD` and of `REF`, with trees and no file contents, into a second
repository of its own and names it with `--history GIT_DIR`, because the checkout itself is a single commit (and
deepening it would change what Servo's tidy reads from it). Without `--history` the repository of the checkout is
used, which is what a clone has. If there is no merge-base the script fails, and says so. The script reads the paths
of the checked-out commit (`git ls-tree`) and the files themselves, so a change that is not committed yet is judged
by the commit; run it after `git add` and `git commit`, or rely on the workflow. docs/checks.md says more.

`--self-test` checks the script's own reading and matching on made-up input, and the choice of the Servo commit on a
small repository that it makes in a temporary directory.
"""

import fnmatch
import os
import re
import subprocess
import sys
import tempfile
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


def git_run(root: str, history: str | None, *args: str) -> subprocess.CompletedProcess[bytes]:
    """Runs git in the repository that holds the history: `history` if there is one, else the checkout."""
    command = ["git", "--git-dir", history] if history else ["git", "-C", root]
    return subprocess.run([*command, *args], capture_output=True)


def git_paths(root: str, history: str | None, ref: str) -> set[str]:
    result = git_run(root, history, "ls-tree", "-r", "-z", "--name-only", ref)
    if result.returncode != 0:
        raise RuntimeError(f"git ls-tree {ref} failed: {result.stderr.decode(errors='replace').strip()}")
    return {path.decode("utf-8", errors="surrogateescape") for path in result.stdout.split(b"\0") if path}


def resolve(root: str, history: str | None, name: str) -> str:
    result = git_run(root, history, "rev-parse", "--verify", "--quiet", f"{name}^{{commit}}")
    if result.returncode != 0:
        raise RuntimeError(f"`{name}` is not a commit of the repository: fetch it (docs/checks.md, Licence headers)")
    return result.stdout.decode().strip()


def servo_commit(root: str, history: str | None, head: str, upstream: str) -> str:
    """The Servo commit that `head` contains: the merge-base of `head` and `upstream`.

    Raises RuntimeError, with a message that says what is wrong, when there is none: either the history is not
    there (a shallow clone) or the two share nothing.
    """
    head_sha = resolve(root, history, head)
    upstream_sha = resolve(root, history, upstream)
    result = git_run(root, history, "merge-base", head_sha, upstream_sha)
    base = result.stdout.decode().strip()
    if result.returncode != 0 or not base:
        shallow = git_run(root, history, "rev-parse", "--is-shallow-repository").stdout.decode().strip() == "true"
        why = (
            "the repository is shallow, so the history that holds the merge-base is missing: fetch it with "
            "`git fetch --unshallow --filter=blob:none`, or name a repository that has it with --history"
            if shallow
            else f"{head} and {upstream} have no commit in common"
        )
        raise RuntimeError(
            f"cannot find the Servo commit that {head} contains (merge-base of {head} and {upstream}): {why}"
        )
    return base


def files_of_ours(root: str, history: str | None, head: str, upstream: str) -> tuple[list[str], str]:
    """The paths that `head` has and the Servo commit it contains has not, and that commit."""
    base = servo_commit(root, history, head, upstream)
    return sorted(git_paths(root, history, head) - git_paths(root, history, base)), base


def git_in(directory: str, *args: str) -> str:
    """Runs git for the self-test, without the user's configuration, and gives what it prints."""
    identity = ["-c", "user.name=Self-test", "-c", "user.email=self-test@example.com", "-c", "commit.gpgsign=false"]
    result = subprocess.run(["git", "-C", directory, *identity, *args], check=True, capture_output=True)
    return result.stdout.decode().strip()


def commit(directory: str, message: str, add: dict[str, str], remove: tuple[str, ...] = ()) -> None:
    for path, text in add.items():
        os.makedirs(os.path.dirname(os.path.join(directory, path)), exist_ok=True)
        with open(os.path.join(directory, path), "w", encoding="utf-8") as file:
            file.write(text)
    for path in remove:
        os.remove(os.path.join(directory, path))
    git_in(directory, "add", "-A")
    git_in(directory, "commit", "-q", "--no-verify", "-m", message)


def self_test_servo_commit(expect: Callable[[str, object, object], None], failures: list[str]) -> None:
    """The choice of the Servo commit, on a small repository in which servo-upstream is ahead of the branch."""
    with tempfile.TemporaryDirectory() as temporary:
        repo = os.path.join(temporary, "repo")
        os.makedirs(repo)
        git_in(repo, "init", "-q", "-b", "main")
        commit(repo, "Servo, first", {"servo/kept.rs": "a\n", "servo/deleted.rs": "b\n"})
        first = git_in(repo, "rev-parse", "HEAD")
        git_in(repo, "branch", "servo-upstream")
        git_in(repo, "switch", "-q", "-c", "dev")
        commit(repo, "Ours", {"ours/new.rs": "c\n"})
        # Servo moves on: one file deleted, one added. `dev` has not merged it.
        git_in(repo, "switch", "-q", "servo-upstream")
        commit(repo, "Servo, second", {"servo/added.rs": "d\n"}, remove=("servo/deleted.rs",))
        git_in(repo, "switch", "-q", "dev")
        git_in(repo, "update-ref", "refs/remotes/origin/servo-upstream", "servo-upstream")

        ours, base = files_of_ours(repo, None, "HEAD", "origin/servo-upstream")
        expect("older branch, servo-upstream ahead: only ours", ours, ["ours/new.rs"])
        expect("older branch: the Servo commit is the one the branch contains", base, first)

        # The same through a second repository that holds the history, as the workflow does.
        history = os.path.join(temporary, "history.git")
        git_in(temporary, "init", "-q", "--bare", history)
        git_in(
            repo,
            "push",
            "-q",
            history,
            "HEAD:refs/heads/head",
            "origin/servo-upstream:refs/remotes/origin/servo-upstream",
        )
        head = git_in(repo, "rev-parse", "HEAD")
        elsewhere = os.path.join(temporary, "elsewhere")
        os.makedirs(elsewhere)
        ours, _ = files_of_ours(elsewhere, history, head, "origin/servo-upstream")
        expect("history in a second repository: only ours", ours, ["ours/new.rs"])

        # After the merge the branch contains the tip, and what Servo added is not ours.
        git_in(repo, "merge", "-q", "--no-edit", "servo-upstream")
        ours, _ = files_of_ours(repo, None, "HEAD", "origin/servo-upstream")
        expect("a branch that has merged the tip: only ours", ours, ["ours/new.rs"])

        # A branch that shares nothing with Servo's has no Servo commit: an error, not a guess.
        other = os.path.join(temporary, "other")
        os.makedirs(other)
        git_in(other, "init", "-q", "-b", "main")
        commit(other, "Unrelated", {"x.rs": "x\n"})
        git_in(other, "fetch", "-q", repo, "servo-upstream:refs/remotes/origin/servo-upstream")
        try:
            files_of_ours(other, None, "HEAD", "origin/servo-upstream")
            failures.append("no common commit: no error")
        except RuntimeError as error:
            expect("no common commit: the message says so", "no commit in common" in str(error), True)
        try:
            files_of_ours(other, None, "HEAD", "origin/not-there")
            failures.append("a missing reference: no error")
        except RuntimeError as error:
            expect("a missing reference: the message names it", "origin/not-there" in str(error), True)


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

    self_test_servo_commit(expect, failures)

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
    history = None
    if "--history" in args:
        index = args.index("--history")
        history = os.path.abspath(args[index + 1])
        del args[index : index + 2]
    root = args[0] if args else DEFAULT_ROOT

    with open(os.path.join(root, EXCEPTIONS), encoding="utf-8") as file:
        exceptions = read_exceptions(file.read())
    try:
        # HEAD is the checkout's, whatever repository holds the history.
        head = resolve(root, None, "HEAD")
        ours, base = files_of_ours(root, history, head, upstream)
    except RuntimeError as error:
        print(error)
        return 1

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
        f"{len(readable)} files of ours read (judged against Servo's commit {base[:12]}), {len(problems)} problems"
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
