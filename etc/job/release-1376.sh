#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue #1376: does the test see that the constellation no longer releases the lock of a page
# that was left? The test runs alone: the engine's options can be set once in a process.
set -u
: "${OUT:?}"
summary="$OUT/summary.md"
: > "$summary"
file=components/constellation/constellation.rs
name=a_busy_page_that_is_left_does_not_keep_the_system_awake

run() {
    cargo test --locked -p servo --test wake_lock "$name" -- --exact > "$OUT/$1.log" 2>&1
    local code=$?
    grep -E '^error|^test |^test result|the system was asked' "$OUT/$1.log" | head -20 >> "$summary"
    return $code
}

result=0
if run base && grep -q "^test $name ... ok" "$OUT/base.log"; then
    echo "- base: passed as required" >> "$summary"
else
    echo "- base: NOT PASSED" >> "$summary"
    result=1
fi

cp "$file" "$OUT/constellation.orig"
sed -i '/for pipeline_id in left {/,+2s/self\.release_screen_wake_lock(pipeline_id);/let _ = pipeline_id;/' "$file"
if cmp -s "$file" "$OUT/constellation.orig"; then
    echo "- release: NOT APPLIED" >> "$summary"
    result=1
elif run release; then
    echo "- release: SURVIVED" >> "$summary"
    result=1
elif grep -q 'the system was asked "acquire", not "acquire release"' "$OUT/release.log"; then
    echo "- release: failed as required, by the test's own assertion" >> "$summary"
else
    echo "- release: FAILED FOR ANOTHER REASON" >> "$summary"
    result=1
fi
rm "$OUT/constellation.orig"
cat "$summary"
exit $result
