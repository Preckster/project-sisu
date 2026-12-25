#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue #1435: the test of a broken-off video, with the change and with its rule taken out.
set -u
element=components/script/dom/html/embedded_content/htmlmediaelement.rs
run() {
    ./mach test-unit --package servo --features media-gstreamer -- -E 'binary(=multiprocess) & test(broken_off_clip)' \
        >"$JOB_RESULTS/$1.log" 2>&1
    echo "$1: exit $?" | tee -a "$JOB_RESULTS/summary.md"
    grep -E "PASS|FAIL|TIMEOUT|neither|left:|right:|tests run|^error" "$JOB_RESULTS/$1.log" | tail -30
}
run with-the-change
sed -i 's/PlaybackDirection::Forwards if self.download_broke_off() =>/PlaybackDirection::Forwards if false \&\& self.download_broke_off() =>/' "$element"
git diff --stat | grep -q htmlmediaelement || { echo "the mutant was not applied"; exit 1; }
run without-the-rule
git checkout -- "$element"
grep -q "with-the-change: exit 0" "$JOB_RESULTS/summary.md" && grep -q "without-the-rule: exit 100" "$JOB_RESULTS/summary.md"
