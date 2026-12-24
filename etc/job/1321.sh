#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue #1321. Part 1 first runs the new test without the new rule, which has to fail, and with it.
# Every part then runs the SVG page tests ten times and counts the panics.
set -u
results=${JOB_RESULTS:?}
rule=components/script/dom/window/windowproxy.rs
new_test="cargo nextest run --locked --no-fail-fast -p servo --test multiprocess left_frame_of_another_site"

if [ "${JOB_PART:-1}" = 1 ]; then
  cp "$rule" "$results/windowproxy.rs"
  sed -i '/if !globalscope.is::<Window>() {/,+2d' "$rule"
  git diff --stat
  echo "== without the rule, which should fail"
  timeout 3600 $new_test > "$results/mutant.log" 2>&1
  echo "exit: $?"
  grep -E "panicked|assertion failed|no (one|two)-|PASS|FAIL|Summary" "$results/mutant.log" | head -n 30
  cp "$results/windowproxy.rs" "$rule"
  echo "== with the rule"
  timeout 1800 $new_test > "$results/test.log" 2>&1
  echo "exit: $?"
  grep -E "panicked|assertion failed|no (one|two)-|PASS|FAIL|Summary" "$results/test.log" | head -n 30
  echo "== the other tests of left pages"
  timeout 1800 cargo nextest run --locked --no-fail-fast -p servo --test multiprocess left_page_frames > "$results/left.log" 2>&1
  echo "exit: $?"
  grep -E "panicked|FAIL|Summary" "$results/left.log" | head -n 30
fi

./mach build > "$results/build.log" 2>&1 || { grep -A 14 '^error' "$results/build.log"; exit 1; }
for round in $(seq 10); do
  timeout 1500 ./mach test-wpt tests/wpt/mozilla/tests/mozilla/svg tests/wpt/tests/svg/struct \
    tests/wpt/tests/svg/styling tests/wpt/tests/svg/linking tests/wpt/tests/svg/painting \
    tests/wpt/tests/svg/render > "$results/wpt-$round.log" 2>&1
  status=$?
  panics=$(grep -c "is::<Window>" "$results/wpt-$round.log")
  ran=$(grep -m1 -E "^Ran " "$results/wpt-$round.log")
  echo "round $round: exit $status, assertion lines $panics, $ran" | tee -a "$results/summary.md"
  grep -h -A3 "panicked" "$results/wpt-$round.log" | head -n 8
done
