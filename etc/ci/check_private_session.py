#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""No file and no line of output holds anything of a private session (rule PV7 of
docs/design/ux/windows.md, issue #608). Linux only.

Usage: check_private_session.py PRECK_SHELL [--multiprocess]

Runs `preck-shell --check-private WORD` under `xvfb-run` and `strace`, with a word made up for
the run, and fails if the word is in the name or the content of a file under the profile, `HOME`
or `TMPDIR`, in a line of output, or in anything written to a file while the run went on, so
that a file written and removed again is seen too. Before that, `--check-private-control` keeps
a word in the ordinary window, and the run fails unless that one is found: a search that finds
nothing anywhere would pass anything.
"""

import os
import re
import secrets
import subprocess
import sys
import tempfile
from pathlib import Path

# The calls that put bytes or a name in a file.
CALLS = (
    "openat,creat,write,writev,pwrite64,pwritev,pwritev2,"
    "rename,renameat,renameat2,link,linkat,symlink,symlinkat,mkdir,mkdirat"
)
# What a write can go to that is no file on a disk: `-y` names it after the number.
NOT_A_FILE = re.compile(r"\b(?:p?writev?(?:64|2)?)\(\d+<(?:socket:|pipe:|anon_inode:|/memfd:|/dev/)")


def spellings(word: str) -> list[bytes]:
    return [word.encode(), word.encode("utf-16-le")]


def found_in_files(folders: list[Path], word: str) -> list[str]:
    found = []
    for folder in folders:
        for root, directories, files in os.walk(folder):
            for name in [*directories, *files]:
                if word in name:
                    found.append(f"the name of a file under {folder.name}")
            for name in files:
                path = Path(root) / name
                if path.is_symlink() or not path.is_file():
                    continue
                content = path.read_bytes()
                if any(spelling in content for spelling in spellings(word)):
                    found.append(f"{folder.name}: {path.relative_to(folder)}".replace(word, "<word>"))
    return found


def found_in_trace(trace: Path, word: str) -> list[str]:
    """The calls of the trace that put the word in a file or in a file's name. strace writes a
    zero byte as \\0, or as \\000 before a digit, so that text in UTF-16 has one of them
    after each letter."""
    wide = "".join(letter + "\\0" for letter in word)
    found = []
    with trace.open(encoding="utf-8", errors="replace") as lines:
        for line in lines:
            line = line.replace("\\000", "\\0")
            if (word in line or wide in line) and not NOT_A_FILE.search(line):
                found.append(line[:300].replace(word, "<word>").replace(wide, "<word>"))
    return found


def check_the_search(folder: Path) -> None:
    """Fails if a word in UTF-16 is not found in a trace as strace writes it."""
    word = "pv7" + secrets.token_hex(12)
    wide = "".join(letter + ("\\000" if after.isdigit() else "\\0") for letter, after in zip(word, word[1:] + " "))
    trace = folder / "sample"
    trace.write_text(f'1 write(3</tmp/file>, "{wide}", 60) = 60\n', encoding="utf-8")
    if "\\000" not in wide or not found_in_trace(trace, word):
        raise SystemExit("error: the search of the trace does not find a word in UTF-16")


def run(shell: str, option: str, extra: list[str], folder: Path) -> tuple[str, list[str]]:
    """One run in folders of its own. Answers the word and where it was found."""
    word = "pv7" + secrets.token_hex(12)
    profile, home, temporary = folder / "profile", folder / "home", folder / "tmp"
    for made in (profile, home, temporary):
        made.mkdir(parents=True)
    environment = {
        name: value for name, value in os.environ.items() if not name.startswith("XDG_") and name != "RUST_LOG"
    }
    environment |= {"HOME": str(home), "TMPDIR": str(temporary)}
    # The trace is not under a folder that is searched: it holds the program's own arguments.
    trace = folder / "trace"
    command = [
        "xvfb-run", "-a", "-s", "-screen 0 1280x1024x24",
        "strace", "-f", "-y", "-qq", "--seccomp-bpf", "-s", "1048576", "-e", f"trace={CALLS}", "-o", str(trace),
        shell, option, word, "--profile", str(profile), *extra,
    ]  # fmt: skip
    done = subprocess.run(command, env=environment, capture_output=True, timeout=600)
    output = (done.stdout + done.stderr).decode("utf-8", "replace")
    print(output.replace(word, "<word>"), flush=True)
    if done.returncode != 0 or "preck-shell: the check passed" not in output:
        raise SystemExit(f"error: preck-shell {option} failed with {done.returncode}")
    if trace.stat().st_size == 0:
        raise SystemExit("error: strace wrote no trace")
    found = found_in_files([profile, home, temporary], word)
    if word in output:
        found.append("the output of the program")
    found += found_in_trace(trace, word)
    return word, found


def main() -> int:
    shell, extra = sys.argv[1], sys.argv[2:]
    with tempfile.TemporaryDirectory(prefix="pv7-") as folder:
        check_the_search(Path(folder))
        _, control = run(shell, "--check-private-control", extra, Path(folder) / "control")
        in_files = [place for place in control if place.startswith("profile")]
        written = [place for place in control if "write" in place]
        if not in_files or not written:
            print("error: the word of the ordinary window was not found, so the search proves nothing")
            print(*control[:20], sep="\n")
            return 1
        print(f"ok: the word of an ordinary window is found ({len(control)} places)")
        _, private = run(shell, "--check-private", extra, Path(folder) / "private")
    if private:
        print("error: what a private window visited was written out:")
        print(*private[:40], sep="\n")
        return 1
    print("ok: no file, no write and no line of output holds the word of the private window")
    return 0


if __name__ == "__main__":
    sys.exit(main())
