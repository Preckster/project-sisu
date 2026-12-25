#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Mutants of issue #1061 with #713: each takes one rule out, and a test has to fail.

set -u
summary="$JOB_RESULTS/summary.md"
{
    echo "| Run | Test |"
    echo "| --- | --- |"
} >"$summary"

tests() {
    cargo test --locked -p preck-broker --test late --test answers --test identifiers \
        --test descriptor_budget && cargo test --locked -p preck-broker --lib budget
}

result() {
    local log="$JOB_RESULTS/$1.log"
    if tests >"$log" 2>&1; then
        echo passed
    elif grep -q "could not compile" "$log"; then
        echo "did not build"
    else
        echo failed
    fi
}

echo "| unchanged | $(result unchanged) |" >>"$summary"

# mutant NAME FILE OLD NEW: the edit must match once, or the run does not count.
mutant() {
    if ! OLD="$3" NEW="$4" python3 - "$2" <<'PY'
import os, sys
path = sys.argv[1]
text = open(path).read()
assert text.count(os.environ["OLD"]) == 1, "no single match"
open(path, "w").write(text.replace(os.environ["OLD"], os.environ["NEW"]))
PY
    then
        echo "| $1 | not applied |" >>"$summary"
        return
    fi
    git diff --stat -- "$2"
    echo "| $1 | $(result "$1") |" >>"$summary"
    git checkout -q -- "$2"
}

resource=preck/broker/src/resource.rs
budget=preck/broker/src/budget.rs

mutant dev-arm-back "$resource" '        Ok(()) if !may_be_passed_on(record, &message) => {' '        Ok(())
            if record.is_closed() &&
                matches!(
                    message,
                    CoreResourceMsg::Fetch(..) | CoreResourceMsg::FetchRedirect(..)
                ) =>
        {
            None
        },
        Ok(()) if !may_be_passed_on(record, &message) => {'
mutant late-not-cancelled "$resource" 'record.cancel_late(&network, id);
            record.note_passed' 'let _ = id;
            record.note_passed'
mutant closing-not-cancelled "$resource" 'record_after.cancel_late(&network, id);' 'let _ = id;'
mutant leave-only-over-0 "$budget" '        left.entry(site.clone())
            .or_default()
            .push(Arc::downgrade(own));' '        if own.load(Ordering::Relaxed) > 0 {
            left.entry(site.clone())
                .or_default()
                .push(Arc::downgrade(own));
        }'
mutant prefetch-passed "$resource" '(answered_into_a_callback &&' '((true || answered_into_a_callback) &&'
mutant late-not-paid "$resource" 'let _held = &descriptors;
        }) else {' '}) else {'

cat "$summary"
