#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# The tests of the clock of --check-smooth (issue #1554): they pass as the code is, and each
# mutant makes one of them fail.
set -uo pipefail
export RUSTFLAGS="-D warnings"
file=preck/shell/src/app/smooth.rs
summary="$JOB_RESULTS/summary.md"
status=0

try() {
    name="$1" wanted="$2"
    ./mach test-unit -p preck-shell app::smooth >"$JOB_RESULTS/$name.log" 2>&1
    code=$?
    result=passed
    [ "$code" -ne 0 ] && result=failed
    echo "- $name: $result (wanted: $wanted)" >>"$summary"
    grep -E 'PASS|FAIL|TIMEOUT|test result|^error|panicked' "$JOB_RESULTS/$name.log" | tail -30
    [ "$result" = "$wanted" ] || status=1
    git checkout -q -- "$file"
}

mutate() {
    sed -i "$1" "$file"
    if git diff --quiet -- "$file"; then
        echo "- the mutant changed nothing: $1" >>"$summary"
        status=1
    fi
}

try as-it-is passed

# As before the mend: one flag for all clocks.
mutate 's|let pending = Arc::new(AtomicBool::new(false));|let pending = { static P: std::sync::OnceLock<Arc<AtomicBool>> = std::sync::OnceLock::new(); P.get_or_init(Default::default).clone() };|'
try one-flag-for-all-clocks failed

# A clock that has ended does not look whether it has.
mutate 's|if sender.is_closed() {|if sender.is_closed() \&\& !pending.load(Ordering::SeqCst) {|'
try an-ended-clock-goes-on failed

# A step that arrives does not let the next one through.
mutate 's|self.pending.store(false, Ordering::SeqCst);|self.pending.load(Ordering::SeqCst);|'
try nothing-arrives failed

exit "$status"
