# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Issue 1502: takes out one rule at a time and says whether a test fails."""
import subprocess
import sys

WORK = "components/shared/paint/scene_work.rs"
GATE = "preck/broker/src/display_list.rs"
PLACES = "components/paint/embedded_pages.rs"
SHARED = "components/shared/paint/display_list.rs"

BROKER = ["cargo", "test", "-p", "preck-broker", "--lib", "display_list"]
PAGES = ["cargo", "test", "-p", "servo-paint", "--lib", "embedded_pages"]
UNIT = ["cargo", "test", "-p", "servo-paint-api", "--lib", "scene_work"]

MUTANTS = [
    ("too much: first line", WORK, "self.shadow_work > MOST_SCENE_WORK", "false", UNIT),
    ("too much: second line", WORK, "self.shadows > MOST_SHADOWS_TOGETHER", "false", UNIT),
    ("window: own work not added", SHARED, "self.work.saturating_add(self.work_in(around))", "self.work_in(around)", PAGES),
    ("window: place not added", SHARED, "self.work.saturating_add(self.work_in(around))", "self.work", PAGES),
    ("window: not refused", PLACES, "if page != outermost && depth.whole_work_in(around) > room", "if false", PAGES),
    ("window: outermost refused", PLACES, "if page != outermost && depth", "if depth", PAGES),
    ("window: others not counted", PLACES, "MOST_WINDOW_WORK.saturating_sub(self.work_without(outermost, page))", "MOST_WINDOW_WORK", PAGES),
    ("window: old list counted", PLACES, "            if page == left_out {\n                continue;\n            }\n", "            let _ = left_out;\n", PAGES),
    ("window: pages in pages not counted", PLACES, "            to_do.extend(in_place(depth, around));\n", "", PAGES),
    ("window: not taken out", PLACES, " ||\n                work > room;", ";", PAGES),
    ("window: outermost taken out", PLACES, "if page != outer && has_no_place", "if has_no_place", PAGES),
    ("window: room not used up", PLACES, "room = room.saturating_sub(work);", "room = room.saturating_sub(0 * work);", PAGES),
    ("window: last painted first", PLACES, "in_place(depth, around).rev()", "in_place(depth, around)", PAGES),
    ("places: not refused", PLACES, "if depth.is_too_large_in(around)", "if false", PAGES),
    ("places: not taken out", PLACES, "                depth.is_too_large_in(around) ||\n", "", PAGES),
    ("gate: says no work", GATE, "work: self.work.total()", "work: 0", BROKER),
]


def main():
    bad = 0
    for number, (name, path, old, new, test) in enumerate(MUTANTS):
        original = open(path).read()
        if original.count(old) != 1:
            print(f"- {name}: NOT APPLIED ({original.count(old)} places)", flush=True)
            bad += 1
            continue
        if "--check" in sys.argv:
            continue
        open(path, "w").write(original.replace(old, new))
        run = subprocess.run(test, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        open(f"{sys.argv[1]}/mutant-{number}.log", "w").write(run.stdout)
        open(path, "w").write(original)
        if run.returncode == 0:
            answer = "SURVIVED"
        elif "test result: FAILED" not in run.stdout:
            answer = "DID NOT RUN"
        else:
            answer = "caught"
        bad += answer != "caught"
        print(f"- {name}: {answer}", flush=True)
    print(f"mutants: {len(MUTANTS)}, not caught: {bad}")
    return 1 if bad else 0


sys.exit(main())
