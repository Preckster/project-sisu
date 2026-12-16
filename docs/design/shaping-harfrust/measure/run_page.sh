#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Loads one page several times with the `compare` shaping back end and keeps
# what servoshell prints (the "Cumulative timings" lines).
#
# Usage: run_page.sh OUT_DIR SERVOSHELL PRECK_HEADLESS PAGE_URL REPS
#
# Writes OUT_DIR/stdout/rep-N-compare.log, one for each load; sum them up with
# site_speed.py OUT_DIR. Each load is a new engine with an empty profile. The
# servoshell has to be built with --features harfbuzz. Run it from the root of
# a checkout, so that servoshell finds its resources (or keep them next to it).

set -o errexit
set -o nounset
set -o pipefail

out="$(mkdir -p "${1}" && cd "${1}" && pwd)"
servoshell="${2}"
headless="${3}"
url="${4}"
reps="${5}"

mkdir -p "${out}/stdout" "${out}/shots"
cat >"${out}/wrap.sh" <<EOF
#!/bin/sh
exec ${servoshell} --pref fonts_shaping_backend=compare "\${@}" >> "\${SHAPING_STDOUT}" 2>/dev/null
EOF
chmod +x "${out}/wrap.sh"

for ((n = 1; n <= reps; n++)); do
    log="${out}/stdout/rep-${n}-compare.log"
    : >"${log}"
    PRECK_SERVOSHELL="${out}/wrap.sh" SHAPING_STDOUT="${log}" \
        "${headless}" load "${url}" --screenshot "${out}/shots/rep-${n}.png" --text /dev/null \
        --window-size 1280x800 --timeout 60 >/dev/null
    echo "rep ${n}: $(grep -c 'Cumulative timings' "${log}") shaping calls"
done
