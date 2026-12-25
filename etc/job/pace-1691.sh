#!/usr/bin/env bash
# Copyright (c) Preck.Dev
# Issue 1691: the tests of preck/shell/src/pace.rs, which needs no other crate.
# Unchanged: 200 runs of the timer test beside a busy loop for each core.
# Mutant: the clock keeps the first screen's rate; every run must fail.
set -euo pipefail
out="${JOB_RESULTS:?}"
file=preck/shell/src/pace.rs
name=a_timer_runs_at_the_screens_rate_and_follows_another_screen

build() { rustc --edition 2024 --test "$file" -o "$1"; }

build ./pace-clean.exe
./pace-clean.exe 2>&1 | tee "$out/all.log"

cores="$(nproc)"
busy=()
for _ in $(seq "$cores"); do
    (while :; do :; done) &
    busy+=("$!")
done
passed=0
for i in $(seq 200); do
    if ./pace-clean.exe "$name" >"$out/run.log" 2>&1; then
        passed=$((passed + 1))
    else
        echo "run $i:"; grep -A2 panicked "$out/run.log" || true
    fi
done
kill "${busy[@]}"
echo "unchanged under load ($cores busy loops): $passed of 200 passed" | tee "$out/summary.txt"

sed -i 's/^    let anchor = Instant::now();/    let anchor = Instant::now(); let mut kept = None;/' "$file"
sed -i 's/let period = period(screen.as_ref().and_then(|screen| screen.rate()));/let period = *kept.get_or_insert_with(|| period(screen.as_ref().and_then(|screen| screen.rate())));/' "$file"
grep -c 'get_or_insert_with' "$file"
build ./pace-mutant.exe
failed=0
for i in $(seq 20); do
    if ! ./pace-mutant.exe "$name" >"$out/mutant.log" 2>&1; then
        failed=$((failed + 1))
    fi
done
grep -A2 panicked "$out/mutant.log" || true
echo "mutant (old screen's rate kept): $failed of 20 failed" | tee -a "$out/summary.txt"
[ "$passed" = 200 ] && [ "$failed" = 20 ]
