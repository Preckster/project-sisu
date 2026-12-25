#!/usr/bin/env bash
# Copyright (c) Preck.Dev
# Not part of the pull request: the review's round 1. Broker tests, Clippy and three mutants.
set -u
git config --global --add safe.directory "$PWD"
OUT="${OUT:-$JOB_RESULTS}"
mkdir -p "$OUT"
echo "== broker tests"
cargo test -p preck-broker --no-fail-fast >"$OUT/broker.log" 2>&1
echo "broker tests: exit $?"
grep -E -A6 "^error|panicked|FAILED" "$OUT/broker.log" | head -60
echo "== clippy"
cargo clippy -p preck-broker --all-targets -- --deny warnings >"$OUT/clippy.log" 2>&1
echo "clippy: exit $?"
grep -E -A8 "^(error|warning)" "$OUT/clippy.log" | head -30

mutant() { # name file sed-expression test-binary filter
    cp "$2" "$OUT/saved"
    sed -i "$3" "$2"
    if cmp -s "$2" "$OUT/saved"; then
        echo "MUTANT $1: NOT APPLIED"
    elif cargo test -p preck-broker --test "$4" "$5" >"$OUT/mutant-$1.log" 2>&1; then
        echo "MUTANT $1: SURVIVED"
    else
        echo "MUTANT $1: caught"
        grep -E "^error|panicked" -A2 "$OUT/mutant-$1.log" | head -6
    fi
    cp "$OUT/saved" "$2"
}
mutant pictures-not-marked preck/broker/src/paint.rs \
    's/=> record\.lose_images(updates),/=> { let _ = updates; },/' lost_pictures check_744
mutant font-not-marked preck/broker/src/paint.rs \
    's/record\.fonts()\.lost\.insert(\*key);/let _ = key;/' lost_pictures check_744
mutant record-not-closed preck/broker/tests/descriptor_budget.rs \
    '/check_744_a_process_that_is_not_started/,/^}/s/record\.close();/let _ = 0;/' \
    descriptor_budget check_744

echo "== constellation"
cargo clippy -p servo-constellation --features multiprocess -- --deny warnings >"$OUT/constellation.log" 2>&1
echo "constellation: exit $?"
grep -E -A8 "^(error|warning)" "$OUT/constellation.log" | head -30
