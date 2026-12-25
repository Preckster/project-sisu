#!/bin/sh
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Mutants of issue #589, third round: the proxy's question belongs to one failure.
set -u

run() { # name, file, sed expression, command...
    name=$1 file=$2 edit=$3
    shift 3
    sed -i "$edit" "$file"
    if git diff --quiet -- "$file"; then
        echo "| $name | NOT APPLIED |" >>"$JOB_RESULTS/summary.md"
        return
    fi
    log="$JOB_RESULTS/$name.log"
    if "$@" >"$log" 2>&1; then
        result="SURVIVED"
    elif grep -qE '^error\[E[0-9]+\]|could not compile' "$log"; then
        result="did not compile (read the log)"
    else
        result="failed (read the log)"
    fi
    echo "| $name | $result |" >>"$JOB_RESULTS/summary.md"
    grep -E 'FAIL \[|\.\.\. FAILED|panicked at' "$log" | head -20
    git checkout -q -- "$file"
}

page="cargo test --locked -p preck-shell --test proxy_password_page"
unit="cargo test --locked -p preck-shell --lib proxy_question"
printf '| mutant | result |\n| --- | --- |\n' >"$JOB_RESULTS/summary.md"
if $page >"$JOB_RESULTS/page-unchanged.log" 2>&1; then
    echo "| page test, unchanged | passes |" >>"$JOB_RESULTS/summary.md"
else
    echo "| page test, unchanged | FAILS |" >>"$JOB_RESULTS/summary.md"
fi
run keep-old-question preck/shell/src/page.rs \
    's/if asked.is_some() || self.of_failure.0 != document {/if asked.is_some() {/' \
    $page
run password-keeps-waiting preck/shell/src/page.rs \
    's/self\.waiting = None;//' \
    $unit
run change-keeps-question preck/shell/src/engine.rs \
    's/view\.shared\.proxy_question\.take();//' \
    $page

cat "$JOB_RESULTS/summary.md"
