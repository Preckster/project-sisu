#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Every web platform test on both builds, for the first two lines of the switch's gate (issue #1817, milestone-6.md,
# 10-3), as a job by hand in four parts (docs/checks.md, "Jobs by hand"):
#
#   1 and 2  SpiderMonkey's build with its default preferences, half of the tests each
#   3 and 4  Boa's build, the same halves
#
# Left out are the reference tests without script: reftests-on-boa.md has them, and they do not depend on the engine.
# Each half runs in four slices, so that a part that reaches its time limit keeps the slices that ended.
# Read the logs with wpt_both_builds.py.
set -o errexit
set -o nounset
set -o pipefail

case "${JOB_PART}" in
1 | 2) name=sm features=() ;;
3 | 4) name=boa features=(--features boa) ;;
*)
    echo "there is no part ${JOB_PART}"
    exit 2
    ;;
esac

./mach build --locked "${features[@]}"
ended=0
for step in 0 1 2 3; do
    slice=$((step * 2 + (JOB_PART - 1) % 2 + 1))
    log="${JOB_RESULTS}/${name}-${slice}.log"
    # The runner compares with tests/wpt/meta, so its exit code says nothing about Boa.
    ./mach test-wpt --processes 4 --total-chunks 8 --this-chunk "${slice}" --chunk-type id_hash \
        --exclude-file docs/design/boa-swap/baseline/script-free-reftests.txt \
        --log-raw "${log}" >"${JOB_RESULTS}/${name}-${slice}.txt" 2>&1 || true
    if grep -q '"suite_end"' "${log}"; then
        ended=$((ended + 1))
    else
        echo "slice ${slice} did not end"
        tail -n 30 "${JOB_RESULTS}/${name}-${slice}.txt"
    fi
    gzip -f "${log}" "${JOB_RESULTS}/${name}-${slice}.txt"
    echo "slice ${slice}: ${SECONDS} s since the start"
done
[[ "${ended}" == 4 ]]
