# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The licence pages: one for each program that is published, written by cargo-about.

A page lists the packages that one program is built from, with their licences. It is made
from `etc/about.hbs` and `about.toml` and from the packages and features of that program, so
a program that does not build Boa does not list Boa. The pages are checked in, because a
program holds its page (`include_str!`, or the resource protocol of servoshell), and so that
a build needs no cargo-about. This script is what keeps them true:

    python3 etc/ci/licence_pages.py check          # fails when a page is not what cargo-about writes now
    python3 etc/ci/licence_pages.py write          # writes the pages again, after Cargo.lock changed
    python3 etc/ci/licence_pages.py fill TAG       # puts the tag of a release into the pages; no cargo-about
    python3 etc/ci/licence_pages.py --self-test

`check` also generates, without keeping them, the page of a build that has the `boa` feature and
the page of one that has not, and tests what each says (VARIANTS below). Run it from anywhere in
a checkout, with `cargo about` on the path at the version named below (`./mach bootstrap`
installs it) and with Cargo's cache holding the crates (`cargo fetch --locked`, or a build).
See docs/checks.md, "Dependencies", and docs/building.md.
"""

import argparse
import difflib
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field
from pathlib import Path

# Keep in step with python/servo/platform/base.py and .github/workflows/dependencies.yml.
CARGO_ABOUT_VERSION = "0.9.3"

ROOT = Path(__file__).resolve().parents[2]
TEMPLATE = "etc/about.hbs"
CONFIG = "about.toml"

# What `etc/about.hbs` has where the tag or commit of the build belongs (issue #188), and what the
# pages that are checked in say there. A release build puts its tag in place of the second
# (`fill`), before it compiles, so that the page inside the program and the file beside it name
# the tag. The words in front of the value stay: step 2 of docs/releasing.md reads them.
PLACEHOLDER = "PLACEHOLDER: the tag or commit of this build"
CHECKED_IN_REF = "named in the release that holds this build"
LEAD = "at the tag or commit "

# The packages of Iced that are built into preck-shell. Each has an entry in about.toml.
ICED_PACKAGES = [
    "iced_core",
    "iced_debug",
    "iced_futures",
    "iced_graphics",
    "iced_program",
    "iced_renderer",
    "iced_runtime",
    "iced_tiny_skia",
    "iced_widget",
    "iced_winit",
]

# The packages of our fork of Boa. Each has an entry in about.toml, with the commit that Cargo.toml pins.
BOA_PACKAGES = [
    "boa_ast",
    "boa_engine",
    "boa_gc",
    "boa_interner",
    "boa_macros",
    "boa_parser",
    "boa_string",
    "small_btree",
    "tag_ptr",
]


@dataclass
class Page:
    """One checked-in page: the program it belongs to, and what it is made from."""

    program: str
    manifest: str
    path: str
    features: str = ""
    # Strings that the page has to hold, and strings that it must not hold.
    holds: list = field(default_factory=list)
    lacks: list = field(default_factory=list)
    # (package, notice): a part of the page that lists the package must also hold the notice.
    notices: list = field(default_factory=list)


@dataclass
class Variant:
    """A page that is made for the check only: the page of a build with or without a feature."""

    name: str
    manifest: str
    features: str = ""
    holds: list = field(default_factory=list)
    lacks: list = field(default_factory=list)
    # (package, notice): a part of the page that lists the package must also hold the notice.
    notices: list = field(default_factory=list)


# The programs that are published. A program that is added gets a row here.
PAGES = [
    Page(
        "servoshell",
        "ports/servoshell/Cargo.toml",
        "resources/resource_protocol/license.html",
        holds=["servo"],
    ),
    Page(
        "preck-shell",
        "preck/shell/Cargo.toml",
        "preck/shell/LICENCES.html",
        holds=["servo", "iced"],
        notices=[
            (name, "Copyright 2019 Héctor Ramón, Iced contributors")
            for name in ICED_PACKAGES
        ],
    ),
    Page(
        "preck-headless",
        "preck/headless/Cargo.toml",
        "preck/headless/LICENCES.html",
        holds=["servo", "preck-headless"],
    ),
]

# `boa` is a feature of preck-js that no program turns on yet. These two pages show what a program
# that turns it on will list, and that one that does not lists none of it.
VARIANTS = [
    Variant(
        "preck-js with the boa feature",
        "preck/js/Cargo.toml",
        features="boa",
        holds=[
            "boa_engine",
            "wasmtime",
            "LLVM Exceptions to the Apache 2.0 License",
        ],
        notices=[(name, "Copyright (c) 2019 Jason Williams") for name in BOA_PACKAGES],
    ),
    Variant(
        "preck-js without the boa feature",
        "preck/js/Cargo.toml",
        lacks=["boa_engine", "wasmtime"],
    ),
]


class Failure(Exception):
    pass


def run_cargo_about(manifest: str, features: str) -> str:
    """The page that cargo-about writes for one program, as text."""
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "page.html"
        command = [
            "cargo",
            "about",
            "generate",
            "--locked",
            "--fail",
            "--manifest-path",
            manifest,
            "--config",
            CONFIG,
            "--output-file",
            str(out),
        ]
        if features:
            command += ["--features", features]
        command.append(TEMPLATE)
        done = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
        if done.returncode != 0:
            raise Failure(f"cargo about failed for {manifest} (exit {done.returncode}):\n{done.stdout}{done.stderr}")
        return out.read_text(encoding="utf-8")


def check_version() -> None:
    try:
        done = subprocess.run(["cargo", "about", "--version"], capture_output=True, text=True)
    except FileNotFoundError:
        done = None
    if done is None or done.returncode != 0:
        raise Failure(
            f"cargo-about is not installed. Run `./mach bootstrap`, or `cargo binstall cargo-about@{CARGO_ABOUT_VERSION}`."
        )
    found = done.stdout.strip().split()[-1]
    if found != CARGO_ABOUT_VERSION:
        raise Failure(
            f"cargo-about {found} is installed and this tree is written for {CARGO_ABOUT_VERSION}, "
            f"because another version can write another page. Run `./mach bootstrap --force`."
        )


def with_ref(text: str, ref: str) -> str:
    """Put `ref` where the template has its placeholder. It must be there exactly once."""
    if text.count(PLACEHOLDER) != 1:
        raise Failure(
            f"the template has to hold the words '{PLACEHOLDER}' exactly once; the page holds them {text.count(PLACEHOLDER)} times"
        )
    return text.replace(PLACEHOLDER, ref)


def generate(manifest: str, features: str, ref: str = CHECKED_IN_REF) -> str:
    return with_ref(run_cargo_about(manifest, features), ref)


def mistakes_in(name: str, text: str, holds: list, lacks: list, notices: tuple | list = ()) -> list:
    problems = []
    for needle in holds:
        if needle not in text:
            problems.append(f"{name}: the page does not hold '{needle}'")
    for needle in lacks:
        if needle in text:
            problems.append(f"{name}: the page holds '{needle}', and must not")
    for package, notice in notices:
        if not has_notice(text, package, notice):
            problems.append(f"{name}: no part of the page lists {package} with the notice '{notice}'")
    return problems


def has_notice(text: str, package: str, notice: str) -> bool:
    """Whether a licence of the page lists `package` (any version) and its text holds `notice`."""
    for part in text.split('<li class="license">')[1:]:
        used_by, _, licence_text = part.partition('<pre class="license-text">')
        if f">{package} " in used_by and notice in licence_text:
            return True
    return False


def check_pins() -> list:
    """The commit of our Boa fork in about.toml has to be the one that Cargo.toml pins."""
    import tomllib

    config = tomllib.loads((ROOT / CONFIG).read_text(encoding="utf-8"))
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    rev = workspace["workspace"]["dependencies"]["boa_engine"]["rev"]
    problems = []
    for name in BOA_PACKAGES:
        pinned = config.get(name, {}).get("clarify", {}).get("override-git-commit")
        if pinned != rev:
            problems.append(
                f"about.toml: [{name}.clarify] override-git-commit is {pinned}, and Cargo.toml pins Boa at {rev}. "
                f"Change it, and check that the checksum of LICENSE-MIT at the new commit is still the one in about.toml."
            )
    return problems


def check() -> int:
    check_version()
    problems = check_pins()
    for page in PAGES:
        print(f"{page.program}: generating the page for {page.manifest}")
        fresh = generate(page.manifest, page.features)
        problems += mistakes_in(page.program, fresh, page.holds, page.lacks, page.notices)
        path = ROOT / page.path
        have = path.read_text(encoding="utf-8") if path.exists() else ""
        if have != fresh:
            diff = list(
                difflib.unified_diff(
                    have.splitlines(),
                    fresh.splitlines(),
                    f"{page.path} (checked in)",
                    f"{page.path} (cargo-about now)",
                    lineterm="",
                    n=0,
                )
            )
            shown = "\n".join(diff[:24])
            problems.append(
                f"{page.program}: {page.path} is not what cargo-about writes for the current Cargo.lock, "
                f"manifests and about.toml ({len(diff)} lines differ). First lines:\n{shown}"
            )
        else:
            print(f"{page.program}: {page.path} is up to date")
    for variant in VARIANTS:
        print(f"{variant.name}: generating the page")
        fresh = generate(variant.manifest, variant.features)
        problems += mistakes_in(variant.name, fresh, variant.holds, variant.lacks, variant.notices)
    if problems:
        print("\nlicence pages: FAILED", file=sys.stderr)
        for problem in problems:
            print(f"- {problem}", file=sys.stderr)
        print(
            "\nIf the pages are stale, write them again and commit them with the change:\n  python3 etc/ci/licence_pages.py write",
            file=sys.stderr,
        )
        return 1
    print("licence pages: ok")
    return 0


def write() -> int:
    check_version()
    for page in PAGES:
        text = generate(page.manifest, page.features)
        problems = mistakes_in(page.program, text, page.holds, page.lacks, page.notices)
        if problems:
            print("\n".join(problems), file=sys.stderr)
            return 1
        (ROOT / page.path).write_text(text, encoding="utf-8", newline="")
        print(f"wrote {page.path} ({len(text)} bytes)")
    return 0


def fill(tag: str) -> int:
    """Put the tag of a release (or a commit) into the pages that are checked in. Needs no cargo-about."""
    if not re.fullmatch(r"[0-9A-Za-z][0-9A-Za-z._-]{0,99}", tag):
        print(f"'{tag}' is not a tag or a commit: letters, digits, '.', '_' and '-' only.", file=sys.stderr)
        return 1
    old = LEAD + CHECKED_IN_REF + "."
    for page in PAGES:
        path = ROOT / page.path
        text = path.read_text(encoding="utf-8")
        if text.count(old) != 1:
            print(
                f"{page.path} does not hold '{old}' exactly once: it is not a page that this script wrote.",
                file=sys.stderr,
            )
            return 1
        path.write_text(text.replace(old, LEAD + tag + "."), encoding="utf-8", newline="")
        print(f"{page.path}: names {tag}")
    return 0


def self_test() -> int:
    sample = f"<p>Source: {LEAD}{PLACEHOLDER}.</p>"
    done = with_ref(sample, CHECKED_IN_REF)
    assert PLACEHOLDER not in done and done.endswith(f"{LEAD}{CHECKED_IN_REF}.</p>"), done
    for bad in (sample + sample, "<p>nothing</p>"):
        try:
            with_ref(bad, "x")
        except Failure:
            continue
        raise AssertionError("with_ref accepted a template without exactly one placeholder")
    assert mistakes_in("p", "abc", ["a", "z"], ["b"]) == [
        "p: the page does not hold 'z'",
        "p: the page holds 'b', and must not",
    ]
    assert len({page.path for page in PAGES}) == len(PAGES)
    part = '<li class="license"><a href="x">pkg 1.0</a><pre class="license-text">Copyright (c) 2019 A</pre></li>'
    assert has_notice(part, "pkg", "Copyright (c) 2019 A") and not has_notice(part, "other", "Copyright")
    assert not has_notice(part, "pkg", "Copyright (c) <year>")
    assert LEAD + CHECKED_IN_REF + "." not in sample
    assert check_pins() == [], check_pins()
    print("licence_pages.py self-test: ok")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", nargs="?", choices=["check", "write", "fill"], default="check")
    parser.add_argument("tag", nargs="?", help="for `fill`: the tag of the release, or a commit")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    try:
        if args.self_test:
            return self_test()
        if args.command == "fill":
            if not args.tag:
                parser.error("fill needs the tag")
            return fill(args.tag)
        return write() if args.command == "write" else check()
    except Failure as failure:
        print(f"licence pages: {failure}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
