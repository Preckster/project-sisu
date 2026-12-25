#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Boa fork, topic sticky-in-place (#1672). Part 1: format, tests, Clippy, mutants. Part 2: times and Test262
# before and after. Part 3: the web platform tests in the browser with the pin on it.
R=$JOB_RESULTS
HEAD_REV=eac3344b0ffa6ba938f77a38db3bb1143e1b0bfd
BASE_REV=cbdb754b
S=$R/summary.md
JOB_DIR=$PWD/etc/job
WPT=$PWD/tests/wpt/tests
say() { echo "== $*" | tee -a "$S"; }
short() { grep -E 'test result|FAILED|panicked|^error|left:|right:' | sort | uniq -c | head -30 | tee -a "$S"; }

if [ "$JOB_PART" = 3 ]; then
    ./mach build --profile checked-release --features boa --locked > "$R/build.log" 2>&1 ||
        { say "no build"; tail -30 "$R/build.log"; exit 1; }
    ./mach test-wpt --profile checked-release --processes 1 --timeout-multiplier 10 --binary-arg=--multiprocess \
        --log-raw "$R/wpt.raw" /encoding/encodeInto-tail-unmodified.any.html \
        /html/canvas/element/manual/fill-and-stroke-styles/canvas_colorsandstyles_createlineargradient_001.htm \
        /html/semantics/scripting-1/the-script-element/module/dynamic-import/microtasks/basic.any.html \
        /websockets/idlharness.any.html /xhr/idlharness.any.html > "$R/wpt.log" 2>&1
    jq -rs 'map(select(.test)) | group_by(.test)[] | (map(select(.action == "test_end"))[0]) as $e |
        "\($e.status) \($e.test) \(($e.time - map(select(.action == "test_start"))[0].time) / 1000) s"' \
        "$R/wpt.raw" | tee -a "$S"
    say "wpt done"
    exit 0
fi

git clone -q https://github.com/Preckster/boa.git "$RUNNER_TEMP/new" || exit 1
cd "$RUNNER_TEMP/new" || exit 1
git checkout -q "$HEAD_REV" || exit 1
git worktree add -q "$RUNNER_TEMP/old" "$BASE_REV" || exit 1

if [ "$JOB_PART" = 2 ]; then
    python3 "$JOB_DIR/kernels.py" "$WPT" "$RUNNER_TEMP/k" || exit 1
    for v in old new; do
        cd "$RUNNER_TEMP/$v" || exit 1
        mkdir -p core/engine/examples
        cp "$JOB_DIR/time_script.rs" core/engine/examples/
        cargo build -q --release -p boa_engine --features annex-b --example time_script || exit 1
    done
    for f in "$RUNNER_TEMP"/k/*.js; do
        for v in old new; do
            echo "$v $(basename "$f") $("$RUNNER_TEMP/$v/target/release/examples/time_script" "$f")" | tee -a "$S"
        done
    done
    for v in old new; do
        cd "$RUNNER_TEMP/$v" || exit 1
        cargo build -q --release -p boa_tester --no-default-features \
            --features annex-b,boa_engine/xsum,boa_engine/intl_bundled || exit 1
        target/release/boa_tester run -o "$RUNNER_TEMP/res-$v" > "$R/t262-$v.log" 2>&1
        tail -12 "$R/t262-$v.log" | tee -a "$S"
    done
    target/release/boa_tester compare "$(find "$RUNNER_TEMP/res-old" -name latest.json | head -1)" \
        "$(find "$RUNNER_TEMP/res-new" -name latest.json | head -1)" 2>&1 | tail -40 | tee -a "$S"
    say "times done"
    exit 0
fi

: > rustfmt.toml
EXEC=vendor/regress/src/classicalbacktrack.rs
MOD=core/engine/src/builtins/regexp/mod.rs
tests() {
    cargo test -p regress --test only_here
    cargo test -p regress --features utf16 --test only_here
    cargo test -p boa_engine --features annex-b --lib regexp
}
say fmt
cargo fmt --all --check -- --config-path rustfmt.toml 2>&1 | head -40 | tee -a "$S"
say "regress, then with utf16"
cargo test -p regress 2>&1 | short
cargo test -p regress --features utf16 2>&1 | short
say boa_engine
cargo test --no-fail-fast -p boa_engine --features annex-b 2>&1 | short
say clippy
cargo clippy -p regress -p boa_engine --features boa_engine/annex-b --all-targets 2>&1 |
    grep -E -A3 '^(warning|error)' | head -30 | tee -a "$S"
mutant() { # name, file, sed
    sed -i "$3" "$2"
    say "mutant $1: $(git diff --quiet -- "$2" && echo NOT APPLIED)"
    tests 2>&1 | short
    git checkout -q -- "$2"
}
mutant "goes on after a failure" $EXEC 's/ || self.only_here {/ {/'
mutant "looks for the first byte" $EXEC 's/ && !self.only_here {/ {/'
for n in 1 2 3; do
    line=$(grep -n 'only_here(sticky)' $MOD | sed -n "${n}p" | cut -d: -f1)
    mutant "call $n without it" $MOD "${line}d"
done
say "tests done"
