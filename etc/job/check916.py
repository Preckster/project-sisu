# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Issue #916, the closing check: web platform tests on both builds (parts 1 and 2), mutants (part 3)."""

import gzip
import os
import shutil
import subprocess

PART = int(os.environ["JOB_PART"])
RESULTS = os.environ["JOB_RESULTS"]
DIRECTORIES = [
    "html/infrastructure/safe-passing-of-structured-data/",
    "html/webappapis/structured-clone/",
    "webmessaging/",
    "streams/",
    "fetch/api/response/",
]
SOURCE = "preck/js/src/boa/structured_clone.rs"
JS = ["cargo", "test", "--locked", "-p", "preck-js", "--no-default-features", "--features", "boa,gc-stress",
      "--lib", "--", "structured_clone"]
GLUE = ["cargo", "test", "--locked", "-p", "script_tests", "--no-default-features", "--features", "boa,gc-stress",
        "--", "glue::"]


def summary(line: str) -> None:
    print(line, flush=True)
    with open(os.path.join(RESULTS, "summary.md"), "a", encoding="utf-8") as out:
        out.write(line + "\n")


def web_platform_tests(name: str, features: list[str]) -> None:
    subprocess.run(["./mach", "build", "--locked", *features], check=True)
    log = os.path.join(RESULTS, f"{name}.log")
    with open(os.path.join(RESULTS, f"{name}.txt"), "w", encoding="utf-8") as out:
        subprocess.run(["./mach", "test-wpt", "--processes", "4", "--log-raw", log, *DIRECTORIES],
                       stdout=out, stderr=subprocess.STDOUT)
    with open(log, "rb") as plain, gzip.open(log + ".gz", "wb") as packed:
        shutil.copyfileobj(plain, packed)
    with open(log, encoding="utf-8") as lines:
        ended = any('"suite_end"' in line for line in lines)
    os.remove(log)
    summary(f"{name}: the run ended: {ended}")
    if not ended:
        raise SystemExit(1)


def test(name: str, command: list[str]) -> None:
    run = subprocess.run(command, capture_output=True, text=True, errors="replace")
    output = run.stdout + run.stderr
    with open(os.path.join(RESULTS, f"{name}.txt"), "w", encoding="utf-8") as out:
        out.write(output)
    built = "could not compile" not in output
    telling = [line for line in output.splitlines()
               if line.startswith(("test result:", "error[")) or "FAILED" in line or "panicked at" in line
               or "overflowed its stack" in line or "SIGSEGV" in line or "SIGABRT" in line]
    summary(f"- **{name}**: exit {run.returncode}, built: {built}")
    for line in telling[:8]:
        summary(f"    - `{line[:200]}`")


def mutant(name: str, old: str, new: str, commands: list[tuple[str, list[str]]]) -> None:
    with open(SOURCE, encoding="utf-8") as file:
        original = file.read()
    if original.count(old) != 1:
        summary(f"- **{name}**: NOT APPLIED, {original.count(old)} places")
        return
    try:
        with open(SOURCE, "w", encoding="utf-8") as file:
            file.write(original.replace(old, new))
        for kind, command in commands:
            test(f"{name}-{kind}", command)
    finally:
        with open(SOURCE, "w", encoding="utf-8") as file:
            file.write(original)


def live(collection: str, items: str) -> str:
    """Reads the entries of the collection again for each step, in place of the ones of the start."""
    return (f"let mut index = 0; loop {{ let mut now = Vec::new(); {collection}; "
            f"let Some(item) = now.get(index).cloned() else {{ break }}; index += 1; {items} }}")


def mutants() -> None:
    test("unchanged-js", JS)
    test("unchanged-glue", GLUE)
    js = [("js", JS)]
    mutant("window-proxy-is-a-plain-object",
           "} else if object.is_ordinary() && !object.is_callable() {", "} else if !object.is_callable() {",
           [("js", JS), ("glue", [*GLUE, "a_window_proxy"])])
    mutant("no-depth-check-writing",
           "return stack::guard(|| self.object(&object, context)).ok_or_else(too_deep)?;",
           "return self.object(&object, context);", js)
    mutant("no-depth-check-reading",
           "other => stack::guard(|| self.object(other, context))\n                .ok_or_else(too_deep)??\n"
           "                .into(),",
           "other => self.object(other, context)?.into(),", js)
    mutant("a-length-past-the-end-is-cut",
           "split_at_checked(length).ok_or(CORRUPT)?", "split_at_checked(length.min(self.bytes.len())).ok_or(CORRUPT)?",
           js)
    mutant("bytes-after-the-value", "if !self.bytes.is_empty() {", "if false {", js)
    mutant("length-from-the-data",
           "if object.is_array() && name == js_string!(\"length\") {", "if false {", js)
    mutant("a-deleted-property-is-written",
           "if !object.has_own_property(key.clone(), context)? {", "if false {", js)
    mutant("keys-read-during-the-copy",
           "for key in keys {\n            if !object.has_own_property",
           "let mut index = 0;\n        while let Some(key) = { let _ = &keys; object.own_property_keys(context)?"
           ".into_iter().filter(|key| !matches!(key, PropertyKey::Symbol(_)) && object.borrow().properties()"
           ".get(key).is_some_and(|d| d.enumerable() == Some(true))).nth(index) } {\n            index += 1;\n"
           "            if !object.has_own_property", js)
    mutant("map-entries-read-during-the-copy",
           "for (key, value) in entries {\n                self.value(&key, context)?;\n"
           "                self.value(&value, context)?;\n            }",
           "let _ = entries; " + live(
               "map.for_each_native(|key, value| { now.push((key, value)); Ok(()) })?",
               "self.value(&item.0, context)?; self.value(&item.1, context)?;"), js)
    mutant("set-entries-read-during-the-copy",
           "for value in entries {\n                self.value(&value, context)?;\n            }",
           "let _ = entries; " + live(
               "set.for_each_native(|value| { now.push(value); Ok(()) })?", "self.value(&item, context)?;"), js)
    mutant("a-getter-of-message-runs",
           "let message = match own_value(\"message\") {",
           "let _ = &own_value; let message = match Some(object.get(js_string!(\"message\"), context)?)"
           ".filter(|m| !m.is_undefined()) {", js)


if PART == 1:
    web_platform_tests("sm", [])
elif PART == 2:
    web_platform_tests("boa", ["--features", "boa"])
else:
    mutants()
