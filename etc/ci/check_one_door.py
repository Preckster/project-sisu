# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fails when code opens a connection or looks up a name outside the door.

Usage: python3 etc/ci/check_one_door.py [--self-test] [root of the checkout]

One module, components/net/door.rs, opens every connection to another computer and makes every name
lookup, so that a proxy that the person has set cannot be passed by (docs/design/proxy.md, rules XP1
and XT7). This reads the `.rs` files under components/, ports/ and preck/, outside comments and string
literals, for the ways of doing either that `PATTERNS` names. Every place where it finds one has to be
covered by a line of etc/ci/one_door_allowed.txt, which names the file, the word and the reason. It
exits with 1 when:

* a word is in a file that no line of the list covers: the connection goes through the door instead, or
  a new line says why it does not have to;
* a line of the list covers nothing any more: the list shrinks with the code.

It reads words, so it does not see a connection made inside a dependency (the leak test of XT1 is for
those), by a function under another name, or by code that a macro of a dependency writes.

`--self-test` checks the script's own reading and matching on made-up input, among it a planted
`TcpStream::connect` and a planted `HttpConnector`.
"""

import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_ROOT = os.path.dirname(os.path.dirname(HERE))
ALLOWED = os.path.join("etc", "ci", "one_door_allowed.txt")
DIRECTORIES = ("components", "ports", "preck")

# The word that the list names, and what counts as it. A renamed import of `TcpStream` counts, since
# the calls through the new name would not be seen.
PATTERNS = {
    "TcpStream::connect": r"\bTcpStream\s*::\s*connect(?:_timeout)?\b|\bTcpStream\s+as\s+\w+",
    # `build_http` makes a client of hyper-util with an `HttpConnector` of its own.
    "HttpConnector": r"\bHttpConnector\b|\bbuild_http\b",
    "connect_async": r"\bconnect_async\w*",
    "TcpSocket": r"\bTcpSocket\b",
    "UdpSocket": r"\bUdpSocket\b",
    "to_socket_addrs": r"\bto_socket_addrs\b",
    "lookup_host": r"\blookup_host\b",
    "GaiResolver": r"\bGaiResolver\b",
}
MATCHERS = {word: re.compile(pattern) for word, pattern in PATTERNS.items()}

# A comment, a string literal or a character literal. A nested block comment ends at its first `*/`,
# so the rest of it is read as code: that can only report too much.
NOT_CODE = re.compile(
    r"""//[^\n]*
    | /\*.*?\*/
    | \b[bc]?r(\#*)".*?"\1
    | "(?:\\.|[^"\\])*"
    | '(?:\\.|[^\\'\n])'""",
    re.DOTALL | re.VERBOSE,
)


def code_of(text: str) -> str:
    """The text without comments and literals, with every line still on its own number."""
    return NOT_CODE.sub(lambda found: " " + "\n" * found.group().count("\n"), text)


def uses_in(text: str) -> list[tuple[str, int]]:
    """The (word, line number) of every use in a Rust source text."""
    code = code_of(text)
    return sorted(
        {(word, code.count("\n", 0, found.start()) + 1) for word, m in MATCHERS.items() for found in m.finditer(code)},
        key=lambda use: (use[1], use[0]),
    )


