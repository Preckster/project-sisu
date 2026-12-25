#!/bin/bash
# Copyright (c) Preck.Dev
#
# Issue #728: the unit and engine tests as they are, with each rule taken out, and the engine
# tests 20 times. With DRY=1 it only says whether each change applies.
set -u
results=${JOB_RESULTS:-/nonexistent}
summary=$results/summary.md

engine='test(test_messages_for_a_port_on_its_way) | test(test_a_port_that_another_site_keeps_on_its_way) | test(test_a_port_that_another_site_takes_and_later)'
kept='test(test_a_port_that_another_site_keeps_on_its_way) | test(test_a_port_that_another_site_takes_and_later)'

units() {
    ./mach test-unit -p servo-constellation -p servo -- -E "$1"
}

run() {
    local name=$1 code=0
    units "$2" > "$results/$name.log" 2>&1 || code=$?
    echo "## $name: exit $code" >> "$summary"
    echo '```' >> "$summary"
    grep -E "^ +(FAIL|PASS|TIMEOUT|SLOW) |^error(\[|:)|panicked at|left:|right:|Summary" \
        "$results/$name.log" | cut -c1-200 | head -40 >> "$summary"
    echo '```' >> "$summary"
    return "$code"
}

mutant() {
    local name=$1 file=$2 change=$3 tests=$4
    sed -i "$change" "$file"
    if git diff --quiet -- "$file"; then
        echo "## $name: the change did not apply" | tee -a "$summary"
    elif [ -z "${DRY:-}" ]; then
        run "$name" "$tests"
    else
        echo "$name applies: $(git diff --numstat -- "$file")"
    fi
    git checkout -q -- "$file"
}

if [ -z "${DRY:-}" ]; then
    run as-it-is "test(port_backlog) | test(orphaned_ports) | $engine" || exit 1
fi

constellation=components/constellation/constellation.rs
mutant early-return-put-back $constellation \
    '/\/\/ Sent on again by one that was still/,/TransferState::CompletionRequested(\.\.) => {},/c\                _ => return,' \
    "$kept"
mutant lookup-put-back $constellation \
    's/let keeper = self\.port_keeper(port_id);/let keeper = self.message_ports.get(\&port_id).and_then(|info| info.sent_off_by).and_then(|id| self.event_loops().iter().find(|e| e.id() == id).and_then(|e| e.process_record().cloned())).map(PortSender::Process);/' \
    "$kept"
mutant keeper-not-used $constellation 's/\.map(PortSender::Process);$/.and_then(|_| None::<PortSender>);/' "$kept"

backlog=components/constellation/port_backlog.rs
mutant counted-against-poster $backlog 's/keeper\.unwrap_or(self)/{ let _ = keeper; self }/' 'test(port_backlog)'
mutant all-in-one-message $backlog 's/MOST_SHARED_IN_ONE_MESSAGE: usize = 32;/MOST_SHARED_IN_ONE_MESSAGE: usize = 1_000_000;/' "test(port_backlog) | $engine"
mutant put-back-not-counted $backlog 's/\.filter(|task| self\.count(task, sender))/.filter(|_| true)/' 'test(port_backlog)'
mutant ports-not-weighed components/shared/constellation/structured_data/mod.rs 's/task\.data\.for_each_shared_memory(visit);/let _ = task;/' 'test(port_backlog)'
mutant data-not-noted components/shared/constellation/lib.rs '/serialize_with = "serialize_port_data"/d' 'test(port_backlog) | test(test_messages_for_a_port_on_its_way)'

orphans=components/constellation/orphaned_ports.rs
mutant ended-owner-kept $orphans '/fn owner_ended/,/^    }/s/self\.give_up_later(port, now);/let _ = port;/' 'test(orphaned_ports)'
mutant unknown-owner-kept $orphans 's/owner\.is_none_or(/owner.is_some_and(/' 'test(orphaned_ports)'
mutant shipped-after-end-kept $orphans 's/self\.ended\.insert(owner);/let _ = owner;/' 'test(orphaned_ports)'
mutant arrived-ended $orphans 's/if waiting(port) {/if waiting(port) || true {/' 'test(orphaned_ports)'
mutant old-sending-counts $orphans 's/self\.due\.remove(&port);$/let _ = 0;/;s/if self\.due\.get(&port) != Some(&due) {/if false {/' 'test(orphaned_ports)'

[ -n "${DRY:-}" ] && exit 0
i=0
failed=0
while [ $i -lt 20 ]; do
    i=$((i + 1))
    units "$engine" > "$results/repeat.log" 2>&1 || {
        failed=$((failed + 1))
        cp "$results/repeat.log" "$results/repeat-$i.log"
    }
done
echo "## repeats: $failed of 20 failed" >> "$summary"
