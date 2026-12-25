#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Mutants for issue #1467: each takes one rule out, and a test has to fail.
set -u
export PATH="$HOME/.cargo/bin:$PATH"
summary="$JOB_RESULTS/summary.md"

page() {
    cargo test --locked -p preck-shell --test failure_pages -- --nocapture \
        >"$JOB_RESULTS/$1.log" 2>&1
}

unit() {
    cargo test --locked -p preck-shell --lib the_page_that_asks \
        >"$JOB_RESULTS/$1.log" 2>&1
}

mutant() { # name, test, file, sed expression
    sed -i "$4" "$3"
    if git diff --quiet -- "$3"; then
        echo "- $1: NOT APPLIED" >>"$summary"
        return
    fi
    if "$2" "$1"; then
        echo "- $1: SURVIVED" >>"$summary"
    elif grep -q 'panicked at' "$JOB_RESULTS/$1.log"; then
        echo "- $1: caught: $(grep -m1 -A2 'panicked at' "$JOB_RESULTS/$1.log" | tr '\n' ' ' | cut -c1-300)" >>"$summary"
    else
        echo "- $1: failed without a panic (did it compile?)" >>"$summary"
    fi
    git checkout -q "$3"
}

if ! page unchanged || ! unit unchanged-unit; then
    echo "The unchanged code fails." >>"$summary"
    tail -n 60 "$JOB_RESULTS"/unchanged*.log
    exit 1
fi
echo "- unchanged: passes" >>"$summary"
mutant failure-read-per-document page preck/shell/src/engine.rs \
    's/failure_read: self\.shared\.failure_read\.get(),/failure_read: self.shared.failure_read_done.get().unwrap_or_default(),/'
mutant asked-not-kept unit preck/shell/src/notice.rs \
    's/self\.page\.asked = bare\.map(.*);$/let _ = bare;/'
cat "$summary"
