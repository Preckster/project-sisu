# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Issue #1541: the tests as they are, then with each new rule taken out in turn."""

import os
import pathlib
import subprocess

RESULTS = pathlib.Path(os.environ["JOB_RESULTS"])
RESOURCE = "preck/broker/src/resource.rs"
METHODS = "components/net/fetch/methods.rs"
LOADER = "components/net/http_loader.rs"

BROKER = ["cargo", "test", "--locked", "-p", "preck-broker", "--no-fail-fast", "--test",
          "request_keepalive"]
NET = ["./mach", "test-unit", "-p", "net"]

# Name, file, what is there, what takes its place, the tests.
MUTANTS = [
    ("navigation", RESOURCE, """if builder.mode == RequestMode::Navigate {
        return Err(Refused::new(message, refused(""", """if false && builder.mode == RequestMode::Navigate {
        return Err(Refused::new(message, refused(""", BROKER),
    ("kind", RESOURCE, "if builder.destination != Destination::None {",
     "if false && builder.destination != Destination::None {", BROKER),
    ("stream", RESOURCE, "Some(length) if !body.source_is_null() => {",
     "Some(length) => {", BROKER),
    ("no-length", RESOURCE, """        _ => Err(Refused::asked_by_a_page(
            message,
            refused("with a body whose length is not known"),
        )),""", "        _ => Ok(()),", BROKER),
    ("kept", RESOURCE, "body.kept().is_some_and(|kept| kept.len() > length)",
     "body.kept().is_some_and(|kept| kept.len() > length + 64 * 1024)", BROKER),
    ("declared", LOADER, ".is_some_and(|declared| body.len() > declared)",
     ".is_some_and(|declared| body.len() > declared + 64 * 1024)", NET),
    ("same-number-sum", METHODS, "asking_is_left_out |= asks;\n                !asks",
     "asking_is_left_out |= asks;\n                record.request_id != request_id", NET),
    ("same-number-done", METHODS, "                records.swap_remove(position);",
     "                let _ = position;\n"
     "                records.retain(|(record, _)| record.request_id != request_id);", NET),
    ("followed-redirect", "components/net/resource_thread.rs",
     "let record = track_keep_alive_request(&fetch_params.request, &context);",
     "let record = ();", NET),
    ("gone-by-count", METHODS, "Duration::from_secs(60);", "Duration::ZERO;", NET),
]


def run(name, command):
    done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                          errors="replace")
    (RESULTS / f"{name}.log").write_text(done.stdout)
    lines = [line.strip() for line in done.stdout.splitlines()
             if ("FAIL" in line or "FAILED" in line or "panicked" in line
                 or line.startswith("error") or "test result" in line or "Summary" in line)]
    return done.returncode, lines[-25:]


def report(text):
    print(text, flush=True)
    with open(RESULTS / "summary.md", "a") as summary:
        summary.write(text + "\n")


bad = False
for name, command in (("as-it-is-broker", BROKER), ("as-it-is-net", NET)):
    code, lines = run(name, command)
    report(f"## {name}: exit {code}\n```\n" + "\n".join(lines) + "\n```")
    bad |= code != 0

for name, path, old, new, command in MUTANTS:
    source = pathlib.Path(path).read_text()
    if source.count(old) != 1:
        report(f"## {name}: NOT APPLIED")
        bad = True
        continue
    pathlib.Path(path).write_text(source.replace(old, new))
    code, lines = run(name, command)
    pathlib.Path(path).write_text(source)
    report(f"## {name}: {'caught' if code else 'SURVIVED'} (exit {code})\n```\n"
           + "\n".join(lines) + "\n```")
    bad |= code == 0

raise SystemExit(1 if bad else 0)
