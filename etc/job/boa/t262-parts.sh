#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Part 1: text-search alone. Part 2: the three topics. Test262 against the same base (issue 561). Not for merging.
export OUT=$JOB_RESULTS
unset RUSTFLAGS
export RUSTUP_TOOLCHAIN=1.99.1 CARGO_INCREMENTAL=0
rustup toolchain install 1.99.1 --profile minimal -c rustfmt -c clippy
base=81109a9fdb4b76fffe532b06ec6c6b8ef7badea3
search=d58368ce1f113daa7a0aecb7e4039d123e8fc663
three=b8dad7d6a3b4c6c20bcf90a89cb80ff4e387b54b
case $JOB_PART in
1)
    side=$(dirname "$PWD")/search
    git clone -q https://github.com/Preckster/boa.git "$side" && git -C "$side" checkout -q "$search" || exit 1
    (
        cd "$side" || exit 1
        cargo fmt -p boa_string --check
        echo "fmt=$?"
        cargo clippy -p boa_string --all-targets -- -D warnings 2>&1 | tail -n 20
        echo "clippy=${PIPESTATUS[0]}"
        cargo test -p boa_string 2>&1 | grep -E '^error|FAILED|^test result'
    )
    bash etc/job/boa/t262.sh "$base" "$search" ;;
2) bash etc/job/boa/t262.sh "$base" "$three" ;;
esac
