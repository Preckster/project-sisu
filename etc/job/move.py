# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The tests of a page that moves between windows, and then each mutant of the engine, which
the tests have to catch."""

import os
import pathlib
import subprocess

RESULTS = pathlib.Path(os.environ.get("JOB_RESULTS") or os.environ["OUT"])
MOVE = ["./mach", "test-unit", "-p", "servo", "--", "--test", "move_webview"]
OTHERS = ["./mach", "test-unit", "-p", "servo", "--", "--test", "device_lost",
          "--test", "drawing_stopped", "--test", "webview"]
PAINT = ["./mach", "test-unit", "-p", "servo-paint"]

PAINT_RS = "components/paint/paint.rs"
PAINTER_RS = "components/paint/painter.rs"

MUTANTS = [
    ("font-keys-not-shared", MOVE, PAINT_RS,
     "painter.fonts_of_the_window().1.also_given(&keys.0, &keys.1);", "let _ = &mut painter;"),
    ("instances-to-one", MOVE, PAINT_RS,
     "for mut painter in self.painters_of(painter_id) {\n                    painter.add_font_instance(",
     "for mut painter in self.painters_of(painter_id).take(1) {\n                    painter.add_font_instance("),
    ("images-to-one", MOVE, PAINT_RS,
     "painter.update_images(updates.clone());", ""),
    ("no-fonts-for-sibling", MOVE, PAINTER_RS,
     "sibling.fonts = self.fonts.clone();", ""),
    ("no-images-for-sibling", MOVE, PAINTER_RS,
     "sibling.record = self.record.without_display_lists();", ""),
    ("no-display-lists", MOVE, PAINTER_RS,
     "transaction.set_display_list(epoch, (pipeline_id, list));", "let _ = (epoch, pipeline_id, list);"),
    ("removal-by-id", MOVE, PAINT_RS,
     "!Rc::ptr_eq(painter, removed) && painter.borrow().painter_id == painter_id", "false"),
    ("numbers-copied", PAINT, "components/paint/font_resources.rs",
     "let number = self.numbers.borrow_mut().next();",
     "let own = KeyNumbers { key: self.numbers.borrow().key.clone(), used: self.numbers.borrow().used };\n"
     "        self.numbers = Rc::new(RefCell::new(own));\n"
     "        let number = self.numbers.borrow_mut().next();"),
]


def run(name, command):
    with open(RESULTS / f"{name}.log", "w") as log:
        code = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT).returncode
    lines = (RESULTS / f"{name}.log").read_text(errors="replace").splitlines()
    shown = [line for line in lines
             if "panicked" in line or line.startswith("error") or "Summary" in line or " FAIL " in line]
    print(f"== {name}: exit {code}", *shown[:12], sep="\n", flush=True)
    return code


failed = [name for name, command in (("move", MOVE), ("others", OTHERS), ("paint", PAINT))
          if run(name, command) != 0]
for name, command, path, old, new in MUTANTS:
    file = pathlib.Path(path)
    original = file.read_text()
    if original.count(old) != 1:
        print(f"== {name}: NOT APPLIED ({original.count(old)} places)")
        failed.append(name)
        continue
    file.write_text(original.replace(old, new))
    try:
        if run(name, command) == 0:
            print(f"== {name}: SURVIVED")
            failed.append(name)
    finally:
        file.write_text(original)
print("wrong:", failed or "nothing")
raise SystemExit(1 if failed else 0)
