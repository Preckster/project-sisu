#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue 1502: the tests, then the mutants of the sum for a window.
cd "$(git rev-parse --show-toplevel)" || exit 1
status=0
run() {
    name=$1
    shift
    if timeout 2400 "$@" > "$JOB_RESULTS/$name.log" 2>&1; then
        echo "- $name: ok" | tee -a "$JOB_RESULTS/summary.md"
    else
        echo "- $name: FAILED" | tee -a "$JOB_RESULTS/summary.md"
        grep -E "^error|panicked|FAILED|-->" "$JOB_RESULTS/$name.log" | head -30
        status=1
    fi
}
run unit cargo test -p servo-paint-api --lib scene_work
run pages cargo test -p servo-paint --lib embedded_pages
run gate cargo test -p preck-broker --lib display_list
run gate-process cargo test -p preck-broker --test display_list
python3 etc/job/1502_window_mutants.py "$JOB_RESULTS" | tee -a "$JOB_RESULTS/summary.md"
[ "${PIPESTATUS[0]}" = 0 ] || status=1
exit $status
