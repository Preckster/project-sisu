#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Issue #1711: the test as it is must pass, and must fail when
# use_ipc_thread_storage() no longer sends.
set -u
file=components/shared/base/generic_channel/mod.rs
run() {
    cargo nextest run --locked -p servo-base thread_storage >"$JOB_RESULTS/$1.log" 2>&1
    local code=$?
    tail -n 30 "$JOB_RESULTS/$1.log"
    return $code
}

run unchanged
unchanged=$?

sed -i 's/^        let _ = sender\.send(());$/        let _ = sender;/' "$file"
if git diff --quiet -- "$file"; then
    echo "the mutant did not apply"
    exit 1
fi
run mutant
mutant=$?
git checkout -- "$file"

{
    echo "unchanged: exit $unchanged (0 expected)"
    echo "without the send: exit $mutant (not 0 expected)"
} | tee "$JOB_RESULTS/summary.md"
# A mutant that does not compile proves nothing: the test itself has to have failed.
[ "$unchanged" -eq 0 ] && [ "$mutant" -ne 0 ] &&
    grep -q "FAIL\|SIGABRT\|ABORT" "$JOB_RESULTS/mutant.log"
