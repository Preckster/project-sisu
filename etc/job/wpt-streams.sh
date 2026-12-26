#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue #1819: the web platform tests of streams/ and fetch/api/response/ on one commit, part 1 on
# SpiderMonkey's build and part 2 on Boa's. The raw logs are compared by name afterwards.
set -eu

if [ "$JOB_PART" = 1 ]; then
    engine=sm
    ./mach build --locked
else
    engine=boa
    ./mach build --locked --features boa
fi
# `test-wpt` ends with an error on both builds: it compares with tests/wpt/meta.
./mach test-wpt --processes 4 --log-raw "$JOB_RESULTS/$engine.raw.log" streams fetch/api/response \
    > "$JOB_RESULTS/$engine.output.txt" 2>&1 || true
gzip -f "$JOB_RESULTS/$engine.raw.log" "$JOB_RESULTS/$engine.output.txt"
