# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Asks the compiler which files of the scripting crates fail on Boa, and what they lack: a measurement.

Usage:
  python3 script_on_boa.py report <checkout> <cargo output> [<cargo output> ...] [--files]
  python3 script_on_boa.py names <checkout> <cargo output> [<cargo output> ...] [--all]

Milestone 4 of docs/design/boa-swap.md is "the scripting crates build on Boa", and since issue 14 they do:
`./mach build --features boa` gives a servoshell, and CI checks it (docs/checks.md). The measurement of section 4 of
docs/design/boa-swap/milestone-4.md was made while they did not, with the lists of files that failed (decision D2)
and a ratchet that held them. Issue 14 removed the lists, the ratchet, `manifests` and `stand-ins` (which gave the
crates the engine features in a checkout that did not have them, and made two edits to let `script_bindings` build)
and `script_on_boa.sh`: the features are real now. What is left reads the compiler's messages, for a measurement of
a change that makes the build fail again (the monthly merge of Servo, a new crate of the engine):

  cargo check --offline -p servoshell --no-default-features --features boa,default_engine,media-gstreamer \\
      --keep-going --message-format=json > servoshell.json

* `report` reads one or more such files, takes each error of the four scripting crates, finds the file of the crate
  it is in (following macro expansions back to the crate's own text), and groups the files by what the errors say
  they lack: a name of `js` that the stand-in does not have (by module of `js`), a name of `script_bindings` or of
  the generated code that the Boa build does not have, another name that does not resolve, or an error of types
  (a name that exists and does not fit). The order of the groups follows the number of files.

A file with an unresolved name may hide errors of types behind it: rustc does not type-check what it could not
resolve. The count is therefore of files that fail now, and of the first thing each lacks; it falls as names are
added, and errors of types can appear as it does.

* `names` reads the same files and lists every name that an error of resolution highlights (all the names of an
  import, not only the first, which is what `report` groups by), with the files that lack it; only names that more
  than one file lacks, unless `--all`. Milestone 4's document, section 6.1, maps the files to issues with it.
"""

import collections
import json
import os
import re
import sys
from collections.abc import Iterator

CRATES = {
    "servo-script": "script",
    "servo-script-bindings": "script_bindings",
    "servo-script-webcrypto": "script_webcrypto",
    "servo-script-webgpu": "script_webgpu",
}
RESOLUTION = {"E0405", "E0407", "E0412", "E0422", "E0423", "E0425", "E0432", "E0433", "E0531", "E0532", "E0603"}
TICKED = re.compile(r"`([^`]+)`")
JS_MODULES = (
    "jsapi",
    "rust",
    "wrappers2",
    "wrappers",
    "glue",
    "typedarray",
    "jsval",
    "conversions",
    "gc",
    "jsid",
    "panic",
    "error",
    "context",
    "realm",
    "offthread",
    "dom",
)


def crate_file(root: str, crate_dir: str, first: dict) -> str | None:
    """The file of the crate that a span is in, following macro expansions back to the crate's own text."""
    span: dict | None = first
    while span:
        name = span["file_name"]
        path = os.path.normpath(name if os.path.isabs(name) else os.path.join(root, name))
        relative = os.path.relpath(path, root)
        if relative.startswith(os.path.join("components", crate_dir) + os.sep):
            return relative
        expansion = span.get("expansion")
        span = expansion["span"] if expansion else None
    return None


def generated_file(span: dict) -> str | None:
    """A file that a build script wrote (the generator's output, copied into each crate's `OUT_DIR`)."""
    name = span["file_name"]
    if "/out/" in name:
        return "generated: " + name.split("/out/", 1)[-1]
    return None


def lacks(message: dict) -> tuple[str, str]:
    """(group, name) of what an error says is lacking."""
    code = (message.get("code") or {}).get("code") or ""
    text = message["message"]
    ticked = TICKED.findall(text)
    if code in RESOLUTION or text.startswith(("unresolved import", "failed to resolve", "cannot find")):
        joined = " ".join(ticked)
        name = ticked[0] if ticked else text
        js_path = next((t for t in ticked if t == "js" or t.startswith("js::")), None)
        if js_path is not None or re.search(r"in (module|crate) `(js|js::[^`]*)`", text):
            module = "?"
            for t in ticked:
                parts = t.split("::")
                if parts[0] == "js" and len(parts) > 1:
                    module = parts[1]
                    if module == "rust" and len(parts) > 2 and parts[2] in ("wrappers2", "wrappers"):
                        module = "rust::" + parts[2]
                    break
                if parts[0] in JS_MODULES:
                    module = parts[0]
            return f"a name of js::{module}", name
        if "script_bindings" in joined or "bindings::codegen" in joined or "GenericBindings" in joined:
            return "a name of script_bindings or of the generated code", name
        if any(t in ("jsapi", "wrappers2", "glue", "typedarray", "jsval") for t in ticked):
            return f"a name of js::{next(t for t in ticked if t in JS_MODULES)}", name
        return "another name that does not resolve", name
    return f"an error of types ({code or 'no code'})", text.split("\n")[0][:120]


def package_of(record: dict) -> str | None:
    """The scripting crate (its package name) that a cargo message is about, or None for any other package.

    The package id is `path+file:///<checkout>/components/script#servo-script@0.9.0`, or in the older form
    `servo-script 0.9.0 (path+file:///...)`. The name is matched whole: `servo-script-traits` is another package.
    """
    package_id = record.get("package_id", "")
    return next((p for p in CRATES if re.search(rf"(?:^|#){re.escape(p)}(?:@| )", package_id)), None)


def read_errors(root: str, paths: list[str]) -> Iterator[tuple[str, str, str, str, str]]:
    """(crate, file, group, name, code) for each error of the scripting crates; files deduplicated by message."""
    seen = set()
    for path in paths:
        with open(path, encoding="utf-8", errors="replace") as handle:
            for line in handle:
                line = line.strip()
                if not line.startswith("{"):
                    continue
                try:
                    record = json.loads(line)
                except json.JSONDecodeError:
                    continue
                if record.get("reason") != "compiler-message":
                    continue
                message = record["message"]
                if message.get("level") != "error" or not message.get("spans"):
                    continue
                package = package_of(record)
                if package is None:
                    continue
                crate_dir = CRATES[package]
                primary = next((s for s in message["spans"] if s.get("is_primary")), message["spans"][0])
                file = crate_file(root, crate_dir, primary) or generated_file(primary) or primary["file_name"]
                group, name = lacks(message)
                code = (message.get("code") or {}).get("code") or ""
                key = (file, primary.get("line_start"), primary.get("column_start"), message["message"])
                if key in seen:
                    continue
                seen.add(key)
                yield crate_dir, file, group, name, code


def rust_files(root: str, crate_dir: str) -> int:
    count = 0
    for directory, _, names in os.walk(os.path.join(root, "components", crate_dir)):
        if os.sep + "target" in directory:
            continue
        count += sum(1 for name in names if name.endswith(".rs"))
    return count


def engine_call_files(root: str) -> list[str]:
    files = []
    for name in ("engine_calls.txt", "engine_calls_by_path.txt"):
        with open(os.path.join(root, "etc", "ci", name), encoding="utf-8") as handle:
            files += [line.strip() for line in handle if line.strip() and not line.startswith("#")]
    return files


def report(root: str, paths: list[str], list_files: bool) -> None:
    errors = list(read_errors(root, paths))
    by_file: dict[str, list[tuple[str, str, str]]] = collections.defaultdict(list)
    crate_of: dict[str, str] = {}
    for crate_dir, file, group, name, code in errors:
        by_file[file].append((group, name, code))
        crate_of[file] = crate_dir

    print(f"errors of the scripting crates: {len(errors)}; files with at least one: {len(by_file)}")
    print()
    print("By crate (Rust files of the crate; files with an error; errors):")
    for crate_dir in CRATES.values():
        files = [f for f in by_file if crate_of[f] == crate_dir]
        print(
            f"  {crate_dir:18} {rust_files(root, crate_dir):5} files; {len(files):4} with an error; "
            f"{sum(len(by_file[f]) for f in files):5} errors"
        )

    groups: dict[str, set[str]] = collections.defaultdict(set)
    errors_in: collections.Counter[str] = collections.Counter()
    only: collections.Counter[str] = collections.Counter()
    for file, items in by_file.items():
        file_groups = {group for group, _, _ in items}
        for group in file_groups:
            groups[group].add(file)
        for group, _, _ in items:
            errors_in[group] += 1
        if len(file_groups) == 1:
            only[next(iter(file_groups))] += 1
    print()
    print("By what the files lack (files with such an error; files with nothing else; errors):")
    for group in sorted(groups, key=lambda g: (-len(groups[g]), g)):
        print(f"  {len(groups[group]):4} {only[group]:4} {errors_in[group]:5}  {group}")

    names: dict[str, set[str]] = collections.defaultdict(set)
    for file, items in by_file.items():
        for group, name, _ in items:
            if not group.startswith("an error of types"):
                names[name].add(file)
    print()
    print(f"Names that do not resolve: {len(names)}; the ones that most files lack:")
    for name in sorted(names, key=lambda n: (-len(names[n]), n))[:40]:
        print(f"  {len(names[name]):4}  {name}")

    calls = engine_call_files(root)
    failing = [f for f in calls if f in by_file]
    print()
    print(f"Of the {len(calls)} files that call the engine's API directly: {len(failing)} with an error")
    for file in calls:
        with open(os.path.join(root, file), encoding="utf-8") as handle:
            lines = sum(1 for _ in handle)
        state = f"{len(by_file[file]):4} errors" if file in by_file else "   builds"
        print(f"  {lines:6} lines {state}  {file}")

    if list_files:
        print()
        print("Files with an error (errors; groups):")
        for file in sorted(by_file, key=lambda f: (-len(by_file[f]), f)):
            groups_of = collections.Counter(group for group, _, _ in by_file[file])
            text = "; ".join(f"{g} {n}" for g, n in groups_of.most_common())
            print(f"  {len(by_file[file]):4}  {file}: {text}")


def unresolved_names(root: str, paths: list[str]) -> dict[str, set[str]]:
    """Every name that an error of resolution highlights (all of them, not only the first), with the files."""
    users: dict[str, set[str]] = collections.defaultdict(set)
    for path in paths:
        with open(path, encoding="utf-8", errors="replace") as handle:
            for line in handle:
                if not line.startswith("{"):
                    continue
                try:
                    record = json.loads(line)
                except json.JSONDecodeError:
                    continue
                if record.get("reason") != "compiler-message":
                    continue
                message = record["message"]
                if message.get("level") != "error" or not message.get("spans"):
                    continue
                code = (message.get("code") or {}).get("code") or ""
                text = message["message"]
                if code not in RESOLUTION and not text.startswith(
                    ("unresolved import", "failed to resolve", "cannot find")
                ):
                    continue
                package = package_of(record)
                if package is None:
                    continue
                crate_dir = CRATES[package]
                for span in message["spans"]:
                    file = crate_file(root, crate_dir, span) or generated_file(span) or span["file_name"]
                    for piece in span.get("text", []):
                        name = piece["text"][piece["highlight_start"] - 1 : piece["highlight_end"] - 1]
                        name = name.split(" as ")[0].split("::")[-1].strip()
                        if name:
                            users[name].add(file)
    return users


def names(root: str, paths: list[str], every: bool) -> None:
    users = unresolved_names(root, paths)
    shown = {n: f for n, f in users.items() if every or len(f) > 1}
    print(
        f"Names that do not resolve: {len(users)}; lacked by more than one file: "
        f"{sum(1 for f in users.values() if len(f) > 1)}"
    )
    for name in sorted(shown, key=lambda n: (-len(shown[n]), n)):
        print(f"  {name}: {', '.join(sorted(shown[name]))}")


def main() -> None:
    if len(sys.argv) >= 4 and sys.argv[1] == "report":
        rest = [a for a in sys.argv[3:] if not a.startswith("--")]
        report(sys.argv[2], rest, "--files" in sys.argv[3:])
    elif len(sys.argv) >= 4 and sys.argv[1] == "names":
        rest = [a for a in sys.argv[3:] if not a.startswith("--")]
        names(sys.argv[2], rest, "--all" in sys.argv[3:])
    else:
        print(__doc__)
        sys.exit(2)


if __name__ == "__main__":
    main()
