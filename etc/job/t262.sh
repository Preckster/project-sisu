#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Test262 of the Boa fork at three commits, compared by name (issue 561).
set -u
top=${RUNNER_TEMP:-/tmp}/t262
res=$JOB_RESULTS
mkdir -p "$top"
export RUSTUP_TOOLCHAIN=1.99.1
unset RUSTFLAGS
F=annex-b,boa_engine/float16,boa_engine/xsum,boa_engine/intl_bundled
OLD=d0f80c72abc618dcfc3642f81ed86d9684e86421
PIN=6ae16017f301c89a2b1af3bdf0db967c02b91f0c
NEW=be74f4bbe8df985fb92efa3727a4dca9ec39ef37
git clone -q https://github.com/Preckster/boa "$top/src" || exit 1
cd "$top/src" || exit 1
status=0
for pair in old:$OLD pin:$PIN new:$NEW; do
    t=${pair%:*}
    git checkout -q "${pair#*:}" || exit 1
    echo "$t $(git rev-parse HEAD) tree $(git rev-parse 'HEAD^{tree}')"
    CARGO_TARGET_DIR=$top/target cargo build -q --release -p boa_tester --no-default-features --features $F || exit 1
    cp "$top/target/release/boa_tester" "$top/tester-$t"
    "$top/tester-$t" run -v -o "$top/res-$t" > "$top/t262-$t.log" 2>&1 || { echo "tester $t: status $?"; status=1; }
    grep -E "Total tests|Passed tests|Ignored tests|Failed tests|Panics" "$top/t262-$t.log" | tail -5
    cp "$(find "$top/res-$t" -name latest.json | head -1)" "$res/latest-$t.json" || status=1
done
for pair in old:pin pin:new; do
    a=${pair%:*}
    b=${pair#*:}
    echo "== compare $a -> $b"
    "$top/tester-new" compare "$res/latest-$a.json" "$res/latest-$b.json" | tee "$res/compare-$a-$b.txt"
done
echo "END status $status"
exit $status
