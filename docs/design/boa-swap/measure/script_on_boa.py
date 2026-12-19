# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Asks the compiler which files of the scripting crates do not build on Boa yet, and what they lack.

Usage:
  python3 script_on_boa.py ratchet <checkout> <cargo output> [<cargo output> ...] [--lists <directory>]
  python3 script_on_boa.py --self-test
  python3 script_on_boa.py manifests <checkout> [--without-webcrypto]
  python3 script_on_boa.py stand-ins <checkout>
  python3 script_on_boa.py report <checkout> <cargo output> [<cargo output> ...] [--files]
  python3 script_on_boa.py names <checkout> <cargo output> [<cargo output> ...] [--all]

`script_on_boa.sh`, beside this file, runs the whole measurement in a checkout (milestone 4's document, section 10).

**The ratchet** (milestone 4's document, decision D2) is what CI runs, in the Clippy-style job, after two checks, each
with its cargo output as a file (`ratchet` takes both):

  cargo check --locked -p servo-script --no-default-features --features boa,webgpu,webgl,gamepad,devtools \\
      --keep-going --message-format=json > boa.json
  python3 script_on_boa.py manifests . --without-webcrypto
  cargo check -p servo-script --no-default-features --features boa,webgl,gamepad,devtools \\
      --keep-going --message-format=json > boa-script.json

`script` depends on `script_webcrypto` and, with `webgpu`, on `script_webgpu`, but cargo does not build a crate whose
dependency failed, even with `--keep-going`: the first check reaches `script_bindings`, `script_webcrypto` and
`script_webgpu` and stops there, and `script` is not compiled (section 4.1 of the document had to work round this the
same way). The second check, in a copy of the checkout that is thrown away, takes `script_webcrypto` out of `script`
(and leaves `webgpu` off) so that `script` itself is compiled. The one error that this causes, `script_webcrypto`
unresolved in `components/script/dom/webcrypto/mod.rs`, is not counted. The `webgpu` and `subtlecrypto` files of
`script` are not compiled by it: they are reached by the first check when `script_webgpu` and `script_webcrypto`
build, which issue 13 brings about. Issue 14 removes the second check, `manifests` and the lists. The files that do
not build on Boa yet are listed, one list for each issue
of milestone 4 that owns a failing file, in `boa-not-yet/issue-NN.txt` beside this script (NN is the issue's number in
the document; one path to a line, relative to the checkout, in sorted order; `#` starts a comment; a file that a build
script wrote is `generated: <crate>/<path below its OUT_DIR>`). `ratchet` fails

* when a file has an error and is in no list (a change on SpiderMonkey broke a file that built on Boa, or a new file
  does not build): the message names the file and says which lists exist;
* when a file is in a list and has no error (it builds now): the message names the list it is in, so that the pull
  request that made it build takes it off;
* when a file is in two lists, a list is out of order or holds a path twice, or a list is not called `issue-NN.txt`;
* when the cargo output has no `build-finished` message, does not reach one of the four crates, or has an error
  outside them (the check did not get as far as it should, and the lists cannot be compared with it).

So a list only shrinks, and a pull request that changes what builds changes the lists in the same commit.

*Whose list a pull request edits* (D2). A pull request edits its own issue's list, and other issues' lists in two cases
only, because its change alters what the compiler sees in files it does not own: (a) it **takes off any list the
files that its change makes build**; (b) it **puts on the owner's list the files that its change makes fail** (a name
added can bring out errors that the compiler could not see before, because rustc does not type-check what it could
not resolve), and a file that is in no issue's row of section 6 goes on the list of the issue whose change made it
fail. It edits nothing else in those files. Its text names each file it moved, from which list to which, and the
owner's issue is told in a comment; a file that fails after its owner's issue is merged gets a follow-up issue,
proposed in the pull request. The monthly merge may add files to a list, and says so. The last issue of the
milestone that builds the whole of `servoshell` on Boa (issue 14) removes the lists, and the step becomes a plain
`cargo check` that passes.

`--self-test` tries the ratchet on made-up cargo output and lists, in a temporary directory, and fails unless it
fails each time it should and passes when it should.

Milestone 4 of docs/design/boa-swap.md is "the scripting crates build on Boa". `script`, `script_webcrypto`,
`script_webgpu`, `servo` and `servoshell` have the features `spidermonkey` and `boa` since issue 1 of the milestone,
as `script_bindings` has had them since milestone 3. The commands below are the measurement of the document's
section 4, made before that, and are kept for repeating it:

* `manifests` gives the three crates the features in a checkout that does not have them yet. With the features in
  the checkout (since issue 1) it changes nothing, except with `--without-webcrypto`, which takes `script_webcrypto`
  out of `script` (the dependency, its `subtlecrypto` feature and its engine features), so that `script` is checked
  even when `script_webcrypto` does not build (its uses in `script` then fail to resolve, and are counted as what
  they are). Run it in a copy that is thrown away, or `git checkout` the manifests afterwards.

* `stand-ins` makes two edits **for the measurement only**, so that `script_bindings` builds with every web
  feature on Boa and the crates behind it are reached (milestone 4's document, section 4.1): `Finger`'s trace in
  `components/script_bindings/trace.rs` is written as `Hand`'s is (`mark_custom:`), and a `TypedArray` on the
  stack (`TypedArray<T, *mut JSObject>`, which the dictionaries of `SubtleCrypto` hold) is given a `Trace` that
  traces nothing. The second is **not** a fix: a dictionary member must keep its buffer alive (issue 2 of the
  document). `git checkout` the two files afterwards.

Then `cargo check` writes its messages as JSON, for example:

  cargo check --offline -p servo-script --no-default-features --features boa,<the web features> \\
      --message-format=json > script.json

(`--offline` and not `--locked`: without `script_webcrypto` the lock file changes.)

* `report` reads one or more such files, takes each error of the four crates, finds the file of the crate it is
  in (following macro expansions back to the crate's own text), and groups the files by what the errors say they
  lack: a name of `js` that the stand-in does not have (by module of `js`), a name of `script_bindings` or of the
  generated code that the Boa build does not have, another name that does not resolve, or an error of types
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
from collections.abc import Callable, Iterator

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

# What `manifests` writes. The features are those that `script_bindings` has (milestone 3, issue 5).
JS_BY_PATH = (
    'js = { package = "preck-js", path = "../../preck/js", default-features = false, features = ["intl", "libz-sys"] }'
)
ENGINE_FEATURES = {
    "script": (
        ["js/spidermonkey", "script_bindings/spidermonkey", "malloc_size_of/spidermonkey"],
        ["js/boa", "script_bindings/boa", "malloc_size_of/boa"],
    ),
    "script_webcrypto": (
        ["js/spidermonkey", "script_bindings/spidermonkey", "malloc_size_of/spidermonkey"],
        ["js/boa", "script_bindings/boa", "malloc_size_of/boa"],
    ),
    "script_webgpu": (
        ["js/spidermonkey", "script_bindings/spidermonkey", "malloc_size_of/spidermonkey"],
        ["js/boa", "script_bindings/boa", "malloc_size_of/boa"],
    ),
}


def edit(path: str, change: Callable[[str], str]) -> None:
    with open(path, encoding="utf-8") as file:
        text = file.read()
    new = change(text)
    if new == text:
        raise SystemExit(f"{path}: nothing to change; is it already rewritten?")
    with open(path, "w", encoding="utf-8") as file:
        file.write(new)
    print(f"rewritten: {path}")


def manifests(root: str, without_webcrypto: bool) -> None:
    script_manifest = os.path.join(root, "components", "script", "Cargo.toml")
    with open(script_manifest, encoding="utf-8") as handle:
        has_features = re.search(r"^boa = ", handle.read(), flags=re.M) is not None
    if has_features:
        # Issue 1 of milestone 4 made the features real; there is nothing to give the crates.
        if without_webcrypto:
            drop_webcrypto(root)
        else:
            print("the scripting crates have the features `spidermonkey` and `boa` already: nothing to rewrite")
        return

    def root_manifest(text: str) -> str:
        # Each scripting crate that another one depends on chooses no engine of its own; the crate that depends
        # on it hands its own choice on.
        for crate in ("script_bindings", "script_webcrypto", "script_webgpu"):
            package = "servo-" + crate.replace("_", "-")
            text = re.sub(
                rf'^({crate} = \{{ package = "{package}", [^}}]*?)( \}})$',
                r"\1, default-features = false\2",
                text,
                count=1,
                flags=re.M,
            )
        return text

    edit(os.path.join(root, "Cargo.toml"), root_manifest)

    for crate, (spidermonkey, boa) in ENGINE_FEATURES.items():
        spidermonkey, boa = list(spidermonkey), list(boa)
        if crate == "script":
            spidermonkey.append("script_webgpu?/spidermonkey")
            boa.append("script_webgpu?/boa")
            if not without_webcrypto:
                spidermonkey.append("script_webcrypto/spidermonkey")
                boa.append("script_webcrypto/boa")

        def change(text: str, spidermonkey: list[str] = spidermonkey, boa: list[str] = boa, crate: str = crate) -> str:
            text = re.sub(r"^js = \{ workspace = true \}$", JS_BY_PATH, text, count=1, flags=re.M)
            if crate == "script" and without_webcrypto:
                text = re.sub(r"^script_webcrypto = .*\n", "", text, count=1, flags=re.M)
                text = re.sub(
                    r'^subtlecrypto = \["script_webcrypto/subtlecrypto"\]$', "subtlecrypto = []", text, flags=re.M
                )
            features = (
                f'default = ["spidermonkey"]\nspidermonkey = {json.dumps(spidermonkey)}\nboa = {json.dumps(boa)}\n'
            )
            if re.search(r"^\[features\]$", text, flags=re.M):
                return re.sub(r"^\[features\]\n", "[features]\n" + features, text, count=1, flags=re.M)
            return text.rstrip("\n") + "\n\n[features]\n" + features

        edit(os.path.join(root, "components", crate, "Cargo.toml"), change)


def drop_webcrypto(root: str) -> None:
    """Takes `script_webcrypto` out of `script`'s manifest, for the measurement only (see `manifests`)."""

    def change(text: str) -> str:
        text = re.sub(r"^script_webcrypto = .*\n", "", text, count=1, flags=re.M)
        text = re.sub(r'^\s*"script_webcrypto/(spidermonkey|boa)",\n', "", text, flags=re.M)
        return re.sub(r'^subtlecrypto = \["script_webcrypto/subtlecrypto"\]$', "subtlecrypto = []", text, flags=re.M)

    edit(os.path.join(root, "components", "script", "Cargo.toml"), change)


# The two measurement-only edits of `stand-ins` (see the module's documentation).
FINGER_BEFORE = "unsafe impl<J> CustomTraceable for Finger<J>"
TYPED_ARRAY_TRACE = """
// Measurement only (milestone 4, docs/design/boa-swap/milestone-4.md, section 4.1): NOT a fix.
impl<T: TypedArrayElement> Finalize for TypedArray<T, *mut JSObject> {}
// SAFETY: measurement only; nothing is run.
unsafe impl<T: TypedArrayElement> Trace for TypedArray<T, *mut JSObject> {
    boa_gc::empty_trace!();
}
"""


def stand_ins(root: str) -> None:
    def finger(text: str) -> str:
        start = text.index(FINGER_BEFORE)
        plain = "js::custom_trace!(this, mark, {"
        at = text.index(plain, start)
        return text[:at] + "js::custom_trace!(this, mark, mark_custom: CustomTraceable, {" + text[at + len(plain) :]

    edit(os.path.join(root, "components", "script_bindings", "trace.rs"), finger)
    edit(os.path.join(root, "preck", "js", "src", "boa", "typedarray.rs"), lambda text: text + TYPED_ARRAY_TRACE)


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


LISTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "boa-not-yet")
LIST_NAME = re.compile(r"issue-(\d\d)\.txt")
# The one error that `manifests . --without-webcrypto` causes (the file, the name, the error code): the ratchet's second
# check takes `script_webcrypto` out of `script`, and the alias file of `script` that names it cannot resolve it.
WITHOUT_WEBCRYPTO = ("components/script/dom/webcrypto/mod.rs", "script_webcrypto", "E0433")


def ratchet_key(crate_dir: str, file: str) -> str:
    """The name of a file in a list: its path in the checkout, or `generated: <crate>/<path below OUT_DIR>`."""
    if file.startswith("generated: "):
        return f"generated: {crate_dir}/{file[len('generated: ') :]}"
    return file


def read_lists(lists: str) -> tuple[dict[str, str], list[str]]:
    """The files of each list of D2 by file name, with the name of the list that holds each, and the problems."""
    listed: dict[str, str] = {}
    problems: list[str] = []
    names = sorted(os.listdir(lists)) if os.path.isdir(lists) else []
    for name in names:
        if not LIST_NAME.fullmatch(name):
            problems.append(f"{name}: a list must be called issue-NN.txt, NN the number of its issue in section 7")
            continue
        with open(os.path.join(lists, name), encoding="utf-8") as handle:
            previous = ""
            for number, line in enumerate(handle, 1):
                entry = line.strip()
                if not entry or entry.startswith("#"):
                    continue
                if entry in listed and listed[entry] == name:
                    problems.append(f"{name}, line {number}: {entry} is in the list twice")
                elif entry in listed:
                    problems.append(f"{entry} is in two lists, {listed[entry]} and {name}: a file has one owner")
                elif entry < previous:
                    problems.append(f"{name}, line {number}: {entry} is out of order (one path to a line, sorted)")
                listed.setdefault(entry, name)
                previous = max(previous, entry)
    return listed, problems


def ratchet(root: str, paths: list[str], lists: str) -> list[str]:
    """What is wrong when the cargo output `paths` is compared with the lists of D2; an empty list is a pass."""
    listed, problems = read_lists(lists)
    finished = 0
    reached: set[str] = set()
    outside: list[str] = []
    for path in paths:
        with open(path, encoding="utf-8", errors="replace") as handle:
            for line in handle:
                if not line.startswith("{"):
                    continue
                try:
                    record = json.loads(line)
                except json.JSONDecodeError:
                    continue
                reason = record.get("reason")
                finished += reason == "build-finished"
                if reason not in ("compiler-artifact", "compiler-message"):
                    continue
                package = package_of(record)
                if package is not None:
                    reached.add(package)
                    continue
                message = record.get("message", {})
                if reason == "compiler-message" and message.get("level") == "error" and message.get("spans"):
                    name = record.get("package_id", "").rsplit("/", 1)[-1]
                    outside.append(f"{name}: {message['message'].splitlines()[0]}")
    if finished < len(paths):
        problems.append(
            f"{len(paths) - finished} of the {len(paths)} cargo output(s) has no `build-finished` message: cargo did "
            "not get as far as building (a manifest, the lock file or a download failed?), so the lists cannot be "
            "compared with it"
        )
    for package in CRATES:
        if finished and package not in reached:
            problems.append(f"the cargo output does not reach {package}: a crate below it failed, or it is not checked")
    for message in dict.fromkeys(outside):
        problems.append(f"an error outside the four scripting crates, {message}: fix it before the lists mean anything")
    if outside or finished < len(paths) or any(p not in reached for p in CRATES):
        return problems

    failing: dict[str, int] = collections.Counter()
    for crate_dir, file, _, name, code in read_errors(root, paths):
        if (file, name, code) == WITHOUT_WEBCRYPTO:
            continue
        failing[ratchet_key(crate_dir, file)] += 1
    names = ", ".join(sorted(set(listed.values()))) or "none"
    for file in sorted(failing):
        if file not in listed:
            problems.append(
                f"{file} has {failing[file]} error(s) on Boa and is in no list ({names}): a pull request puts on the "
                "list of the issue that owns the file (section 6 of docs/design/boa-swap/milestone-4.md), or, for a "
                "file in no row, of the issue whose change made it fail, the files that its change makes fail, and "
                "says so in its text (D2); otherwise fix the error"
            )
    for file, name in sorted(listed.items()):
        if file not in failing:
            problems.append(
                f"{file} is in {name} and has no error on Boa: take it off the list, in the same commit that makes it "
                "build (D2)"
            )
    return problems


def ratchet_main(argv: list[str]) -> int:
    lists = LISTS
    if "--lists" in argv:
        index = argv.index("--lists")
        if index + 1 >= len(argv):
            print(__doc__)
            return 2
        lists = argv[index + 1]
        del argv[index : index + 2]
    if len(argv) < 2:
        print(__doc__)
        return 2
    root, outputs = argv[0], argv[1:]
    problems = ratchet(root, outputs, lists)
    for problem in problems:
        print(f"ratchet: {problem}", file=sys.stderr)
    listed, _ = read_lists(lists)
    if problems:
        print(f"ratchet: {len(problems)} problem(s); {len(listed)} file(s) are listed in {lists}", file=sys.stderr)
        return 1
    print(f"ratchet: the {len(listed)} listed file(s) are exactly the files with an error on Boa")
    return 0


def self_test() -> int:
    """Runs the ratchet on made-up cargo output and lists, and says what went wrong."""
    import tempfile

    def record(reason: str, package: str, **more: object) -> str:
        directory = {"servo-script": "script"}.get(package, package.removeprefix("servo-").replace("-", "_"))
        package_id = f"path+file:///checkout/components/{directory}#{package}@0.9.0"
        return json.dumps({"reason": reason, "package_id": package_id, **more})

    def error(
        package: str, file: str, text: str = "unresolved import `js::jsapi::CallArgs`", code: str = "E0432"
    ) -> str:
        span = {"file_name": file, "is_primary": True, "line_start": 1, "column_start": 1, "expansion": None}
        message = {"level": "error", "message": text, "code": {"code": code}, "spans": [span]}
        return record("compiler-message", package, message=message)

    def output(*lines: str, finished: bool = True, reach: bool = True) -> str:
        crates = [record("compiler-artifact", package) for package in CRATES] if reach else []
        return "\n".join([*crates, *lines, *([json.dumps({"reason": "build-finished", "success": False})] * finished)])

    script = "servo-script"
    webgpu = "servo-script-webgpu"
    a, b = "components/script/dom/a.rs", "components/script/dom/b.rs"
    alias = WITHOUT_WEBCRYPTO[0]
    entry = "generated: script_webgpu/ConcreteInheritTypes.rs"
    fails_a, fails_ab = output(error(script, a)), output(error(script, a), error(script, b))
    fails_generated = output(error(webgpu, "/t/out/ConcreteInheritTypes.rs"))
    list_a, list_ab = {"issue-04.txt": f"{a}\n"}, {"issue-04.txt": f"{a}\n{b}\n"}
    # (what is tried, the cargo output, the lists, the text that the problems must have; None is a pass)
    cases: list[tuple[str, str | list[str], dict[str, str], str | None]] = [
        ("every failing file is listed", fails_ab, list_ab, None),
        ("no file fails and no list", output(), {}, None),
        ("a comment and a blank line in a list", fails_a, {"issue-04.txt": f"# why\n\n{a}\n"}, None),
        ("two errors in one file are one file", output(error(script, a), error(script, a)), list_a, None),
        ("a generated file, listed", fails_generated, {"issue-02.txt": f"{entry}\n"}, None),
        ("a failing file is in no list", fails_ab, list_a, f"{b} has 1 error(s)"),
        ("a failing file and no list at all", fails_a, {}, f"{a} has 1 error(s)"),
        ("a listed file builds", fails_a, list_ab, f"{b} is in issue-04.txt and has no error"),
        ("a file is in two lists", fails_a, {**list_a, "issue-05.txt": f"{a}\n"}, "is in two lists"),
        ("a list out of order", fails_ab, {"issue-04.txt": f"{b}\n{a}\n"}, "out of order"),
        ("a path twice in a list", fails_a, {"issue-04.txt": f"{a}\n{a}\n"}, "is in the list twice"),
        ("a list with another name", fails_a, {"issue-4.txt": f"{a}\n"}, "must be called issue-NN.txt"),
        ("a generated file, not listed", fails_generated, {}, f"{entry} has 1 error(s)"),
        ("no build-finished", output(error(script, a), finished=False), list_a, "no `build-finished`"),
        ("crates that are not reached", output(error(script, a), reach=False), list_a, "does not reach"),
        (
            "an error in another crate",
            output(error("servo-script-bindings-x", "components/x/a.rs"), error(script, a)),
            list_a,
            "outside the four scripting crates",
        ),
        (
            "two outputs, the files of both listed",
            [output(error(webgpu, "components/script_webgpu/a.rs")), output(error(script, a), reach=False)],
            {"issue-04.txt": f"{a}\n", "issue-13.txt": "components/script_webgpu/a.rs\n"},
            None,
        ),
        (
            "two outputs, the second has no build-finished",
            [output(), output(error(script, a), finished=False, reach=False)],
            list_a,
            "1 of the 2 cargo output(s) has no `build-finished`",
        ),
        (
            "the error that `--without-webcrypto` causes is not counted",
            [output(), output(error(script, alias, "cannot find module or crate `script_webcrypto`", "E0433"))],
            {},
            None,
        ),
        (
            "another error in the same file is counted",
            output(error(script, alias, "unresolved import `js::jsapi::CallArgs`")),
            {},
            f"{alias} has 1 error(s)",
        ),
    ]
    wrong = 0
    with tempfile.TemporaryDirectory() as directory:
        for number, (what, text, files, wanted) in enumerate(cases):
            case = os.path.join(directory, str(number))
            lists = os.path.join(case, "boa-not-yet")
            os.makedirs(lists)
            for name, content in files.items():
                with open(os.path.join(lists, name), "w", encoding="utf-8") as handle:
                    handle.write(content)
            cargo = []
            for index, output_text in enumerate([text] if isinstance(text, str) else text):
                cargo.append(os.path.join(case, f"cargo{index}.json"))
                with open(cargo[-1], "w", encoding="utf-8") as handle:
                    handle.write(output_text + "\n")
            problems = ratchet("/checkout", cargo, lists)
            if wanted is None:
                ok = not problems
            else:
                ok = any(wanted in problem for problem in problems)
            if not ok:
                wrong += 1
                print(f"self-test: {what}: expected {'a pass' if wanted is None else repr(wanted)}, got {problems}")
    if wrong:
        print(f"script_on_boa.py --self-test: {wrong} of {len(cases)} case(s) went wrong.")
        return 1
    print(f"script_on_boa.py --self-test: all {len(cases)} cases passed or failed as they should.")
    return 0


def main() -> None:
    if len(sys.argv) == 2 and sys.argv[1] == "--self-test":
        sys.exit(self_test())
    if len(sys.argv) >= 4 and sys.argv[1] == "ratchet":
        sys.exit(ratchet_main(sys.argv[2:]))
    if len(sys.argv) >= 3 and sys.argv[1] == "manifests":
        manifests(sys.argv[2], "--without-webcrypto" in sys.argv[3:])
    elif len(sys.argv) == 3 and sys.argv[1] == "stand-ins":
        stand_ins(sys.argv[2])
    elif len(sys.argv) >= 4 and sys.argv[1] == "report":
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
