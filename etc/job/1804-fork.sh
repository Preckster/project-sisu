#!/usr/bin/env bash
# Copyright (c) Preck.Dev
# SPDX-License-Identifier: MPL-2.0
# Format check, Clippy and tests of one commit of the ipc-channel fork (issue #1804).
set -u
dir="$(mktemp -d)/fork"
git clone -q https://github.com/Preckster/ipc-channel "$dir" || exit 1
cd "$dir" || exit 1
git checkout -q topic/channel-ends || exit 1
git log -1 --format='testing %H %s'
status=0
cargo fmt --check > "$JOB_RESULTS/fmt.diff" 2>&1 || { echo "fmt differs"; cat "$JOB_RESULTS/fmt.diff"; status=1; }
cargo test --locked 2>&1 | tee "$JOB_RESULTS/test.log"
[ "${PIPESTATUS[0]}" = 0 ] || status=1
cargo clippy --locked --all-targets 2>&1 | tee "$JOB_RESULTS/clippy.log"
[ "${PIPESTATUS[0]}" = 0 ] || status=1
exit $status
