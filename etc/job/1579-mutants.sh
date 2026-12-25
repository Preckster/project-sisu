#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The tests of the limits for the translation of shaders (#1579), and each rule taken out once.
R=$JOB_RESULTS
mkdir -p "$R"
say() { echo "== $*" | tee -a "$R/summary.md"; }
unit() { ./mach test-unit -p servo-webgl >"$R/$1-unit.log" 2>&1; say "$1 unit exit $?"; }
page() { ./mach test-unit -p servo -- --test webgl >"$R/$1-page.log" 2>&1; say "$1 page exit $?"; }
fails() { grep -hE '^ +(FAIL|TIMEOUT|SIG)|^error' "$R/$1"-*.log | sort -u | tee -a "$R/summary.md"; }

unit as-is
page as-is
fails as-is
grep -hE '(PASS|FAIL).*(too_long|long_ordinary|thread_waits|larger_uniform|size_of_a_variable)' "$R"/as-is-*.log | tee -a "$R/summary.md"
./mach test-unit -p servo-webgl -- --no-capture check_34_a_long >"$R/time.log" 2>&1
grep -hE 'bytes: ' "$R/time.log" | tee -a "$R/summary.md"

T=components/shared/canvas/shader_translation.rs
C=components/shared/canvas/thread_time.rs
L=components/webgl/webgl_limits.rs
S=components/script/dom/webgl/webglshader.rs
mutant() { # name, file, sed expression, tests...
    local name=$1 file=$2 change=$3
    shift 3
    cp "$file" "$R/kept"
    sed -i "$change" "$file"
    if cmp -s "$file" "$R/kept"; then say "$name NOT CHANGED"; return; fi
    for kind; do $kind "$name"; done
    fails "$name"
    cp "$R/kept" "$file"
}
mutant gate-passes $T 's/ && took > longest/ \&\& took > Duration::MAX/' unit
mutant refused-but-sent $T 's/command: None,/command: Some(WebGLCommand::CompileShader(shader, source, extensions)),/' unit
mutant limit-too-low $T 's/Duration::from_secs(1)/Duration::from_millis(2)/' unit
mutant no-largest-variable $T '/MaxVariableSizeInBytes: LARGEST_VARIABLE/d' unit
mutant wall-clock $C 's/CLOCK_THREAD_CPUTIME_ID/CLOCK_MONOTONIC/' unit
mutant no-clamp $L 's/offered.min(LARGEST_VARIABLE as u64)/offered.min(LARGEST_VARIABLE as u64 * 4096)/' unit
mutant script-has-no-limit $S 's/^\( *\)LONGEST_TRANSLATION,$/\1LONGEST_TRANSLATION * 1000,/' page
rm -f "$R/kept"
say end
