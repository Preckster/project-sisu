#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
# When the notice's button takes a press, and one mutant for each new rule.
mkdir -p .job
T=components/servo/tests/multiprocess/form_resubmission.rs
B=components/script/dom/html/form_controls/htmlbuttonelement.rs
C=components/constellation/constellation.rs
S=components/constellation/session_history.rs
FORM=test_a_form_is_sent_again_only_with_the_button

run() { # label, test names
    label=$1
    shift
    if ! cargo test --locked -p servo --test multiprocess --no-run > ".job/build-$label.log" 2>&1; then
        echo "=== $label: BUILD FAILED"
        grep -E -A12 '^error' ".job/build-$label.log" | head -60
        return
    fi
    for name in "$@"; do
        timeout 600 cargo test --locked -p servo --test multiprocess -- "$name" > .job/run.log 2>&1
        echo "=== $label: $name: exit $?"
        grep -E -A4 'PRESS|ASKED|panicked at|assertion|gave up' .job/run.log | head -40
    done
}

say() { # a line at each press on the button, and when the first process is asked
    sed -i 's|^\( *\)if document.resubmission_notice_takes_a_press() \&\& document.is_fully_active() {|\1eprintln!("PRESS takes={}", document.resubmission_notice_takes_a_press());\n&|' $B
    sed -i 's|^\( *\)fn handle_resend_form(&mut self, webview_id: WebViewId, pipeline_id: PipelineId) {|&\n        eprintln!("ASKED to send the form of {pipeline_id}");|' $C
}
without_the_wait() { sed -i '/The button does not take a press at once/,+1d' $T; }

cp $T .job/test.rs
say
without_the_wait
run head-without-the-wait $FORM
cp .job/test.rs $T
run head $FORM
git checkout -q -- $B $C

# The engine as it is on dev, with the same test without the wait.
ENGINE="components/constellation components/script/dom/window/history.rs components/script/navigation.rs components/shared/constellation components/url/lib.rs preck/broker/src/constellation.rs"
if git fetch -q --depth 1 origin dev && git checkout -q FETCH_HEAD -- $ENGINE; then
    say
    without_the_wait
    run dev-engine-without-the-wait $FORM
    cp .job/test.rs $T
    git checkout -q HEAD -- $ENGINE $B
else
    echo "=== dev: not fetched"
fi

mutant() { # label, file, sed expression, test names
    label=$1
    file=$2
    expression=$3
    shift 3
    cp "$file" .job/before-mutant
    sed -i "$expression" "$file"
    cmp -s "$file" .job/before-mutant && echo "=== $label: SED CHANGED NOTHING"
    run "$label" "$@"
    cp .job/before-mutant "$file"
}
mutant not-sent-again $C 's/(load_data, reloaded || sent_again)/(load_data, reloaded)/' $FORM
mutant no-address-before $S 's/if !told.can_be_rewritten_to(new_url) && said/if false \&\& said/' test_back_in_an_opened_document_in_one_process test_back_in_an_opened_document_in_several_processes
mutant history-load-is-another-page $C 's/(load_data.clone(), true)/(load_data.clone(), false)/' test_history_after_replace_in_one_process
echo "=== done"
