#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The window, popup and fullscreen tests, repeated, with two builds and in both modes, from the root of
# the checkout:
#
#     bash docs/design/process-split/wpt-multiprocess/window-remeasure/window_passes.sh FIRST LAST
#
# It needs ${OUT} (a directory for the results) with the two builds, `${OUT}/bin-a/servoshell` (without
# #107) and `${OUT}/bin-b/servoshell` (with it). For each number FIRST..LAST it runs the 228 tests (the
# paths in `win-args.txt`) once with each of: a in one process, b in one process, a in several, b in
# several, with `run_slice.sh` (which writes `${OUT}/logs/win-VARIANT-MODE-N.*`). A pass that has a
# status file is not made again, so a stopped run can be started again with the same numbers.

set -o errexit
set -o nounset
set -o pipefail

export OUT=${OUT:?OUT is the directory for the results}
first=${1:?the first pass} last=${2:?the last pass}
here=$(dirname "${0}")
mapfile -t args < "${here}/win-args.txt"

for n in $(seq "${first}" "${last}"); do
    for mode in single multi; do
        for variant in a b; do
            name="win-${variant}-${mode}-${n}"
            [[ -f "${OUT}/logs/${name}.status" ]] && continue
            mkdir -p "${OUT}/bin"
            # a hard link, so that the path that run_slice.sh looks for is the build of this variant
            ln -f "${OUT}/bin-${variant}/servoshell" "${OUT}/bin/servoshell"
            flags=''
            [[ ${mode} == multi ]] && flags='--binary-arg=--multiprocess'
            SLICE_TIMEOUT=1500 bash "${here}/../run_slice.sh" "${name}" "${flags}" "${args[@]}"
        done
    done
done
