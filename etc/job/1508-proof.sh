#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Issue #1508. Part 1: the new test, then the same with the mend taken out (it must fail).
# Part 2: 100 rounds of the downloads page test, pages in content processes.
sum="$JOB_RESULTS/summary.md"
if [ "$JOB_PART" = 1 ]; then
  run() {
    cargo nextest run --locked -p servo --test multiprocess -E 'test(load_without_page)' --no-fail-fast >"$JOB_RESULTS/$1.log" 2>&1
    echo "$1: exit $?" >>"$sum"
    grep -E 'PASS|FAIL|Summary|did not|not asked|^error' "$JOB_RESULTS/$1.log" | head -30 >>"$sum"
  }
  run with-mend
  sed -i 's/^\( *\)\.or_else(|| webview.first_page_given_up.take())\r\?$//' components/constellation/constellation.rs
  echo "mutant: lines left $(grep -c 'first_page_given_up.take' components/constellation/constellation.rs)" >>"$sum"
  run mutant
else
  export PRECK_SHELL_TEST_MULTIPROCESS=1
  cargo test --locked -p preck-shell --test downloads_page --no-run || exit 1
  failed=0
  for n in $(seq 1 100); do
    if ! timeout 600 cargo test --locked -p preck-shell --test downloads_page -- --nocapture >"$JOB_RESULTS/round.log" 2>&1; then
      failed=$((failed + 1))
      cp "$JOB_RESULTS/round.log" "$JOB_RESULTS/fail-$n.log"
      grep -m3 'timed out\|panicked' "$JOB_RESULTS/round.log" >>"$sum"
      ((failed >= 5)) && break
    fi
  done
  rm -f "$JOB_RESULTS/round.log"
  echo "rounds $n, failed $failed" >>"$sum"
fi
