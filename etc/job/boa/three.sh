#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Three topics of the Boa fork together: further-prototypes, typed-elements and text-search (issue #561).
# Part 1: format, all tests, Clippy, each topic compiled alone. Part 2: Test262 before and after. Part 3: mutants.
set -o nounset
tree=$PWD
OUT=$JOB_RESULTS
base=81109a9fdb4b76fffe532b06ec6c6b8ef7badea3
new=314b1c867e87aa293328a71284afe2fd55db299e
features=boa_engine/annex-b,boa_engine/float16,boa_engine/intl_bundled,boa_engine/xsum
unset RUSTFLAGS
export RUSTC_WRAPPER=
rustup toolchain install 1.99.1 --profile minimal -c rustfmt -c clippy
export RUSTUP_TOOLCHAIN=1.99.1 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
# Outside the browser's tree: Cargo would take the fork for a member of its workspace.
work=$(dirname "$tree")/boa-work
mkdir -p "$work"
git clone -q https://github.com/Preckster/boa.git "$work/boa" || exit 1
for side in before after; do
    commit=$new
    [ "$side" = before ] && commit=$base
    git clone -q "$work/boa" "$work/$side"
    git -C "$work/$side" fetch -q origin "$commit" 2> /dev/null
    git -C "$work/$side" checkout -q -B t262 "$commit" || exit 1
    echo "$side $(git -C "$work/$side" log -1 --format='%H %s')"
done

case $JOB_PART in
1)
    cd "$work/after" || exit 1
    status=0
    cargo fmt --all --check > "$OUT/fmt.txt" 2>&1; echo "fmt=$?"; head -n 80 "$OUT/fmt.txt"
    cargo test --no-fail-fast -p boa_string -p boa_ast -p boa_parser -p boa_engine -p regress --features "$features" > "$OUT/tests.log" 2>&1 || status=1
    echo "tests=$status"
    grep -E '^test result|FAILED|panicked|^error' "$OUT/tests.log"
    cargo clippy --keep-going -p boa_string -p boa_engine --all-targets --features "$features" -- -D warnings \
        -A clippy::assert_is_empty -A clippy::struct_excessive_bools > "$OUT/clippy.log" 2>&1
    echo "clippy=$?"
    grep -E '^(error|warning)' -A9 "$OUT/clippy.log" | grep -v '^warning: unused workspace' | head -n 120
    PRECK_PROGRAMS=4000 cargo test --release -p boa_engine --features "$features" --lib -- random_programs_give 2>&1 | tail -n 5
    git checkout -q 1ee6de9fe45e98df36c3c144c28c037d8c6039fb && cargo test -p boa_engine --features "$features" --lib -- prototype_caches inline_cache typed_array 2>&1 | grep -E '^error|FAILED|panicked|^test result|^warning: unused [iv]'
    git checkout -q e8e25e7857f83d368dba41d35833d60a01a16945 && cargo test -p boa_string 2>&1 | grep -E '^error|FAILED|panicked|^test result'
    exit $status ;;
2)
    cd "$tree" || exit 1
    for side in before after; do
        BOA_REPOSITORY="file://$work/$side" BOA_REF=t262 \
            BOA_COMMIT=$(git -C "$work/$side" rev-parse HEAD) CARGO_TARGET_DIR=$work/target-t262 \
            bash docs/design/boa-swap/measure/run_test262.sh "$work/t262-$side" ours-intl > "$OUT/t262-$side.txt" 2>&1
        echo "test262 $side: $?"
        tail -n 14 "$OUT/t262-$side.txt"
        cp "$work/t262-$side/results-ours-intl/latest.json" "$OUT/t262-$side.json"
    done
    "$work/target-t262/release/boa_tester" compare "$OUT/t262-before.json" "$OUT/t262-after.json" 2>&1 | tail -60 ;;
3)
    cd "$work/after" || exit 1
    cargo fetch
    python3 "$tree/etc/job/boa/mutate.py" "$tree/etc/job/boa/list_three.py" "$work/after" "$work/mutants" 2 | tee "$OUT/mutants.md" ;;
esac
