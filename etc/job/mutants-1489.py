# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Mutants of #1489: each is put in alone, and the tests named must fail."""
import os
import pathlib
import subprocess
import sys

B = "preck/broker/src/"
C = "components/constellation/"
BROKER = "cargo test --locked -p preck-broker --no-fail-fast --test pages --test workers --test embedder --test identifiers --test service_worker"
CONSTELLATION = sys.argv[1]
MUTANTS = [
    ("any-window", B + "record.rs", "(self.has_held_webview(webview) || self.held().gone.contains(&(pipeline, webview)))", "(webview == webview)", BROKER),
    ("own-window-forgotten", B + "record.rs", "(self.has_held_webview(webview) || self.held().gone.contains(&(pipeline, webview)))", "self.has_held_webview(webview)", BROKER),
    ("numbered-any-window", B + "record.rs", "self.has_gone_from(pipeline, webview))", "{ let _ = webview; self.has_gone(pipeline) })", BROKER),
    ("placeholder-exempt", B + "constellation.rs", "asked_by_a_page_if(record.has_gone_from(pipeline, webview))", "asked_by_a_page_if((webview == TEST_WEBVIEW_ID && record.has_gone(pipeline)) || record.has_gone_from(pipeline, webview))", BROKER),
    ("constellation-any-window", B + "constellation.rs", "asked_by_a_page_if(record.has_gone_from(pipeline, webview))", "asked_by_a_page_if(record.has_gone(pipeline))", BROKER),
    ("manager-any-window", B + "constellation.rs", "!record.has_gone_from(message.1, message.0)", "!record.has_gone(message.1)", BROKER),
    ("window-held-any-window", B + "embedder.rs", "record.has_gone_from(page, webview)", "{ let _ = webview; record.has_gone(page) }", BROKER),
    ("control-and-watch-any-window", B + "embedder.rs", "record.has_gone_from(id.pipeline_id, id.webview_id)", "record.has_gone(id.pipeline_id)", BROKER),
    ("files-any-window", B + "files.rs", "record.has_gone_from(control.pipeline_id, control.webview_id)", "record.has_gone(control.pipeline_id)", BROKER),
    ("paint-any-window", B + "paint.rs", "record.has_gone_from(pipeline, webview)", "record.has_gone(pipeline)", BROKER),
    ("gate-adds-no-flags", B + "constellation.rs", "record.sandboxing_of(load.info.parent_pipeline_id)", "Default::default()", BROKER),
    ("record-keeps-no-flags", B + "record.rs", "                sandboxing,\n                named_url", "                sandboxing: { let _ = sandboxing; SandboxingFlagSet::empty() },\n                named_url", BROKER),
    ("constellation-says-no-flags", C + "event_loop.rs", "                is_in_its_tab,\n                sandboxing,\n", "                is_in_its_tab,\n                { let _ = sandboxing; SandboxingFlagSet::empty() },\n", CONSTELLATION),
]

PART, PARTS = int(os.environ.get("JOB_PART", 1)), int(os.environ.get("JOB_PARTS", 1))
MINE = MUTANTS[PART - 1 :: PARTS]

bad = 0
# Without a mutant everything passes, or a failure below would say nothing.
for command in sorted({mutant[4] for mutant in MINE}):
    run = subprocess.run(command, shell=True, capture_output=True, text=True)
    print(f"MUTANT none: exit {run.returncode}", flush=True)
    if run.returncode:
        print("\n".join((run.stdout + run.stderr).splitlines()[-60:]), flush=True)
        sys.exit(1)

for name, path, old, new, command in MINE:
    file = pathlib.Path(path)
    text = file.read_text()
    if old not in text:
        print(f"MUTANT {name}: NOT CHANGED", flush=True)
        bad += 1
        continue
    file.write_text(text.replace(old, new))
    run = subprocess.run(command, shell=True, capture_output=True, text=True)
    file.write_text(text)
    out = run.stdout + run.stderr
    failed = sorted({line for line in out.splitlines() if line.startswith("test ") and line.endswith("FAILED")})
    caught = bool(failed)
    bad += not caught
    print(f"MUTANT {name}: {'caught' if caught else 'NOT CAUGHT'} (exit {run.returncode})", *failed, sep="\n    ", flush=True)
    if not caught:
        print("\n".join(out.splitlines()[-25:]), flush=True)
sys.exit(bool(bad))
