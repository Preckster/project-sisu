# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Issue #1222. Part 1: the tests of the answered stop and three mutants. Part 2: one Web
Platform Test file 20 times, which says where the box is 2 s after a failure.

Run from the checkout's root. `check` only says whether every text to replace is there once.
"""

import os
import subprocess
import sys

PAINT = "./mach test-unit -p servo-paint -- -E 'test(/webview_renderer|scroll_glide/)'"
ENGINE = "./mach test-unit -p servo -- -E 'binary(scroll_glide)'"
BACK = ("./mach test-unit -p servo -- -E "
        "'binary(multiprocess) and test(a_page_that_is_shown_again_hears_its_scrolls)'")
FORMATTED = [
    "components/script/dom/window/window.rs",
    "components/script/dom/document/document.rs",
    "components/servo/tests/multiprocess.rs",
    "components/servo/tests/multiprocess/scroll_after_back.rs",
]
R = "components/paint/webview_renderer.rs"
W = "components/script/dom/window/window.rs"

MUTANTS = [
    ("no-clear-after-back", BACK, W,
     "self.stops_unanswered.borrow_mut().clear();", ""),
    ("no-clamp", ENGINE, W,
     "let x = x.clamp(f32::MIN, f32::MAX);\n        let y = y.clamp(f32::MIN, f32::MAX);", ""),
    ("not-finite-unanswered", PAINT, R,
     "self.scroll_glides.cancel(pipeline_id, node);\n        // A number",
     "if !offset.x.is_finite() || !offset.y.is_finite() {\n            return vec![];\n        }\n"
     "        self.scroll_glides.cancel(pipeline_id, node);\n        // A number"),
    ("unknown-page-unanswered", PAINT, R,
     "let mut offsets = self\n",
     "if !self.pipelines.contains_key(&pipeline_id) {\n            return;\n        }\n"
     "        let mut offsets = self\n"),
]

TEST = "css/cssom-view/scroll-behavior-smooth-positions.html"
# A failure is told 2 s late, with the place of the box then.
LOG = [
    ("reject(e);",
     "const fail = reject; resolve = () => {}; setTimeout(() => fail(new Error(e.message + "
     "'; 2 s later at ' + overflowNode.scrollLeft + ', ' + overflowNode.scrollTop)), 2000); "
     "return;"),
]


def read(path):
    with open(path) as handle:
        return handle.read()


def write(path, text):
    with open(path, "w") as handle:
        handle.write(text)


def check():
    bad = [name for name, _, path, old, _ in MUTANTS if read(path).count(old) != 1]
    bad += [old for old, _ in LOG if old not in read("tests/wpt/tests/" + TEST)]
    print("not there once:", bad)


def main():
    out = os.environ["JOB_RESULTS"]

    def note(line):
        with open(f"{out}/summary.md", "a") as handle:
            handle.write(line + "\n")
        print(line, flush=True)

    def run(command, log):
        with open(f"{out}/{log}", "w") as handle:
            return subprocess.call(command, shell=True, stdout=handle, stderr=subprocess.STDOUT)

    run("command -v crown || cargo install --path support/crown --locked", "crown.log")

    if os.environ["JOB_PART"] == "2":
        path = "tests/wpt/tests/" + TEST
        text = read(path)
        for old, new in LOG:
            text = text.replace(old, new)
        write(path, text)
        if run("./mach build --use-crown --locked", "build.log") != 0:
            note("build: FAIL")
            sys.exit(1)
        status = run(f"./mach test-wpt --repeat 20 --log-raw {out}/raw.log {TEST}", "wpt.log")
        note(f"{TEST} 20 times: exit {status}")
        for line in read(f"{out}/wpt.log").splitlines():
            if "2 s later at" in line:
                note(line.strip())
        return

    run("rustfmt --check --edition 2024 " + " ".join(FORMATTED), "rustfmt.diff")

    red = set()
    for command, log in ((PAINT, "paint.log"), (ENGINE, "engine.log"), (BACK, "back.log")):
        passed = run(command, log) == 0
        if not passed:
            red.add(command)
        note(f"{log}: {'pass' if passed else 'FAIL'}")
    for name, command, path, old, new in MUTANTS:
        if command in red:
            note(f"mutant {name}: NOT RUN, its tests fail without it")
            continue
        text = read(path)
        if text.count(old) != 1:
            note(f"mutant {name}: NOT APPLIED")
            continue
        write(path, text.replace(old, new))
        status = run(command, f"mutant-{name}.log")
        write(path, text)
        if status == 0:
            note(f"mutant {name}: SURVIVED")
        elif "could not compile" in read(f"{out}/mutant-{name}.log"):
            note(f"mutant {name}: DID NOT COMPILE")
        else:
            note(f"mutant {name}: caught")


if __name__ == "__main__":
    check() if sys.argv[1:] == ["check"] else main()
