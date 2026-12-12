# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Asks the compiler which of the names that the scripting crates take from `js` exist on Boa.

Usage:
  python3 names_on_boa.py probe <checkout> <probe.rs>
  python3 names_on_boa.py report <checkout> <compiler output>
  python3 names_on_boa.py names <checkout> <compiler output>   (the names that the Boa back end stubs on)

`probe` reads the files of `components/script_bindings` (the crate that milestone 3 must build on
Boa), the other three scripting crates, and `codegen/codegen.py` (whose templates name things
that the generated code takes from `js`), and writes one `use js::path::Name as _;` for each
distinct name. A name is a path that a `use js::…` statement imports, or that a file spells out
by path elsewhere (`js::jsapi::JS_foo(..)`); macros (`js::rooted!`) are left out.

Copy the probe to `preck/js/examples/names_probe.rs` and let the compiler read it with the Boa
side of `preck-js`; it reports every name that does not resolve in one run:

  cargo check -p preck-js --no-default-features --features boa --example names_probe \
      --message-format=short 2> compiler-output.txt

`report` reads that output and prints what is missing, by module and by file. A name that
resolves is not thereby right: the stand-in's own list of differences (`stand-in-slice-1.md`) says
where a name behaves differently.
"""

import collections
import os
import re
import sys
from collections.abc import Callable, Iterator

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import js_surface  # noqa: E402

BINDINGS = ("components", "script_bindings")
INLINE = re.compile(
    r"(?<![A-Za-z0-9_:])js::((?:[A-Za-z_][A-Za-z0-9_]*::)*[A-Za-z_][A-Za-z0-9_]*)(?!\s*!)(?![A-Za-z0-9_])"
)
# The names of SpiderMonkey's own glue: what a table-driven binding is made of and Boa has no use for.
MACHINERY = re.compile(
    r"JSJit|JSNativeWrapper|JSPropertySpec|JSFunctionSpec|JSClass|BindgenBitfield|JSCLASS|JSPROP_|JSValueType"
    r"|SymbolCode|JS_CALLEE|JS_SetReservedSlot|GetProxyReservedSlot|JS_GetReservedSlot|ProxyTraps|CreateProxyHandler"
)


def sources(root: str) -> dict[str, str]:
    """The text of every file that is read, by path relative to the checkout."""
    texts: dict[str, str] = {}
    for crate in js_surface.CRATES:
        for directory, _, names in os.walk(os.path.join(root, "components", crate)):
            for name in names:
                if name.endswith(".rs"):
                    path = os.path.join(directory, name)
                    with open(path, encoding="utf-8") as file:
                        texts[os.path.relpath(path, root)] = file.read()
    path = os.path.join(root, "components", "script_bindings", "codegen", "codegen.py")
    with open(path, encoding="utf-8") as file:
        texts[os.path.relpath(path, root)] = file.read()
    return texts


def names_in(path: str, text: str) -> set[str]:
    """The paths below `js::` that one file uses."""
    found: set[str] = set()
    for match in js_surface.USE.finditer(text):
        found.update(js_surface.expand("js::", match.group(1)))
    outside_use = js_surface.USE.sub("", text) if path.endswith(".rs") else text
    code = "\n".join(line for line in outside_use.splitlines() if not line.lstrip().startswith(("//", "#")))
    found.update("js::" + m.group(1) for m in INLINE.finditer(code))
    cleaned = set()
    for name in found:
        name = re.sub(r"::self$", "", name)
        # A path through a type (`js::context::JSContext::from_ptr`, `js::jsapi::JSJitInfo_OpType::Getter`) is
        # the type, which is what a `use` can name; the rest is an associated item or a variant.
        parts = name.split("::")
        for index, part in enumerate(parts[1:], start=1):
            if part[0].isupper() and index < len(parts) - 1:
                parts = parts[: index + 1]
                break
        name = "::".join(parts)
        if name.count("::") >= 1 and re.fullmatch(r"js(::[A-Za-z_][A-Za-z0-9_]*)+", name):
            cleaned.add(name)
    return cleaned


def probe(root: str, out: str) -> None:
    per_file = {path: names_in(path, text) for path, text in sources(root).items()}
    names = sorted(set().union(*per_file.values()))
    with open(out, "w", encoding="utf-8") as file:
        file.write("// Written by names_on_boa.py. One line for each name; the line number says which.\n")
        file.write("#![allow(unused_imports)]\n")
        for index, name in enumerate(names):
            file.write(f"use {name} as _;\n")
        file.write("fn main() {}\n")
    print(f"{len(names)} names from {len(per_file)} files written to {out}")


def missing_lines(output: str) -> dict[int, str]:
    """Line number in the probe -> the compiler's message, for every error in the probe."""
    found: dict[int, str] = {}
    for line in output.splitlines():
        match = re.search(r"names_probe\.rs:(\d+):\d+: error(?:\[E\d+\])?: (.*)", line)
        if match:
            found.setdefault(int(match.group(1)), match.group(2))
    return found


