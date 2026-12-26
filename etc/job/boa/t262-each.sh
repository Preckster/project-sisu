#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Test262 for a base and some branches of the Boa fork, then format, Clippy and tests of each. Not for merging.
# Usage: t262-each.sh NAME=COMMIT... (the first is the base)
set -o nounset
export RUSTC_WRAPPER= RUST_BACKTRACE=1 CARGO_INCREMENTAL=0
features=boa_engine/annex-b,boa_engine/float16,boa_engine/intl_bundled,boa_engine/xsum
mkdir -p "$OUT"
work=$(mktemp -d "$OUT/t262-XXXXXX")
git clone -q https://github.com/Preckster/boa.git "$work/boa" || exit 1
base=${1%%=*}
panics() { grep -n -a -i 'panicked at\|last panic\|overflow' "$1" | head -20; }
for pair in "$@"; do
    name=${pair%%=*}
    commit=${pair#*=}
    echo "=== $(date +%H:%M:%S) $name $commit"
    git clone -q "$work/boa" "$work/$name"
    git -C "$work/$name" checkout -q -B t262 "$commit" || exit 1
    BOA_REPOSITORY="file://$work/$name" BOA_REF=t262 BOA_COMMIT=$commit CARGO_TARGET_DIR=$work/target \
        bash docs/design/boa-swap/measure/run_test262.sh "$work/t262-$name" ours-intl > "$OUT/t262-$name.txt" 2>&1
    echo "test262 $name: $?"
    grep -E '^(Passed|Failed|Ignored) tests' "$OUT/t262-$name.txt"
    cp "$work/target/release/boa_tester" "$OUT/boa_tester-$name"
    cp "$(find "$work/t262-$name/results-ours-intl" -name latest.json | head -1)" "$OUT/t262-$name.json"
    cp "$work/t262-$name/results-ours-intl.log" "$OUT/t262-$name.log"
    panics "$OUT/t262-$name.log"
    if [ "$name" != "$base" ]; then
        "$OUT/boa_tester-$name" compare "$OUT/t262-$base.json" "$OUT/t262-$name.json" 2>&1 | tail -30
    fi
done
for pair in "${@:2}"; do
    name=${pair%%=*}
    echo "=== $(date +%H:%M:%S) again, and tests: $name"
    (
        cd "$work/t262-$name/boa" || exit 1
        "$OUT/boa_tester-$name" run -v -o "$work/again-$name" > "$OUT/t262-$name-again.log" 2>&1
        grep -a -E '^(Passed|Failed) tests' "$OUT/t262-$name-again.log"
        panics "$OUT/t262-$name-again.log"
    )
    (
        cd "$work/$name" || exit 1
        export CARGO_TARGET_DIR=$work/target-tests
        cargo fmt -p boa_engine -p boa_string --check
        echo "fmt=$?"
        cargo test --no-fail-fast -p boa_string -p boa_engine --features "$features" > "$OUT/tests-$name.txt" 2>&1
        echo "tests=$? passed: $(grep -a '^test result' "$OUT/tests-$name.txt" | awk '{n += $4} END {print n}')"
        grep -a -E '^error|FAILED|panicked' "$OUT/tests-$name.txt" | head -20
        cargo clippy --keep-going -p boa_string -p boa_engine --all-targets --features "$features" -- -D warnings \
            -A clippy::assert_is_empty -A clippy::struct_excessive_bools > "$OUT/clippy-$name.txt" 2>&1
        echo "clippy=$?"
        grep -a -E '^error' -A5 "$OUT/clippy-$name.txt" | head -40
    )
done
echo "=== $(date +%H:%M:%S) END"
