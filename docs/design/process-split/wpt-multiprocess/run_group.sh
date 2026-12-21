#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Several slices of a run, one after the other, on the machine that builds, from the root of the checkout:
#
#     bash docs/design/process-split/wpt-multiprocess/run_group.sh RUN "FLAGS" SLICE...
#
# For example `run_group.sh sb-1 "--binary-arg=--multiprocess --binary-arg=--sandbox" d10 d11 d13`. Each slice (a name
# of slices.txt) is run by run_slice.sh as `RUN-SLICE`, with the same ${OUT} and binary. The slices of a group
# share one `ws-run`, so that the shared build machine's lock is waited for once for about 40 minutes of tests
# instead of once for each slice. A slice that fails is reported and the next one still runs.

set -o errexit
set -o nounset
set -o pipefail

run=${1}
flags=${2}
shift 2

here=$(dirname "${0}")
for slice in "${@}"; do
    # shellcheck disable=SC2046
    dirs=$(grep "^${slice} " "${here}/slices.txt" | cut -d' ' -f2-)
    # shellcheck disable=SC2086
    SLICE_TIMEOUT=3600 bash "${here}/run_slice.sh" "${run}-${slice}" "${flags}" ${dirs} || echo "run_group: ${run}-${slice} failed with ${?}"
done
