#!/usr/bin/env bash
# Copyright (c) Preck.Dev
# Issue #1449: the new page (with the fix, then without it) and the tests that end a content process on Boa.
set -u
export RUST_BACKTRACE=1
out="${JOB_RESULTS:-$OUT/probe}"
mkdir -p "$out"
./mach build --features boa --locked || exit 1
python3 tests/boa/window-proxy/run.py target/debug/servoshell incumbent.html > "$out/page.txt" 2>&1
echo "page with the fix: exit $?" > "$out/summary.md"
./mach test-wpt --processes 4 --binary-arg=--multiprocess --log-raw "$out/wpt.raw" \
    /compression/compression-with-detach.any.html \
    /compression/decompression-with-detach.any.html \
    /compression/compression-large-flush-output.any.html \
    /encoding/encodeInto-tail-unmodified.any.html \
    /html/browsers/sandboxing/sandbox-inherited-from-required-csp.html \
    /html/canvas/element/manual/fill-and-stroke-styles/canvas_colorsandstyles_createlineargradient_001.htm \
    /html/canvas/element/manual/draw-element-image/inline-fixed-containment.tentative.html \
    /html/canvas/element/manual/draw-element-image/inline-size-change.tentative.html \
    /html/semantics/scripting-1/the-script-element/module/dynamic-import/microtasks/basic.any.html \
    /html/semantics/scripting-1/the-template-element/template-for/template-for-complexity.html \
    /xhr/idlharness.any.html \
    /websockets/idlharness.any.html \
    /webgl/idlharness.any.html \
    /performance-timeline/idlharness.any.html \
    /service-workers/idlharness.https.any.html \
    /WebCryptoAPI/idlharness.https.any.html \
    /WebCryptoAPI/modern-algos/idlharness.https.any.html \
    /WebCryptoAPI/modern-algos/digest/kangarootwelve.https.any.html \
    /WebCryptoAPI/modern-algos/digest/turboshake.https.any.html
jq -r 'select(.action == "process_output") | .data' "$out/wpt.raw" > "$out/output.txt"
jq -r 'select(.action == "test_end") | "\(.status) \(.test)"' "$out/wpt.raw" > "$out/status.txt"
# The mutant: the running script is not asked for.
sed -i 's/or_else(running_script);/or_else(|| running_script().filter(|_| false));/' components/script/dom/bindings/settings_stack.rs
./mach build --features boa --locked || exit 1
python3 tests/boa/window-proxy/run.py target/debug/servoshell incumbent.html > "$out/page-mutant.txt" 2>&1
echo "page with the mutant: exit $?" >> "$out/summary.md"
{
    echo '```'
    cat "$out/status.txt"
    grep -a -E '\(thread .*, at |panicked|overflowed' "$out/output.txt" | sed 's/^\[content [0-9]*\] //' | sort | uniq -c | head -60
    grep -a W1449 "$out/page.txt" | tail -8
    grep -a W1449 "$out/page-mutant.txt" | tail -8
    echo '```'
} >> "$out/summary.md"
