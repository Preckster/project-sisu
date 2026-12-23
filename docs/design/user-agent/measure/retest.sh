#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Loads the sites with a difference again, four sites at a time, all five modes of
# the first measurement or those that the variable MODES names.
#
# Usage: retest.sh OUT_DIR SITES_CSV POSITION...
#
# The positions are those that `summary.py OUT --positions` prints. The results go
# to OUT_DIR/results-NNN-NNN.jsonl, one file per site; give OUT_DIR to
# `summary.py FIRST_OUT --also OUT_DIR` and a difference counts only if it shows in
# both runs (docs/design/user-agent.md, section 3.1). PRECK_HEADLESS and SERVOSHELL
# name the programs, as for run_sites.py.

set -o errexit
set -o nounset
set -o pipefail

out="${1}"
sites="${2}"
shift 2

here="$(cd "$(dirname "${0}")" && pwd)"
mkdir -p "${out}"
printf '%s\n' "$@" | xargs -P 4 -I{} python3 "${here}/run_sites.py" "${out}" "${sites}" {} {} \
    --jobs 1 --modes "${MODES:-firefox,firefox2,compat,mozilla,bare}"
