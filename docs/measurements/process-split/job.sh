#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The measurements of issue #942 as a job started by hand (docs/checks.md, "Jobs by hand"), on Linux and
# Windows: builds servoshell in release mode, as a published build is (no GStreamer), and runs measure.py.
# With two parts, the first takes the pages of the script itself and the second the target sites.

set -o errexit
set -o nounset
set -o pipefail

here=docs/measurements/process-split
results=${JOB_RESULTS:-${OUT:?}}
python=python3
if [[ "${JOB_SYSTEM:-linux}" == windows ]]; then
    python=python
fi

{
    echo "commit: $(git rev-parse HEAD)"
    echo "system: $(uname -sr), $(nproc) processors"
} > "${results}/environment.txt"

if [[ "${JOB_SYSTEM:-linux}" == windows ]]; then
    powershell -NoProfile -Command ".\\mach build --release --media-stack dummy --locked; exit \${LASTEXITCODE}" || exit 1
else
    ./mach build --release --media-stack dummy --locked || exit 1
fi

case "${JOB_PARTS:-1}-${JOB_PART:-1}" in
    2-1) parts=(time input memory) ;;
    2-2) parts=(tabs sites) ;;
    *) parts=(time input memory tabs sites) ;;
esac

# A short try first: if the script itself is at fault, the job ends here and not after hours. A site that
# cannot be reached is no fault of the script, so only one of the three has to answer. The first page comes
# first (`time`), and nothing else is tried if that fails.
for part in time memory input; do
    "${python}" "${here}/measure.py" "${results}/try" "${part}" --rounds 1 --modes split || exit 1
    if [[ "${part}" != input ]] && grep -h '"failed"' "${results}/try/${part}.jsonl"; then
        echo "job: the short try failed (the lines above)"
        exit 1
    fi
done
if ! grep -q '"action_ms"' "${results}/try/input.jsonl"; then
    echo "job: no site could be scrolled in the short try"
    exit 1
fi

status=0
for part in "${parts[@]}"; do
    "${python}" "${here}/measure.py" "${results}" "${part}" || status=1
done
exit "${status}"
