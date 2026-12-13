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
the page of one that has not, and tests what each says (VARIANTS below). The template marks the parts
that belong to one package (`<!-- if-package NAME -->`, see select()), so that the page of a program
that does not hold the engine, or SQLite, does not say that it does. Run it from anywhere in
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
from collections.abc import Sequence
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
    # Packages that the page has to list, and packages that it must not list. A package is listed
    # when a part of the page links to it as `>name 1.2.3<` (has_package), which the fixed text of
    # the template never does. Do not use a bare word here: the template's own text holds "servo".
    packages: list = field(default_factory=list)
    no_packages: list = field(default_factory=list)
    # Other strings that the page has to hold, and strings that it must not hold.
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
    packages: list = field(default_factory=list)
    no_packages: list = field(default_factory=list)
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
        packages=["servo", "servoshell", "mozjs_sys"],
        holds=["Libraries that are not Rust crates", "It is built on the "],
        # FreeType left the build in issue #108, and libpng, which came with it, too. A page may
        # hold neither again until a crate that carries it is added to the build.
        no_packages=["freetype-sys", "freetype"],
        lacks=["FreeType", "libpng"],
    ),
    Page(
        "preck-shell",
        "preck/shell/Cargo.toml",
        "preck/shell/LICENCES.html",
        packages=["servo", "preck-shell", "iced"],
        holds=["Libraries that are not Rust crates", "It is built on the "],
        notices=[(name, "Copyright 2019 Héctor Ramón, Iced contributors") for name in ICED_PACKAGES],
        no_packages=["freetype-sys", "freetype"],
        lacks=["FreeType", "libpng"],
    ),
    # preck-headless starts servoshell and does not link the engine, so its page names none of the
    # engine's packages, and the parts of the template that belong to them are left out (select).
    Page(
        "preck-headless",
        "preck/headless/Cargo.toml",
        "preck/headless/LICENCES.html",
        packages=["preck-headless"],
        no_packages=["servo", "mozjs_sys", "freetype-sys", "aws-lc-sys", "mozangle", "libsqlite3-sys"],
        holds=["This program starts the "],
        lacks=[
            "Libraries that are not Rust crates",
            "It is built on the ",
            "In every build",
            "FreeType",
        ],
    ),
]

