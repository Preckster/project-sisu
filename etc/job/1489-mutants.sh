#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# #1489: the mutants, a share of them in each part.
# Built alone, the constellation brings in a crate with dead code in it, so warnings are errors
# for the broker only.
export RUSTFLAGS="-D warnings"
python3 etc/job/mutants-1489.py "env -u RUSTFLAGS cargo test --locked -p servo-constellation --features multiprocess --lib the_record_of_a_process" 2>&1 | tee "$JOB_RESULTS/mutants.log"
code=${PIPESTATUS[0]}
grep -E '^MUTANT|FAILED' "$JOB_RESULTS/mutants.log" > "$JOB_RESULTS/summary.md"
exit "$code"
