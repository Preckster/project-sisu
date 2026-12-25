#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Issue #1508: the page test of downloads, again and again, with pages in content processes.
# A round that fails keeps its whole log. Part 2 adds the lockdown of every second worker.
export RUSTFLAGS="-D warnings"
export PRECK_SHELL_TEST_MULTIPROCESS=1
cargo test --locked -p preck-shell --test downloads_page --no-run || exit 1

deadline=$((SECONDS + 2700))
worker() {
  local w=$1 n=0 failed=0 log="$JOB_RESULTS/worker$1.log"
  while ((SECONDS < deadline && n < 200)); do
    n=$((n + 1))
    if RUST_LOG=warn,constellation=debug,servo_constellation=debug \
      cargo test --locked -p preck-shell --test downloads_page -- --nocapture >"$log" 2>&1; then
      rm -f "$log"
    else
      failed=$((failed + 1))
      mv "$log" "$JOB_RESULTS/fail-w$w-$n.log"
      grep -m3 'timed out\|panicked' "$JOB_RESULTS/fail-w$w-$n.log"
      ((failed >= 5)) && break
    fi
  done
  echo "worker $w: rounds $n, failed $failed" | tee -a "$JOB_RESULTS/summary.md"
}

# Part 1: one at a time, as the check runs it. Part 2: four at once, for load.
workers=1
((JOB_PART == 2)) && workers=4
for w in $(seq "$workers"); do worker "$w" & done
wait
grep -h 'timed out' "$JOB_RESULTS"/fail-*.log | head -20
exit 0
