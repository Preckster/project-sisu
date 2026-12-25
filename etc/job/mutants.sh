#!/bin/sh
# Copyright (c) Preck.Dev
# This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
# If a copy of the MPL was not distributed with this file, You can obtain one at
# https://mozilla.org/MPL/2.0/.
# The two mutants of the 64 KiB limit in `RequestBody::keep`, against the unit tests of a kept body.
set -u
file=components/shared/net/request.rs
old='if bytes.len() <= KEPT_BODY_LIMIT {'
summary="$JOB_RESULTS/summary.md"
cp "$file" "$JOB_RESULTS/request.rs.orig"

unit() { timeout 1800 cargo test --locked -p servo-net-traits --lib kept_body > "$JOB_RESULTS/$1.log" 2>&1; }

unit baseline
status=$?
echo "- baseline: exit $status" >> "$summary"
[ "$status" -eq 0 ] || exit 1

for mutant in less_than no_limit; do
    case $mutant in
        less_than) new='if bytes.len() < KEPT_BODY_LIMIT {' ;;
        no_limit) new='if true {' ;;
    esac
    sed -i "s/$old/$new/" "$file"
    if ! grep -qF "$new" "$file"; then
        echo "- $mutant: NOT APPLIED" >> "$summary"
        exit 1
    fi
    unit "$mutant"
    status=$?
    if [ "$status" -ne 0 ] && grep -qF 'keep_takes_a_body_of_64_kib_and_not_one_byte_more ... FAILED' "$JOB_RESULTS/$mutant.log"; then
        echo "- $mutant: caught (exit $status)" >> "$summary"
    else
        echo "- $mutant: NOT CAUGHT (exit $status)" >> "$summary"
    fi
    cp "$JOB_RESULTS/request.rs.orig" "$file"
done
