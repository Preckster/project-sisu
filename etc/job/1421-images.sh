#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue #1421. Part 1: the broker's tests and the mutants. Part 2: the engine test with honest
# pages. Parts 3 and 4: the smoke test and web platform tests with several processes, counting
# refused display lists.
set -u -o pipefail
R="${JOB_RESULTS:?}"
S="$R/summary.md"
: > "$S"
say() { echo "$*" | tee -a "$S"; }
failed=0
say "head: $(git rev-parse HEAD), part $JOB_PART"

if [ "$JOB_PART" = 1 ]; then
    broker() {
        cargo test --locked -p preck-broker --lib display_list > "$R/$1-unit.log" 2>&1 &&
            cargo test --locked -p preck-broker --test display_list > "$R/$1-gate.log" 2>&1
    }
    if broker whole; then
        say "broker tests: pass"
    else
        say "broker tests: FAIL"
        tail -60 "$R"/whole-*.log
        exit 1
    fi
    cat > "$R/mutate.py" <<'EOF'
import sys
from pathlib import Path

list_, paint, gpu = ("preck/broker/src/display_list.rs", "preck/broker/src/paint.rs",
                     "preck/broker/src/gpu.rs")
file, old, new = {
    "image": (list_, "self.own_image(image.image_key)?;\n            },\n            DisplayItem::RepeatingImage",
              "},\n            DisplayItem::RepeatingImage"),
    "repeating-image": (list_, "image.tile_spacing)?;\n                self.own_image(image.image_key)?;",
                        "image.tile_spacing)?;"),
    "border": (list_, "NinePatchBorderSource::Image(key, _) => self.own_image(key)?,",
               "NinePatchBorderSource::Image(..) => {},"),
    "mask": (list_, "self.own_image(clip.image_mask.image)?;", ""),
    "gate-asks-nothing": (paint, "record.knows_image_key(key)", "true || record.knows_image_key(key)"),
    "deleted-image-is-unknown": (gpu, "self.gpu().images.knows(key)\n", "self.gpu().images.holds(key)\n"),
    # Issue #1014, the one mutant that had not run: nested reference frame items pass.
    "nested-reference-frames": (list_, "if matches!(self.open.last(), Some(Open::ReferenceFrame)) {",
                                "if false {"),
}[sys.argv[1]]
text = Path(file).read_text()
assert text.count(old) == 1, (sys.argv[1], text.count(old))
Path(file).write_text(text.replace(old, new))
EOF
    for mutant in image repeating-image border mask gate-asks-nothing deleted-image-is-unknown \
        nested-reference-frames; do
        python3 "$R/mutate.py" "$mutant" || { say "$mutant: NOT APPLIED"; failed=1; continue; }
        if broker "$mutant"; then
            say "$mutant: SURVIVED"
            failed=1
        else
            say "$mutant: caught by $(grep -ho '^test [^ ]* \.\.\. FAILED' "$R/$mutant"-*.log |
                awk '{print $2}' | tr '\n' ' ')$(grep -ho '^error\[E[0-9]*\]' "$R/$mutant"-*.log | head -1)"
        fi
        git checkout -q -- preck/broker/src
    done
elif [ "$JOB_PART" = 2 ]; then
    ./mach test-unit -p servo test_an_honest_page_keeps > "$R/engine.log" 2>&1
    code=$?
    say "engine tests of honest pages: exit $code"
    grep -E "PASS|FAIL|Summary|panicked|left:|right:|^error" "$R/engine.log" | tail -30 | tee -a "$S"
    failed=$code
else
    ./mach build --locked > "$R/build.log" 2>&1 &&
        cargo build --locked -p preck-headless >> "$R/build.log" 2>&1 ||
        { say "build failed"; tail -40 "$R/build.log"; exit 1; }
    if [ "$JOB_PART" = 3 ]; then
        target/debug/preck-headless smoke > "$R/smoke.log" 2>&1
        say "smoke: exit $?, $(grep -c 'its display list' "$R/smoke.log") refused lists"
        dirs="css/css-masking css/css-images css/css-backgrounds html/semantics/embedded-content"
    else
        dirs="html/canvas/element css/CSS2 css/filter-effects css/compositing"
    fi
    for tests in $dirs; do
        name="${tests//\//-}"
        ./mach test-wpt --multiprocess --log-raw "$R/$name.raw" "$tests" > "$R/$name.log" 2>&1
        say "$tests: exit $?, $(grep -Ec '"action": ?"test_end"' "$R/$name.raw") tests," \
            "$(grep -c 'its display list' "$R/$name.raw") lines with a refused list," \
            "$(grep -c 'an image that its process was not given' "$R/$name.raw") for an image"
        grep -ho 'its display list[^"\\]*' "$R/$name.raw" | sort | uniq -c | tee -a "$S"
        # The raw logs are large.
        gzip -f "$R/$name.raw"
    done
fi
exit $failed