def read_allowed(text: str) -> list[tuple[str, str, str]]:
    """The lines of the list: (file, word, reason)."""
    entries = []
    for number, line in enumerate(text.split("\n"), start=1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = [part.strip() for part in line.split("|")]
        if len(parts) != 3 or not all(parts) or parts[1] not in PATTERNS:
            raise ValueError(f"{ALLOWED}:{number}: not `file | word | reason` with a word of the check: {line}")
        entries.append((parts[0], parts[1], parts[2]))
    return entries


def judge(
    files: dict[str, str], entries: list[tuple[str, str, str]]
) -> tuple[list[tuple[str, str, int]], list[tuple[str, str, str]]]:
    """The uses (file, word, line) that no entry covers, and the entries that cover nothing."""
    allowed = {(path, word) for path, word, _reason in entries}
    used = set()
    uncovered = []
    for path, text in sorted(files.items()):
        for word, line in uses_in(text):
            used.add((path, word))
            if (path, word) not in allowed:
                uncovered.append((path, word, line))
    return uncovered, [entry for entry in entries if entry[:2] not in used]


def source_files(root: str) -> dict[str, str]:
    """The text of every `.rs` file of the directories, by its path from the root, with `/`."""
    files = {}
    for top in DIRECTORIES:
        for current, directories, names in os.walk(os.path.join(root, top)):
            directories[:] = [name for name in directories if name not in ("target", ".git")]
            for name in names:
                if name.endswith(".rs"):
                    path = os.path.join(current, name)
                    with open(path, encoding="utf-8", errors="replace") as file:
                        files[os.path.relpath(path, root).replace(os.sep, "/")] = file.read()
    return files


def self_test() -> int:
    planted = {
        "TcpStream::connect": [
            "let stream = TcpStream::connect(address)?;",
            "tokio::net::TcpStream::connect((host, port)).await",
            "std::net::TcpStream::connect_timeout(&address, limit)",
            "use std::net::TcpStream as Socket;",
            'let url = "http://a"; TcpStream::connect(url)',
            'let quote = \'"\'; TcpStream::connect(a); let b = "";',
        ],
        "HttpConnector": [
            "let connector = HttpConnector::new();",
            "use hyper_util::client::legacy::connect::{HttpConnector as Other};",
            "Client::builder(executor).build_http()",
        ],
        "connect_async": ["connect_async(url).await", "connect_async_with_config(url, None, false)"],
        "TcpSocket": ["let socket = TcpSocket::new_v4()?;"],
        "UdpSocket": ["UdpSocket::bind(address)"],
        "to_socket_addrs": ["(host, 80).to_socket_addrs()?"],
        "lookup_host": ["tokio::net::lookup_host(host).await"],
        "GaiResolver": ["GaiResolver::new()"],
    }
    assert set(planted) == set(PATTERNS)
    for word, lines in planted.items():
        for line in lines:
            assert uses_in(line) == [(word, 1)], (line, uses_in(line))

    quiet = "\n".join(
        [
            "// TcpStream::connect is not called here.",
            "/* Nor HttpConnector,",
            "   nor UdpSocket. */",
            '//! `lookup_host`, "to_socket_addrs"',
            'let name = "a \\" TcpStream::connect";',
            'let raw = r#"a " HttpConnector"#;',
            "use std::net::TcpStream;",
            "let listener = TcpListener::bind(address)?;",
            "fn lookup_host_replacement() {}",
            "HttpsConnectorBuilder::new()",
            "TcpStream::from_std(stream)",
        ]
    )
    assert uses_in(quiet) == [], uses_in(quiet)
    # Line numbers hold after comments and literals that span lines.
    assert uses_in('/*\n\n*/ let a = "\n";\nUdpSocket') == [("UdpSocket", 5)]

    entries = read_allowed(
        "\n# a comment\n\ncomponents/net/door.rs | HttpConnector | the door\nold.rs | UdpSocket | gone\n"
    )
    files = {
        "components/net/door.rs": "HttpConnector::new()\nTcpStream::connect(a)",
        "components/net/other.rs": "\nHttpConnector::new()",
    }
    uncovered, stale = judge(files, entries)
    # A line of the list allows one word in one file, not the file.
    assert uncovered == [
        ("components/net/door.rs", "TcpStream::connect", 2),
        ("components/net/other.rs", "HttpConnector", 2),
    ], uncovered
    assert stale == [("old.rs", "UdpSocket", "gone")], stale

    for bad in ("only | two", "a | UdpSocket | ", "a | NoSuchWord | reason"):
        try:
            read_allowed(bad)
        except ValueError:
            pass
        else:
            raise AssertionError(f"accepted: {bad}")
    print("check_one_door.py: the self-test passed.")
    return 0


def main(arguments: list[str]) -> int:
    if "--self-test" in arguments:
        return self_test()
    root = os.path.abspath(arguments[0]) if arguments else DEFAULT_ROOT

    with open(os.path.join(root, ALLOWED), encoding="utf-8") as file:
        entries = read_allowed(file.read())
    files = source_files(root)
    if not files:
        print(f"check_one_door.py: no .rs file under {', '.join(DIRECTORIES)} in {root}", file=sys.stderr)
        return 1
    uncovered, stale = judge(files, entries)

    if uncovered:
        print(
            f"{len(uncovered)} place(s) open a connection or look up a name outside the door. Go through\n"
            "components/net/door.rs, or else a proxy that the person has set is passed by\n"
            f"(docs/design/proxy.md, XP1). A server on this computer or a test can get a line in {ALLOWED}:",
            file=sys.stderr,
        )
        for path, word, line in uncovered:
            print(f"  {path}:{line}: {word}", file=sys.stderr)
    if stale:
        print(f"{len(stale)} line(s) of {ALLOWED} cover nothing any more. Delete them:", file=sys.stderr)
        for path, word, _reason in stale:
            print(f"  {path} | {word}", file=sys.stderr)
    if uncovered or stale:
        return 1
    print(f"OK: {len(files)} source files; none connects or looks up a name outside the door and {ALLOWED}.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
