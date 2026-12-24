#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The whole of the web platform tests in one process, in several, and in several with the lockdown, twice
# each (issue #942), with a release build. From the root of a full checkout on Linux:
#
#     OUT=DIR bash docs/measurements/process-split/wpt.sh
#
# The slices, the script that runs one, and the way of counting are those of
# docs/design/process-split/wpt-multiprocess. A slice that is there already is not run again, so the
# script can be started again after it was ended.

set -o nounset
set -o pipefail

tools=docs/design/process-split/wpt-multiprocess
mkdir -p "${OUT:?}/bin"
if [[ ! -x "${OUT}/bin/servoshell" ]]; then
    ./mach build --release --media-stack dummy --locked || exit 1
    cp target/release/servoshell "${OUT}/bin/"
fi

status=0
for round in 1 2; do
    for mode in one split lockdown; do
        case "${mode}" in
            one) flags="" ;;
            split) flags="--binary-arg=--multiprocess" ;;
            lockdown) flags="--binary-arg=--multiprocess --binary-arg=--sandbox" ;;
        esac
        while read -r slice directories; do
            [[ -z "${slice}" || "${slice}" == \#* ]] && continue
            name=${mode}-${round}-${slice}
            [[ -s "${OUT}/logs/${name}.log.xz" ]] && continue
            # shellcheck disable=SC2086
            SLICE_TIMEOUT=3600 bash "${tools}/run_slice.sh" "${name}" "${flags}" ${directories} < /dev/null || status=1
        done < "${tools}/slices.txt"
        python3 "${tools}/wpt_digest.py" "${OUT}/logs/${mode}-${round}-"*.log.xz | xz -9 > "${OUT}/${mode}-${round}.digest.xz"
        echo "wpt: ${mode} ${round} done"
    done
done
exit "${status}"
