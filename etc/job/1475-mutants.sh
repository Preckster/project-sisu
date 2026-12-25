#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Two mutants of the downloads focus change: each must make a test of downloads fail.
set -u

run() {
    cargo test --locked -p preck-shell --lib -- download >"$JOB_RESULTS/$1.log" 2>&1
    echo "$1: exit $?" | tee -a "$JOB_RESULTS/summary.md"
    grep -E "FAILED|test result" "$JOB_RESULTS/$1.log" | tee -a "$JOB_RESULTS/summary.md"
}

run unchanged
sed -i 's/if press.starts_or_stops() &&/if false \&\&/' preck/shell/src/download_page.rs
run no-start-and-stop-rule
git checkout -q -- preck/shell/src/download_page.rs
sed -i 's/\.filter(|id| self\.downloads\.list\.get(\*id)\.is_some());/;/' preck/shell/src/app/downloads.rs
git diff --stat
run menu-of-a-gone-row-left-open
git checkout -q -- preck/shell/src/app/downloads.rs
