# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Mutants of the tests for issue 1404: each rule is taken out and a test must fail."""

import os
import pathlib
import subprocess

CONSTELLATION = "components/constellation/constellation.rs"
RESULTS = pathlib.Path(os.environ["JOB_RESULTS"])

ENGINE = ["cargo", "nextest", "run", "-p", "servo", "--test", "webview", "--no-fail-fast", "--retries", "0"]
ENGINE += [
    "test_a_page_that_was_left_says_nothing",
    "test_a_reload_right_after_forward",
    "test_a_page_that_loads_during_back_in_a_frame",
    "test_a_page_loaded_after_a_stop",
    "test_a_kept_page_says_its_own_load_status",
    "test_stop_",
    "test_back_",
    "test_forward_",
    "test_reload",
]
BROKER = ["cargo", "nextest", "run", "-p", "preck-broker", "--lib", "--no-fail-fast", "--retries", "0"]
BROKER += ["a_page_that_was_left_is_active_again", "a_page_at_the_top_waits"]

# name, command, file, old text (exactly once in the file), new text
MUTANTS = [
    (
        "1-a-page-not-shown-speaks",
        ENGINE,
        CONSTELLATION,
        "if self.is_top_level_pipeline_in_webview(webview_id, pipeline_id) {\n"
        "            self.set_webview_load_status(webview_id, LoadStatus::HeadParsed);",
        "if true {\n            self.set_webview_load_status(webview_id, LoadStatus::HeadParsed);",
    ),
    (
        "2-a-left-page-stays-left",
        BROKER,
        "preck/broker/src/record.rs",
        "pub fn activate_top_level(&self, pipeline: PipelineId, epoch: Epoch) {\n"
        "        let mut held = self.held();\n",
        "pub fn activate_top_level(&self, pipeline: PipelineId, epoch: Epoch) {\n"
        "        let mut held = self.held();\n"
        "        if matches!(held.pipelines.get(&pipeline).map(|info| &info.standing), Some(Standing::Left)) {\n"
        "            return;\n"
        "        }\n",
    ),
    (
        "3-a-repeated-status-ends-a-reload",
        ENGINE,
        "components/servo/webview.rs",
        "if shown_again && self.inner().reload_unanswered {",
        "if false {",
    ),
    (
        "4-stop-says-nothing",
        ENGINE,
        CONSTELLATION,
        "        self.set_webview_load_status(webview_id, LoadStatus::Stopped);\n\n"
        "        let top_level = BrowsingContextId::from(webview_id);",
        "        let top_level = BrowsingContextId::from(webview_id);",
    ),
    (
        "5-an-ended-traversal-says-stopped",
        ENGINE,
        CONSTELLATION,
        "        if !self.webview_is_navigating(webview_id) {\n            self.end_load_of_tab(webview_id);",
        "        if !self.webview_is_navigating(webview_id) {\n"
        "            self.set_webview_load_status(webview_id, LoadStatus::Stopped);",
    ),
]


def run(name, command):
    result = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    (RESULTS / f"{name}.log").write_text(result.stdout)
    print(result.stdout[-4000:], flush=True)
    return result


def note(line):
    with open(RESULTS / "summary.md", "a") as summary:
        summary.write(line + "\n")


def failures(output):
    lines = [line.strip() for line in output.splitlines()]
    return sorted({line.split()[-1] for line in lines if line.startswith(("FAIL ", "TIMEOUT ", "SIGSEGV "))})


broken = False
for name, command in (("baseline-engine", ENGINE), ("baseline-broker", BROKER)):
    result = run(name, command)
    note(f"- {name}: exit {result.returncode} {', '.join(failures(result.stdout))}")
    broken |= result.returncode != 0

# The mutants are tried even after a red baseline: the names that fail are compared with it.
for name, command, file, old, new in MUTANTS:
    path = pathlib.Path(file)
    source = path.read_text()
    if source.count(old) != 1:
        note(f"- {name}: NOT APPLIED, found {source.count(old)} times")
        broken = True
        continue
    path.write_text(source.replace(old, new))
    result = run(name, command)
    path.write_text(source)
    if result.returncode == 0:
        note(f"- {name}: SURVIVED")
    elif failures(result.stdout):
        note(f"- {name}: caught by {', '.join(failures(result.stdout))}")
    else:
        note(f"- {name}: did not run (see the log)")
        broken = True

raise SystemExit(1 if broken else 0)
