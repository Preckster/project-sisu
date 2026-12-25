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
    timeout 2400 ./mach test-unit -p servo -- -E 'binary(multiprocess) & (test(redirect) | test(traversal))' >"$OUT/$1.log" 2>&1
    echo "exit $?"
    grep -E '^\s*(PASS|FAIL|TIMEOUT|SIGSEGV|Summary)|panicked|deadline|^error' "$OUT/$1.log" | head -60
}
mutant() {
    cp "$OUT/fixed.rs" $f
    sed -i "$2" $f
    if cmp -s "$OUT/fixed.rs" $f; then
        echo "=== $1 DID NOT APPLY"
    else
        run "$1"
    fi
}
cp $f "$OUT/fixed.rs"
run fixed
mutant mutant-redirect-only-dropped 's/return self.give_up_redirected_page(webview_id, browsing_context_id, pipeline_id);/return;/'
mutant mutant-replaced-question-ignored 's/_replaced.and_then(|asked| asked.redirected)/_replaced.and_then(|asked| asked.redirected).filter(|_| false)/'
mutant mutant-traversal-not-ended '/fn give_up_redirected_page/,/handle_abort_load_url_msg/s/self.end_replaced_traversal(webview_id, browsing_context_id);$/Vec::new();/'
cp "$OUT/fixed.rs" $f
