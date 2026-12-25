#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue #1476: the headless smoke test of a build on Boa on aarch64, with 48-bit pointers in a value.
# Part 1 is a release build. Part 2 is a debug build, and then the new test against the old limits.
set -uo pipefail

out="$JOB_RESULTS"
export RUST_BACKTRACE=1

say() {
    echo "$*" | tee -a "$out/summary.md"
}

# run NAME COMMAND...: run it, say how it ended, keep and print the end of what it wrote.
run() {
    local name=$1 started=$SECONDS status
    shift
    timeout 1500 "$@" >"$out/$name.full.log" 2>&1
    status=$?
    say "- $name: status $status after $((SECONDS - started)) s"
    grep -E '^(PASS|FAIL)|test result|pointer does not fit|panicked|assertion|fits in' "$out/$name.full.log" |
        head -n 80 | cut -c1-300 | tee -a "$out/summary.md"
    tail -c 200000 "$out/$name.full.log" >"$out/$name.log"
    rm "$out/$name.full.log"
}

if [[ $JOB_PART == 1 ]]; then
    profile=release
    flag=--release
    # Fat LTO took the whole memory of this machine and the runner was shut down.
    export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
else
    profile=debug
    flag=--dev
fi

say "# $(uname -m), $(nproc) processors, $profile, user addresses of the shell: $(grep -m1 '\[stack\]' /proc/self/maps | cut -d- -f1)"

started=$SECONDS
if ! { ./mach build "$flag" --features boa --locked &&
    ./mach build "$flag" --locked -p preck-headless --features engine-makes-no-machine-code; } >"$out/build.log" 2>&1; then
    say "- build failed"
    tail -n 40 "$out/build.log"
    exit 1
fi
tail -n 30 "$out/build.log" >"$out/build.tail.log"
rm "$out/build.log"
say "- $profile build: $((SECONDS - started)) s"

headless="target/$profile/preck-headless"
run smoke-default "$headless" smoke
run smoke-sandbox "$headless" smoke --sandbox
run smoke-single-process "$headless" smoke --single-process

if [[ $profile == debug ]]; then
    run unit-tests cargo test --locked -p preck-js --no-default-features --features boa --lib

    # The new test must fail with either of the old limits.
    jsval=preck/js/src/boa/jsval.rs
    values=preck/js/src/boa/script/values.rs
    sed -i 's/^const TAG_SHIFT: u32 = 48;/const TAG_SHIFT: u32 = 47;/; s/^const TAG_MAX_DOUBLE: u64 = 0xFFF8;/const TAG_MAX_DOUBLE: u64 = 0x1FFF0;/' "$jsval"
    git diff --stat
    run mutant-value-47-bits cargo test --locked -p preck-js --no-default-features --features boa --lib a_pointer_of_48_bits
    git checkout "$jsval"
    sed -i 's/bits >> 48 == 0, "a private pointer/bits >> 47 == 0, "a private pointer/' "$values"
    git diff --stat
    run mutant-private-47-bits cargo test --locked -p preck-js --no-default-features --features boa --lib a_pointer_of_48_bits
    git checkout "$values"
fi
