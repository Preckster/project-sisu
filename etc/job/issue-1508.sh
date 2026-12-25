#!/usr/bin/env bash
# Copyright (c) Preck.Dev
# This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
# Issue #1508: the downloads page test with the second download made to be lost.
set -u
export RUSTFLAGS="-D warnings"
T=preck/shell/tests/downloads_page.rs
cp "$T" /tmp/downloads_page.rs.orig

run() { # name, expected exit (0 or 1)
    cargo test --locked -p preck-shell --test downloads_page >"$JOB_RESULTS/$1.log" 2>&1
    code=$?
    [ $code -ne 0 ] && code=1
    verdict=UNEXPECTED
    [ $code -eq "$2" ] && verdict=expected
    {
        echo "## $1: exit $code ($verdict)"
        grep -E '::warning::issue #1508|timed out|test result|^error' "$JOB_RESULTS/$1.log" | cut -c1-200
    } | tee -a "$JOB_RESULTS/summary.md"
    cp /tmp/downloads_page.rs.orig "$T"
}
lose() { sed -i "s/engine\.load(address(\"$1\"));/();/" "$T"; }

run unchanged 0
lose cancel.bin
run second-lost 0
lose cancel.bin; lose range.bin
run second-and-third-lost 0
lose cancel.bin; lose range.bin; sed -i 's/if second_lost &&$/if false \&\&/' "$T"
run mutant-no-way-out-at-third 1
git fetch -q --depth 1 origin 0280887cbfab538cc463a041af833728c7a21df5 && git show FETCH_HEAD:"$T" >"$T"
lose cancel.bin
run mutant-test-of-dev-second-lost 1
! grep -q UNEXPECTED "$JOB_RESULTS/summary.md"