def report(root: str, output_path: str) -> None:
    with open(output_path, encoding="utf-8") as file:
        output = file.read()
    per_file = {path: names_in(path, text) for path, text in sources(root).items()}
    names = sorted(set().union(*per_file.values()))
    bad = missing_lines(output)
    # Line 1 of the probe is a comment, line 2 the `allow`; names start at line 3.
    missing = {names[line - 3] for line in bad if 0 <= line - 3 < len(names)}
    if not any("names_probe" in line for line in output.splitlines()) and not output.strip().endswith("Finished"):
        print("warning: the output has no message about the probe; check that the command ran")
    unexplained = [line for line in bad if not 0 <= line - 3 < len(names)]
    print(f"names: {len(names)}; resolve on Boa: {len(names) - len(missing)}; do not: {len(missing)}")
    if unexplained:
        print(f"errors on lines of the probe that are not a name: {unexplained}")

    def module_of(name: str) -> str:
        return name.rsplit("::", 1)[0]

    modules_total = collections.Counter(module_of(n) for n in names)
    modules_missing = collections.Counter(module_of(n) for n in missing)
    print("\nBy module (names missing of names):")
    for module, count in sorted(modules_total.items(), key=lambda item: (-modules_missing[item[0]], item[0])):
        if modules_missing[module]:
            print(f"{modules_missing[module]:5d} of {count:4d}  {module}")

    def table(title: str, keep: Callable[[str], bool]) -> None:
        files = {p: n for p, n in per_file.items() if p.endswith(".rs") and keep(p)}
        buckets = collections.Counter()
        rows = []
        for path, found in files.items():
            lost = found & missing
            if not found:
                buckets["names nothing from js"] += 1
            elif not lost:
                buckets["every name resolves"] += 1
            elif len(lost) <= 5:
                buckets["1 to 5 names missing"] += 1
            else:
                buckets["more than 5 names missing"] += 1
            if lost:
                rows.append((len(lost), len(found), path))
        print(f"\n{title}: {len(files)} files")
        for key in (
            "names nothing from js",
            "every name resolves",
            "1 to 5 names missing",
            "more than 5 names missing",
        ):
            print(f"{buckets[key]:6d}  {key}")
        if title.startswith("script_bindings"):
            print("\nFiles of script_bindings with missing names (missing of used):")
            for lost, used, path in sorted(rows, reverse=True):
                print(f"{lost:5d} of {used:4d}  {path}")

    table(
        "script_bindings (milestone 3)", lambda p: p.startswith(os.path.join(*BINDINGS) + os.sep) and "codegen" not in p
    )
    table("all four crates (milestone 4)", lambda p: True)

    codegen_names = per_file[os.path.join("components", "script_bindings", "codegen", "codegen.py")]
    print(
        f"\nNames in the templates of codegen.py: {len(codegen_names)}; "
        f"of them missing on Boa: {len(codegen_names & missing)}"
    )

    # `import.rs` is the list of what generated code may use unqualified. Some of it is only the tables
    # and hooks that SpiderMonkey's glue is built of, which no Boa glue needs.
    imported = per_file[os.path.join("components", "script_bindings", "import.rs")]
    machinery = {name for name in imported & missing if MACHINERY.search(name)}
    print(
        f"\nNames in script_bindings/import.rs, the vocabulary of generated code: {len(imported)}; missing on Boa: "
        f"{len(imported & missing)}, of which {len(machinery)} are SpiderMonkey's tables and hooks (JIT info, property "
        f"and function specs, proxy traps, reserved slots, class flags) "
        f"and {len(imported & missing) - len(machinery)} are not"
    )
    for name in sorted(machinery):
        print(f"    machinery  {name}")
    for name in sorted((imported & missing) - machinery):
        print(f"    other      {name}")
    bindings_names = set().union(
        *(
            found
            for path, found in per_file.items()
            if path.startswith(os.path.join(*BINDINGS) + os.sep) and path.endswith(".rs")
        )
    )
    print(
        f"\nNames in the files of script_bindings: {len(bindings_names)}; "
        f"missing on Boa: {len(bindings_names & missing)}"
    )
    print("\nNames missing on Boa, each with the number of files that use it (script_bindings first):")
    counts = collections.Counter()
    for path, found in per_file.items():
        counts.update(found & missing)
    for name, count in counts.most_common(60):
        print(f"{count:5d}  {name}")


