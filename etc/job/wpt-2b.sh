#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The web platform tests of windows and `Location` on Boa, before (part 1) and after (part 2) the change.
set -o errexit
set -o nounset
set -o pipefail

BASE=005375015b5cc5f15c74ee012bb11dcc074e468f
OUT="${JOB_RESULTS}"
case "${JOB_PART}" in
1)
    name=base
    git fetch --quiet --depth 1 origin "${BASE}"
    git checkout --quiet --force "${BASE}"
    ;;
2) name=head ;;
*) exit 2 ;;
esac
git log -1 --format='%H %s'

./mach build --locked --features boa >"${OUT}/${name}-build.txt" 2>&1 || {
    tail -n 60 "${OUT}/${name}-build.txt"
    exit 1
}
# The runner compares with tests/wpt/meta, which describes SpiderMonkey: its exit code says nothing here.
./mach test-wpt --processes 4 --log-raw "${OUT}/${name}.log" \
    tests/wpt/tests/html/browsers/origin \
    tests/wpt/tests/html/browsers/the-window-object \
    tests/wpt/tests/html/browsers/windows \
    tests/wpt/tests/html/browsers/the-windowproxy-exotic-object \
    tests/wpt/tests/html/browsers/history/the-location-interface \
    >"${OUT}/${name}.txt" 2>&1 || true
grep -E 'Ran [0-9]+ tests|Unable to find' "${OUT}/${name}.txt" || true
grep -c '"suite_end"' "${OUT}/${name}.log"
gzip -f "${OUT}/${name}.log" "${OUT}/${name}.txt" "${OUT}/${name}-build.txt"
