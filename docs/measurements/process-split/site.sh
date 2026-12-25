#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds servoshell as job.sh does and visits site 35 ten times in each mode (issue #942), on Linux and
# Windows: on Windows one of its two visits with the lockdown brought a page without text.

set -o errexit
set -o nounset
set -o pipefail

here=docs/measurements/process-split
results=${JOB_RESULTS:-${OUT:?}/site}
mkdir -p "${results}"

if [[ "${JOB_SYSTEM:-linux}" == windows ]]; then
    python=python
    rm -f target/release/servoshell.exe
    powershell -NoProfile -Command ".\\mach build --release --media-stack dummy --locked; exit \${LASTEXITCODE}" || exit 1
else
    python=python3
    rm -f target/release/servoshell
    ./mach build --release --media-stack dummy --locked || exit 1
fi
echo "commit: $(git rev-parse HEAD)" > "${results}/environment.txt"
"${python}" "${here}/measure.py" "${results}" sites --sites 35 --rounds 10
"${python}" "${here}/tables.py" "${results}" > "${results}/summary.md"
