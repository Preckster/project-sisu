# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Tests of #1499 and its broken builds. Part 1 runs the baseline; the mutants are shared out."""

import os
import pathlib
import subprocess

PART, PARTS = int(os.environ["JOB_PART"]), int(os.environ["JOB_PARTS"])
RESULTS = pathlib.Path(os.environ["JOB_RESULTS"])
CON = "components/constellation/constellation.rs"

NEW = [
    "test_a_typed_address_over_a_crashed_page",
    "test_an_address_of_the_crashed_pages_site",
    "test_a_typed_address_cuts_ties_when_the_old_page",
    "test_a_typed_address_that_comes_before",
    "test_a_typed_address_that_is_redirected_to_another_site_cuts",
    "test_a_page_that_is_redirected_to_another_site_keeps",
    "test_a_reload_after_a_crash_that_is_redirected",
]

MUTANTS = [
    ("lost-page-not-judged", CON,
     ".is_some_and(|(lost, _)| judge(&lost.url, &lost)),",
     ".is_some_and(|_| false),", NEW[:1]),
    ("tied-needs-a-living-page", CON,
     "old_pipeline_id.is_some_and(|id| {",
     "old_pipeline_id.filter(|id| self.pipelines.contains_key(id)).is_some_and(|id| {", NEW[:1]),
    ("lost-opener-forgotten", CON,
     ".and_then(|lost| lost.opener),", ".and_then(|_| None),", NEW[1:2]),
    ("load-ends-with-the-crash", CON,
     "change.asked_by != LoadAskedBy::Person ||", "true ||", NEW[2:4]),
    ("crash-page-replaces", CON,
     "for crash_page in webview.remove_pending_crash_pages(change.browsing_context_id) {",
     "for crash_page in Vec::<SessionHistoryChange>::new() {", NEW[3:4]),
    ("redirect-not-judged", CON,
     "self.leaves_site(webview_id, shown.pipeline_id, &load_data.url)",
     "self.leaves_site(webview_id, shown.pipeline_id, &load_data.url) && false", NEW[4:5]),
    ("redirect-of-a-page-cuts", CON,
     "change.asked_by == LoadAskedBy::Person &&\n            change.browsing_context_id == top_level",
     "change.browsing_context_id == top_level", NEW[5:6]),
    ("redirected-reload-cuts", CON,
     "!load_data.reload_navigation &&\n            self.browsing_contexts",
     "self.browsing_contexts", NEW[6:7]),
    ("n04-left-frame-opens", CON,
     "if self.get_activity(opener_pipeline_id) != DocumentActivity::FullyActive {",
     "if self.get_activity(opener_pipeline_id) == DocumentActivity::Inactive {",
     ["test_typed_address_left_frame"]),
]


def run(name, filters, minutes):
    command = ["./mach", "test-unit", "-p", "servo", "--nextest-profile", "ci",
               "--test", "multiprocess", *filters]
    with open(RESULTS / f"{name}.log", "wb") as log:
        try:
            code = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT,
                                  timeout=minutes * 60).returncode
        except subprocess.TimeoutExpired:
            code = "timeout"
    lines = (RESULTS / f"{name}.log").read_text(errors="replace").splitlines()
    shown = [line for line in lines
             if line.lstrip().startswith(("FAIL", "TIMEOUT", "SIGSEGV", "Summary", "error"))
             or "panicked at" in line or "never true" in line or "gave up" in line]
    text = "\n".join([f"## {name}: exit {code}", "```", *shown[-40:], "```", ""])
    print(text, flush=True)
    with open(RESULTS / "summary.md", "a") as summary:
        summary.write(text)


if PART == 1:
    run("baseline", [], 90)
    # Twice more: the order of the crash page and the answer is a race.
    for again in (1, 2):
        run(f"baseline-new-{again}", NEW, 20)

for index, (name, path, old, new, filters) in enumerate(MUTANTS):
    if index % PARTS != PART - 1:
        continue
    file = pathlib.Path(path)
    original = file.read_text()
    assert original.count(old) == 1, (name, original.count(old))
    file.write_text(original.replace(old, new))
    assert file.read_text() != original
    try:
        run(name, filters, 60)
    finally:
        file.write_text(original)