# `boa` is a feature of preck-js that no program turns on yet. These two pages show what a program
# that turns it on will list, and that one that does not lists none of it.
VARIANTS = [
    Variant(
        "preck-js with the boa feature",
        "preck/js/Cargo.toml",
        features="boa",
        packages=["boa_engine", "wasmtime"],
        holds=["LLVM Exceptions to the Apache 2.0 License"],
        notices=[(name, "Copyright (c) 2019 Jason Williams") for name in BOA_PACKAGES],
    ),
    Variant(
        "preck-js without the boa feature",
        "preck/js/Cargo.toml",
        no_packages=["boa_engine", "wasmtime"],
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


def has_package(text: str, name: str) -> bool:
    """Whether the page lists the package `name` (any version): a link `>name 1.2.3<` of a licence.

    Only the packages that cargo-about lists have such a link. The words of the template do not
    (`servo.org`, `<code>mozjs_sys</code>`), so a page cannot pass for having a package because the
    template mentions it.
    """
    return re.search(r">" + re.escape(name) + r" [0-9][^<]*<", text) is not None


# `<!-- if-package a b -->`, `<!-- else -->` and `<!-- end-if -->`, each alone on its line in the
# template: what stands between them is on the page only when the program lists one of the packages
# named (a program that has none of them does not get a text that says it holds them). They nest.
MARKER = re.compile(r"^\s*<!-- (if-package(?: [^>]*?)?|else|end-if) -->\s*$")


def select(template_output: str) -> str:
    """The page for the packages that cargo-about listed: take out what belongs to packages that are not there."""
    lines = template_output.split("\n")
    # One entry for each open `if-package`: (whether the lines of the branch that is open are kept,
    # whether the `else` has been seen).
    stack: list = []
    kept = []
    for number, line in enumerate(lines, 1):
        marker = MARKER.match(line)
        if marker is None:
            if all(show for show, _ in stack):
                kept.append(line)
            continue
        what = marker.group(1)
        if what.startswith("if-package"):
            names = what.split()[1:]
            if not names:
                raise Failure(f"{TEMPLATE} line {number}: `if-package` names no package")
            stack.append((any(has_package(template_output, name) for name in names), False))
        elif what == "else":
            if not stack or stack[-1][1]:
                raise Failure(f"{TEMPLATE} line {number}: `else` without an `if-package`, or a second one")
            stack[-1] = (not stack[-1][0], True)
        else:
            if not stack:
                raise Failure(f"{TEMPLATE} line {number}: `end-if` without an `if-package`")
            stack.pop()
    if stack:
        raise Failure(f"{TEMPLATE}: an `if-package` is not closed with `end-if`")
    return "\n".join(kept)


def generate(manifest: str, features: str, ref: str = CHECKED_IN_REF) -> str:
    return with_ref(select(run_cargo_about(manifest, features)), ref)


def mistakes_in(
    name: str,
    text: str,
    holds: Sequence = (),
    lacks: Sequence = (),
    notices: Sequence = (),
    packages: Sequence = (),
    no_packages: Sequence = (),
) -> list:
    problems = []
    for package in packages:
        if not has_package(text, package):
            problems.append(f"{name}: the page does not list the package {package}")
    for package in no_packages:
        if has_package(text, package):
            problems.append(f"{name}: the page lists the package {package}, and must not")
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


def expectations(page: Page | Variant) -> dict:
    """What a page has to hold and what it must not, as the arguments of mistakes_in."""
    return {
        "holds": page.holds,
        "lacks": page.lacks,
        "notices": page.notices,
        "packages": page.packages,
        "no_packages": page.no_packages,
    }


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
        problems += mistakes_in(page.program, fresh, **expectations(page))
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
        problems += mistakes_in(variant.name, fresh, **expectations(variant))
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
        problems = mistakes_in(page.program, text, **expectations(page))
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
    # A package counts when a licence of the page links to it. The template's own words never do.
    words = '<p>See <a href="https://servo.org/">Servo</a>, the servo project, and <code>mozjs_sys</code> 1.0.</p>'
    link = '<li><a href="https://x/">servo 0.1.0</a></li>'
    assert not has_package(words, "servo") and not has_package(words, "mozjs_sys")
    assert has_package(words + link, "servo") and not has_package(words + link, "serv")
    assert not has_package(words + '<a href="y">servo-media 0.1.0</a>', "servo")
    assert mistakes_in("p", words, packages=["servo"]) == ["p: the page does not list the package servo"]
    assert mistakes_in("p", words + link, no_packages=["servo"]) == [
        "p: the page lists the package servo, and must not"
    ]
    assert mistakes_in("p", words + link, packages=["servo"], no_packages=["mozjs_sys"]) == []
    # Parts of the template that belong to a package are left out when the program lacks it.
    template = "\n".join(
        [
            "a",
            "  <!-- if-package servo -->",
            "engine",
            "  <!-- else -->",
            "separate",
            "  <!-- end-if -->",
            "  <!-- if-package mozjs_sys zstd-sys -->",
            "native",
            "  <!-- if-package zstd-sys -->",
            "zstd",
            "  <!-- end-if -->",
            "  <!-- end-if -->",
            "z",
        ]
    )
    zstd = '<a href="y">zstd-sys 1.0</a>'
    assert select(template + "\n" + link) == "a\nengine\nz\n" + link
    assert select(template) == "a\nseparate\nz"
    assert select(template + "\n" + zstd) == "a\nseparate\nnative\nzstd\nz\n" + zstd
    for bad in ("<!-- if-package a -->", "<!-- end-if -->", "<!-- else -->", "<!-- if-package -->"):
        try:
            select(bad)
        except Failure:
            continue
        raise AssertionError(f"select accepted {bad}")
    # The template itself: its markers are all closed, and none is left on any page.
    template_text = (ROOT / TEMPLATE).read_text(encoding="utf-8")
    assert template_text.count("<!-- if-package ") == template_text.count("<!-- end-if -->") > 0
    assert "<!-- if-package" not in select(template_text) and "<!-- end-if" not in select(template_text)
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
