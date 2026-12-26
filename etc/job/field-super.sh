#!/usr/bin/env bash
# Copyright (c) Preck.Dev
# Tests the fork's branch topic/field-super, then once more without its fix (the new test must fail).
set -u
git clone --quiet --depth 1 --branch topic/field-super https://github.com/Preckster/boa.git "${RUNNER_TEMP:-/tmp}/fork" || exit 1
cd "${RUNNER_TEMP:-/tmp}/fork" || exit 1
mkdir -p "$JOB_RESULTS"
git rev-parse HEAD
cargo test --locked -p boa_engine --lib class 2>&1 | tee "$JOB_RESULTS/test.log" | grep -E '^test |test result|^error|panicked' | tail -n 40
status=${PIPESTATUS[0]}
echo "== clippy"
cargo clippy --locked -p boa_engine --all-targets -- --deny warnings 2>&1 | tee "$JOB_RESULTS/clippy.log" | tail -n 30
clippy=${PIPESTATUS[0]}
echo "== without the fix: the new test must fail"
sed -i 's/\.set_home_object(prototype);/.set_home_object(class.clone()); drop(prototype);/' core/engine/src/vm/opcode/push/class/field.rs
git diff --stat
cargo test --locked -p boa_engine --lib reads_super_from 2>&1 | tee "$JOB_RESULTS/mutant.log" | grep -E '^test |test result|^error|panicked' | tail -n 8
echo "tests=$status clippy=$clippy"
[ "$status" = 0 ] && [ "$clippy" = 0 ]
