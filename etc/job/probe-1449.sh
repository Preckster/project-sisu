#!/usr/bin/env bash
# Copyright (c) Preck.Dev
# Issue #1449: the two new pages (with the fixes, then without each) and the tests that end a content process
# on Boa, with a longer timeout.
set -u
export RUST_BACKTRACE=1
out="${JOB_RESULTS:?}"
mkdir -p "$out/bt"
# Probe only: the hook writes the first panic of each process to a file.
sed -i "/^pub(crate) fn panic_hook(info: &PanicHookInfo) {\$/a\\
    if let Ok(mut f) = std::fs::File::options().write(true).create_new(true).open(format!(\"$(realpath "$out")/bt/{}.txt\", std::process::id())) {\\
        let _ = write!(f, \"{info}\\\\n{}\", std::backtrace::Backtrace::force_capture());\\
    }" ports/servoshell/panic_hook.rs
./mach build --features boa --locked || exit 1
python3 tests/boa/window-proxy/run.py target/debug/servoshell incumbent.html rejections.html > "$out/page.txt" 2>&1
echo "pages with the fixes: exit $?" > "$out/summary.md"
./mach test-wpt --processes 4 --timeout-multiplier 8 --binary-arg=--multiprocess --log-raw "$out/wpt.raw" \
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
# The mutants: the running script is not asked for; a rejection is filed by the promise's realm again.
sed -i 's/or_else(running_script);/or_else(|| running_script().filter(|_| false));/' components/script/dom/bindings/settings_stack.rs
sed -i 's/global\.handle()\.get()) };/promise.get()) }; let _ = global;/' components/script/boa/promise/mod.rs
./mach build --features boa --locked || exit 1
for page in incumbent rejections; do
    python3 tests/boa/window-proxy/run.py target/debug/servoshell "$page.html" > "$out/$page-mutant.txt" 2>&1
    echo "$page.html with the mutants: exit $?" >> "$out/summary.md"
done
{
    echo '```'
    cat "$out/status.txt"
    grep -a -E '\(thread .*, at |panicked|overflowed' "$out/output.txt" | sed 's/^\[content [0-9]*\] //' | sort | uniq -c | head -60
    grep -a W1449 "$out/page.txt" | tail -12
    grep -a -E 'W1449|\(thread .*, at ' "$out"/*-mutant.txt | cut -c1-300 | tail -12
    head -q -n 60 "$out"/bt/*.txt | head -200
    echo '```'
} >> "$out/summary.md"
