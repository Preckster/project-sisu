#!/bin/sh
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# The new tests, then each rule taken out in turn. Temporary; not committed.
set -u
OUT="${JOB_RESULTS:-${OUT:-}}"
f=components/constellation/constellation.rs
run() {
    echo "=== $1"
    timeout 2400 ./mach test-unit -p servo -- -E 'binary(multiprocess) & (test(redirect) | test(traversal))' --no-fail-fast 2>&1 |
        grep -E '^\s*(PASS|FAIL|TIMEOUT|SIGSEGV|Summary|error)|panicked|deadline|^error' | head -60
}
cp $f "$OUT/fixed.rs"
run fixed
sed -i 's/return self.give_up_redirected_page(webview_id, browsing_context_id, pipeline_id);/return;/' $f
run mutant-redirect-only-dropped
cp "$OUT/fixed.rs" $f
sed -i '/self.give_up_redirected_page(webview_id, browsing_context_id, redirected_id);/s/.*/let _ = redirected_id;/' $f
run mutant-replaced-question-ignored
cp "$OUT/fixed.rs" $f
sed -i '/fn give_up_redirected_page/,/handle_abort_load_url_msg/s/self.end_replaced_traversal(webview_id, browsing_context_id);$/Vec::new();/' $f
run mutant-traversal-not-ended
cp "$OUT/fixed.rs" $f
