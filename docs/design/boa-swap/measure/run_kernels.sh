#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Runs the six kernels of docs/design/boa-swap/probe/bench/ in servoshell,
# three times (or $RUNS times), and prints one line per kernel and run:
#
#     <label> <run> BENCH <kernel> <ms> ms checksum <checksum>
#
# Usage, from the root of a checkout:
#
#     docs/design/boa-swap/measure/run_kernels.sh <servoshell> <label> [servoshell options]
#
# For example, with SpiderMonkey's compilers off:
#
#     docs/design/boa-swap/measure/run_kernels.sh target/debug/servoshell nojit --pref js_disable_jit=true
#
# Pipe the output of all configurations into kernel_table.py.

set -o errexit
set -o nounset
set -o pipefail

binary="${1}"
label="${2}"
shift 2
page="file://${PWD}/docs/design/boa-swap/probe/bench/page.html"
picture="$(mktemp)"
trap 'rm -f "${picture}"' EXIT
for run in $(seq "${RUNS:-3}"); do
    timeout 300 "${binary}" --headless --exit "$@" --output "${picture}" "${page}" 2>/dev/null \
        | sed -n "s/.*\(BENCH .*\)/${label} ${run} \1/p"
done
