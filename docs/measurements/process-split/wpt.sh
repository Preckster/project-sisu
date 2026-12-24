#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The web platform tests in one process, in several, and in several with the lockdown (issue #942), with a
# release build: all of them once in each mode, then those that did not end the same in the three modes a
# second time. From the root of a full checkout on Linux:
#
#     OUT=DIR bash docs/measurements/process-split/wpt.sh [SLICE...]
#
# The slices, the script that runs one, and the way of counting are those of
# docs/design/process-split/wpt-multiprocess, without the tests of sound and video: a published build has
# no media. With the names of slices only those are run, and nothing is compared. A slice that is there
# already is not run again, so the script can be started again after it was ended, and the last start,
# without names, does what is left.

set -o nounset
set -o pipefail

here=docs/measurements/process-split
tools=docs/design/process-split/wpt-multiprocess
no_media="--exclude=/webaudio --exclude=/mediasession --exclude=/speech-api"
no_media+=" --exclude=/html/semantics/embedded-content/media-elements"

mkdir -p "${OUT:?}/bin"
if [[ ! -x "${OUT}/bin/servoshell" ]]; then
    ./mach build --release --media-stack dummy --locked || exit 1
    cp target/release/servoshell "${OUT}/bin/"
fi

status=0

# run ROUND SLICE FLAGS DIRECTORY...: one slice in the three modes.
run() {
    local round=${1} slice=${2} more=${3} mode flags name
    shift 3
    for mode in one split lockdown; do
        case "${mode}" in
            one) flags="" ;;
            split) flags="--binary-arg=--multiprocess" ;;
            lockdown) flags="--binary-arg=--multiprocess --binary-arg=--sandbox" ;;
        esac
        name=${mode}-${round}-${slice}
        [[ -s "${OUT}/logs/${name}.log.xz" ]] && continue
        SLICE_TIMEOUT=5400 bash "${tools}/run_slice.sh" "${name}" "${flags} ${more}" "${@}" < /dev/null || status=1
    done
}

digest() {
    local mode
    for mode in one split lockdown; do
        python3 "${tools}/wpt_digest.py" "${OUT}/logs/${mode}-${1}-"*.log.xz > "${OUT}/${mode}-${1}.digest" || exit 1
    done
}

while read -r slice directories; do
    [[ -z "${slice}" || "${slice}" == \#* ]] && continue
    [[ ${#} -gt 0 && " ${*} " != *" ${slice} "* ]] && continue
    # shellcheck disable=SC2086
    run 1 "${slice}" "${no_media}" ${directories}
done < "${tools}/slices.txt"
[[ ${#} -gt 0 ]] && exit "${status}"
digest 1
echo "wpt: every test ran once in each mode"

python3 "${here}/wpt_differing.py" "${OUT}"/{one,split,lockdown}-1.digest > "${OUT}/differing.txt" || exit 1
if [[ -s "${OUT}/differing.txt" ]]; then
    run 2 differing "--include-file=${OUT}/differing.txt"
    digest 2
fi
xz -9 -f "${OUT}"/*.digest
echo "wpt: done"
exit "${status}"
