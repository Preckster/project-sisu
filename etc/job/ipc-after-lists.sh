#!/bin/sh
# Copyright (c) Preck.Dev
# The tests of a branch of our ipc-channel fork, and the new test without its fix (issue 1711).
set -u
commit=e6aeba4dfcf186796f8bbb2d1362fc1c219ba340
fork="$(mktemp -d)/ipc-channel"
git clone --quiet https://github.com/Preckster/ipc-channel "$fork" || exit 1
cd "$fork" || exit 1
git checkout --quiet "$commit" || exit 1

cargo test --locked || exit 1
cargo test --locked --features force-inprocess || exit 1

failed=0
for _ in $(seq 30); do cargo test --locked --lib after_the_lists >/dev/null 2>&1 || failed=$((failed + 1)); done
echo "new test, 30 repeats: $failed failed"

sed -i 's/let _ = self.0.try_with(RefCell::take);/drop(self.0.take());/' src/ipc.rs
git diff --stat
if cargo test --locked --lib after_the_lists; then
    echo "mutant: the test passed without the fix"
    exit 1
fi
echo "mutant: the test failed without the fix, as it should"
[ "$failed" -eq 0 ]