def uses(text: str) -> Iterator[tuple[str, str]]:
    """Every item that a `use` statement of a Rust file imports: (its path, the name it has in the file)."""

    def walk(prefix: str, tree: str) -> Iterator[tuple[str, str]]:
        tree = tree.strip()
        if not tree:
            return
        brace = tree.find("{")
        if brace == -1:
            alias = re.search(r"\s+as\s+(\w+)$", tree)
            path = re.sub(r"\s+as\s+\w+$", "", tree).strip()
            path = re.sub(r"::self$", "", prefix + path)
            if path.endswith("::*") or not path:
                return
            yield re.sub(r"\s+", "", path), alias.group(1) if alias else path.rsplit("::", 1)[-1]
            return
        head, inner = tree[:brace], tree[brace + 1 : tree.rindex("}")]
        depth, part = 0, ""
        for char in inner + ",":
            depth += (char == "{") - (char == "}")
            if char == "," and depth == 0:
                yield from walk(prefix + head, part)
                part = ""
            else:
                part += char

    code = "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("//"))
    for match in re.finditer(r"^\s*(?:pub(?:\([a-z]+\))?\s+)?use\s+(?:::)?(.*?);", code, re.S | re.M):
        yield from walk("", match.group(1))


def names_for_generated_code(root: str, output_path: str) -> None:
    """Prints the names that generated code uses without a path and that are not on Boa, one for each line.

    This is what the Boa back end of the generator reads (`codegen/boa_missing_names.txt`): a conversion whose
    text names one of them is written as `js::boa_stub!`. Two kinds of name are listed. (1) What `import.rs` takes
    from `js` and the compiler could not resolve, under the name that `import.rs` gives it (`HandleValue as
    RawHandleValue` is `RawHandleValue`). (2) What `import.rs`, or a path in the templates of `codegen.py`, takes
    from a file of `script_bindings` that names something that is not on Boa (the list that `report` prints as
    "Files of script_bindings with missing names"), and is a function or a constant (not a type): the file cannot
    be built on Boa as it is, so what it holds is not there until issue 5 and the issues after it have ported or
    left it out.
    """
    with open(output_path, encoding="utf-8") as file:
        output = file.read()
    per_file = {path: names_in(path, text) for path, text in sources(root).items()}
    names = sorted(set().union(*per_file.values()))
    missing = {names[line - 3] for line in missing_lines(output) if 0 <= line - 3 < len(names)}
    base = os.path.join(root, *BINDINGS)
    not_ported = {
        os.path.splitext(os.path.basename(path))[0]
        for path, found in per_file.items()
        if path.startswith(os.path.join(*BINDINGS) + os.sep)
        and path.endswith(".rs")
        and os.path.dirname(path) == os.path.join(*BINDINGS)
        and found & missing
    }
    sources_text = sources(root)
    found: dict[str, str] = {}

    def consider(path: str, local: str) -> None:
        if path in missing:
            found.setdefault(local, f"js: {path}, not on Boa")
            return
        parts = path.split("::")
        # A function or a constant of a file that is not ported (`find_enum_value`, `JS_NewObject`). A type of
        # such a file (`DOMString`, `DomRoot`) is the vocabulary of a signature, which a stub keeps.
        if (
            parts[0] == "crate"
            and len(parts) >= 3
            and parts[1] in not_ported
            and parts[1] != "import"
            and (local[0].islower() or "_" in local)
        ):
            found.setdefault(local, f"{path}: crate file {parts[1]}.rs names what is not on Boa")

    import_rs = sources_text[os.path.join(*BINDINGS, "import.rs")]
    for path, local in uses(import_rs):
        consider(path, local)
    # The templates of codegen.py say which names they bring in: `use crate::utils::find_enum_value;`.
    codegen_py = sources_text[os.path.join(*BINDINGS, "codegen", "codegen.py")]
    for match in re.finditer(r"\buse\s+((?:js|crate)(?:::[A-Za-z_][A-Za-z0-9_]*)+)", codegen_py):
        path = match.group(1)
        consider(path, path.rsplit("::", 1)[-1])
    # And the paths that they name in the text: `js::jsapi::JS_NewObject(..)`.
    for path in per_file[os.path.join(*BINDINGS, "codegen", "codegen.py")]:
        consider(path, path.rsplit("::", 1)[-1])
    assert os.path.isdir(base)
    print("# The names that generated code uses and that are not on Boa. Written by")
    print("#   python3 docs/design/boa-swap/measure/names_on_boa.py names . <compiler output of the probe>")
    print("# (section 9 of docs/design/boa-swap/milestone-3.md has the commands). Read by codegen/boa.py.")
    for local in sorted(found):
        print(f"{local}  # {found[local]}")


if __name__ == "__main__":
    if sys.argv[1] == "probe":
        probe(sys.argv[2], sys.argv[3])
    elif sys.argv[1] == "names":
        names_for_generated_code(sys.argv[2], sys.argv[3])
    else:
        report(sys.argv[2], sys.argv[3])
