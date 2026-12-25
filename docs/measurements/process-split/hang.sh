#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds servoshell as job.sh does and runs hang.py on site 22 (issue #942; Linux only).

set -o errexit
set -o nounset
set -o pipefail

results=${JOB_RESULTS:-${OUT:?}/hang}
mkdir -p "${results}"
command -v gdb || sudo -n apt-get install -y gdb || exit 1

rm -f target/release/servoshell
./mach build --release --media-stack dummy --locked || exit 1
python3 docs/measurements/process-split/hang.py "${results}" 22 15
