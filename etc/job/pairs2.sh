#!/bin/sh
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
# #1600, EntanglePorts/DisentanglePorts/RerouteMessagePort: tests, Clippy, mutants.
set -u
OUT="${JOB_RESULTS:?}"
S="$OUT/summary.md"
: > "$S"
broker() { cargo test --locked -p preck-broker --no-fail-fast >"$OUT/$1-broker.log" 2>&1; echo "* $1 broker: $? $(grep -E '^test .* FAILED|panicked|^error' "$OUT/$1-broker.log" | head -6 | tr '\n' ' ')" >>"$S"; }
constellation() { cargo test --locked -p servo-constellation --features multiprocess --lib port_transfer >"$OUT/$1-constellation.log" 2>&1; echo "* $1 constellation: $? $(grep -E 'test result|FAILED|^error' "$OUT/$1-constellation.log" | head -4 | tr '\n' ' ')" >>"$S"; }
engine() { ./mach test-unit -p servo -- -E 'binary(multiprocess) & test(/port_|what_a_waiting|shared_worker|posts_and_sends/)' >"$OUT/$1-engine.log" 2>&1; echo "* $1 engine: $? $(grep -E 'Summary|FAIL|got |did not end|^error' "$OUT/$1-engine.log" | head -8 | tr '\n' ' ')" >>"$S"; }

# mutant NAME FILE SED-EXPRESSION COMMAND
mutant() {
    cp "$2" "$OUT/keep"
    sed -i "$3" "$2"
    if cmp -s "$2" "$OUT/keep"; then
        echo "* mutant $1 DID NOT APPLY" >>"$S"
    else
        "$4" "mutant-$1"
    fi
    cp "$OUT/keep" "$2"
    touch "$2"
}

mutant old-object-closes components/script/dom/globalscope/messageport.rs 's/if self.detached.replace(true) {/if self.detached.replace(true) \&\& false {/' engine
mutant answer-not-counted components/constellation/port_transfer.rs 's/    record.refuse($/    record.refuse_asked(/' constellation
cat "$S"
