#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# The mutants of issue #511 (F31, F37): each takes one fix out of the code, and the test that
# is named for it must then fail. Run from the root of the checkout, in a copy that may be
# changed (it puts each file back). Prints one line for each mutant: CAUGHT or MISSED.
#
#   bash preck/broker/test-support/mutants-511.sh

set -o errexit
set -o nounset
set -o pipefail

missed=0

# mutant NAME FILE SED-EXPRESSION TEST-COMMAND...
mutant() {
    local name="${1}"
    local file="${2}"
    local expression="${3}"
    shift 3
    cp "${file}" "${file}.orig"
    sed -i "${expression}" "${file}"
    if cmp -s "${file}" "${file}.orig"; then
        echo "MISSED ${name}: the change did not apply"
        missed=1
    elif "$@" >"mutant.log" 2>&1; then
        echo "MISSED ${name}: the tests passed without the fix"
        missed=1
    elif grep -q 'could not compile' mutant.log; then
        echo "MISSED ${name}: the mutant does not compile"
        tail -20 mutant.log
        missed=1
    else
        echo "CAUGHT ${name}"
    fi
    mv "${file}.orig" "${file}"
}

answers=(cargo test -p preck-broker --test answers)

mutant "the gate reads outside the process's scope" \
    preck/broker/src/gate.rs \
    's/let _scope = record.answers().reading();/let _scope = ();/' \
    "${answers[@]}" check_f31_a_process_that_never_reads

mutant "no bound on the senders that are answered into" \
    preck/broker/src/answers.rs \
    's/>= self.channels_bound/>= usize::MAX/' \
    "${answers[@]}" check_f31_a_process_may_have_only_so_many_senders

mutant "the queue of unsent answers has no bound" \
    preck/broker/src/answers.rs \
    's/bounded(bounds.unsent)/crossbeam_channel::unbounded()/' \
    "${answers[@]}" check_f31_a_process_that_never_reads

mutant "the body stream of a request is used as written" \
    preck/broker/src/resource.rs \
    's/replace_body_stream(record, &message)/Ok::<(), String>(())/' \
    "${answers[@]}" check_f31_the_body_stream

mutant "the embedder's callback reads outside the process's scope" \
    components/shared/base/generic_channel/callback.rs \
    's/let _scope = crate::generic_channel::read_answers_through(&scope);/let _scope = ();/' \
    "${answers[@]}" check_f31_a_process_that_does_not_read_does_not_stop_the_embedder

mutant "the sender of GenerateFontKeys is passed on as the process wrote it" \
    preck/broker/src/paint.rs \
    's/match reply.proxied(&scope) {/match Ok::<_, String>(reply) {/' \
    "${answers[@]}" check_f31_a_process_that_does_not_read_font_keys

mutant "a child is not given a limit of descriptors" \
    preck/process/src/lifetime.rs \
    's/crate::descriptors::limit_for_children()/None::<u64>/' \
    cargo test -p preck-process --test descriptors

exit "${missed}"
