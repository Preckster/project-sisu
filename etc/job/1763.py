# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Issue #1763: each new rule taken out once; its test has to fail.
import os
import subprocess
import sys

# The Windows console is cp1252 and cannot print the lines that nextest draws.
sys.stdout.reconfigure(errors="replace")

# The head of the pull request; the job branch itself is made from dev.
COMMIT = "faf781ea499cb47476cd8dcd8c755ea5e1ec0950"
subprocess.check_call(["git", "fetch", "--quiet", "--depth", "1", "origin", COMMIT])
subprocess.check_call(["git", "checkout", "--quiet", COMMIT])

results = os.environ["JOB_RESULTS"]
summary = open(os.path.join(results, "summary.md"), "a", encoding="utf-8")


def say(line):
    print(line, flush=True)
    summary.write(line + "\n")
    summary.flush()


def run(name, command):
    path = os.path.join(results, name + ".log")
    with open(path, "wb") as log:
        code = subprocess.call(command, shell=True, stdout=log, stderr=subprocess.STDOUT)
    with open(path, encoding="utf-8", errors="replace") as log:
        text = log.read()
    if code != 0:
        print(text[-6000:], flush=True)
    return code, text


ADAPTER = "components/shared/paint/window_adapter.rs"
SHARED = "preck/shell/src/shared_picture.rs"
LIB = "cargo test --locked -p preck-shell --lib shared_picture"
TEXTURES = "cargo test --locked -p preck-shell --test shared_picture"
PICK = ".\\mach test-unit -p servo-paint-api the_window_s_adapter"
# `no-wgl` (ANGLE) as in the workflow, where servoshell turns it on for the whole build;
# alone, `-p servo` takes WGL, which this runner cannot draw with.
MOVED = ".\\mach test-unit -p servo -- --features servo/no-wgl --test device_moved"


def body(signature, statement):
    return (signature, signature + "\n" + statement)


# name, file, (old, new), test
MUTANTS = [
    ("pick-none", ADAPTER,
     body("fn pick(wanted: Option<AdapterLuid>, available: &[AdapterLuid]) -> Option<usize> {",
          "    return None;"), PICK),
    ("no-follow", "components/paint/paint.rs", ("painter.follow_adapter(self);", ""), MOVED),
    ("retire-nothing", SHARED, body("fn retire_gone(&mut self) {", "return;"), TEXTURES),
    ("never-again", SHARED, body("pub fn try_again(&self) {", "return;"), TEXTURES),
    ("lock-always", SHARED,
     body("fn lock_taken(answer: HRESULT) -> Result<(), String> {", "return Ok(());"), LIB),
    ("no-window-wait", SHARED,
     body("fn window_lets_go(value: u64, completed: impl Fn() -> u64, limit: Duration) -> bool {",
          "return true;"), LIB),
    # Expected to survive: no test proves the wait of the window's queue (review of #1738).
    ("no-queue-wait", SHARED,
     ("queue\n                .Wait(&opened.written, taken.wait_for)\n",
      "Ok::<(), windows_d3d::core::Error>(())\n"), TEXTURES),
]

# As the workflow's window part: `mach build` looks for servoshell.exe after any build.
os.makedirs("target/debug", exist_ok=True)
open("target/debug/servoshell.exe", "ab").close()

for name, command in [("build", ".\\mach build --media-stack dummy --locked -p preck-shell"),
                      ("gstreamer", ".\\mach bootstrap-gstreamer")]:
    if run(name, command)[0] != 0:
        say(f"- {name}: FAILS")
        raise SystemExit(1)

failed = False
for test, command in [("lib", LIB), ("textures", TEXTURES), ("pick", PICK), ("moved", MOVED)]:
    code, _ = run("unchanged-" + test, command)
    say(f"- unchanged, {test}: {'passes' if code == 0 else 'FAILS'}")
    failed |= code != 0

for name, file, (old, new), command in MUTANTS:
    with open(file, "rb") as source:
        original = source.read()
    text = original.decode().replace("\r\n", "\n")
    if text.count(old) != 1:
        say(f"- {name}: NOT APPLIED")
        failed = True
        continue
    with open(file, "wb") as source:
        source.write(text.replace(old, new).encode())
    code, log = run(name, command)
    with open(file, "wb") as source:
        source.write(original)
    if code == 0:
        say(f"- {name}: SURVIVES")
        failed |= name != "no-queue-wait"
    elif "could not compile" in log:
        say(f"- {name}: does not compile")
        failed = True
    else:
        say(f"- {name}: caught")

raise SystemExit(1 if failed else 0)
