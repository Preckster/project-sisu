#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds servoshell as job.sh does and runs refusals.py on sites 12 and 22 (issue #942).

set -o errexit
set -o nounset
set -o pipefail

results=${JOB_RESULTS:-${OUT:?}/refusals}
mkdir -p "${results}"

rm -f target/release/servoshell
./mach build --release --media-stack dummy --locked || exit 1
python3 docs/measurements/process-split/refusals.py "${results}" 10 12 22
