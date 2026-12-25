#!/bin/sh
# Copyright (c) Preck.Dev
# #1603: the mutant of the request list: the counting test must fail with it.
cd "$(dirname "$0")/../.." || exit 1
OUT=${JOB_RESULTS:-$OUT}
BASE=350aebb5a2
FILES="components/script/dom/indexeddb/idbtransaction.rs components/script/dom/indexeddb/idbrequest.rs"
git cat-file -e "$BASE^{commit}" 2>/dev/null || git fetch -q --depth 1 origin 350aebb5a2a750b5b7f0fa75cfee2bdfbb484ca0
git checkout -q 350aebb5a2a750b5b7f0fa75cfee2bdfbb484ca0 -- $FILES || exit 1
cargo test --locked -p servo --test multiprocess test_indexeddb_read_values_are_let_go > "$OUT/mutant.log" 2>&1
code=$?
echo "mutant-list-kept: $code (must not be 0)" > "$OUT/summary.md"
grep -E -A3 'panicked|blobs kept' "$OUT/mutant.log" >> "$OUT/summary.md"
test "$code" != 0 && grep -q 'blobs kept' "$OUT/mutant.log"
