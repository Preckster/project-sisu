#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue #1627: with the icon filed under the address said last, the unit test must fail.
set -u
out="$JOB_RESULTS/summary.md"
run() { cargo test --locked -p preck-shell --lib icon_tests 2>&1 | tee "$JOB_RESULTS/$1.log"; }

run unchanged
echo "unchanged: exit ${PIPESTATUS[0]}" >>"$out"
grep -E '^test |test result' "$JOB_RESULTS/unchanged.log" >>"$out"

sed -i 's/site_of(&document)?/{ let _ = document; self.url.borrow().as_ref().and_then(site_of)? }/' preck/shell/src/engine.rs
git diff --stat >>"$out"
run mutant
echo "mutant (address said last)" >>"$out"
grep -E '^test |test result|^error' "$JOB_RESULTS/mutant.log" >>"$out"
exit 0
