#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Test262 after and before, with the names of the tests that panic (issue 561). Not for merging.
# Usage: t262.sh BEFORE AFTER
set -o nounset
before=$1
after=$2
export RUSTC_WRAPPER= RUST_BACKTRACE=1
mkdir -p "$OUT"
work=$(mktemp -d "$OUT/t262-XXXXXX")
git clone -q https://github.com/Preckster/boa.git "$work/boa" || exit 1
for side in after before; do
    commit=${!side}
    git clone -q "$work/boa" "$work/$side"
    git -C "$work/$side" fetch -q origin "$commit" 2> /dev/null
    git -C "$work/$side" checkout -q -B t262 "$commit" || exit 1
    BOA_REPOSITORY="file://$work/$side" BOA_REF=t262 BOA_COMMIT=$commit CARGO_TARGET_DIR=$work/target \
        bash docs/design/boa-swap/measure/run_test262.sh "$work/t262-$side" ours-intl > "$OUT/t262-$side.txt" 2>&1
    echo "test262 $side: $?"
    tail -n 14 "$OUT/t262-$side.txt"
    cp "$work/target/release/boa_tester" "$OUT/boa_tester-$side"
    cp "$(find "$work/t262-$side/results-ours-intl" -name latest.json | head -1)" "$OUT/t262-$side.json"
    cp "$work/t262-$side/results-ours-intl.log" "$OUT/t262-$side.log"
    grep -n -a -i 'panicked at\|last panic\|overflow' "$OUT/t262-$side.log" | head -20
done
"$OUT/boa_tester-after" compare "$OUT/t262-before.json" "$OUT/t262-after.json" 2>&1 | tail -40
cd "$work/t262-after/boa" || exit 1
"$OUT/boa_tester-after" run -v -o "$work/again" > "$OUT/t262-again.log" 2>&1
tail -n 7 "$OUT/t262-again.log"
grep -n -a -i 'panicked at\|last panic\|overflow' "$OUT/t262-again.log" | head
