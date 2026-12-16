#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Does `./mach test-wpt --multiprocess` start content processes? On the machine that builds, from the
# root of the checkout, with ${OUT} and the binary in ${OUT}/bin/servoshell as for run_slice.sh:
#
#     bash docs/design/process-split/wpt-multiprocess/investigate.sh
#
# It runs the same small slice three times, with no flag, with `--multiprocess` and with
# `--binary-arg=--multiprocess`. For each it prints the command line of the first servoshell that the
# runner started (taken from `ps` as soon as it exists) and the figures that run_slice.sh prints.

set -o errexit
set -o nounset
set -o pipefail

here=$(dirname "${0}")
for variant in "plain:" "mach-flag:--multiprocess" "binary-arg:--binary-arg=--multiprocess"; do
    name=investigate-${variant%%:*}
    flags=${variant#*:}
    (
        # The runner starts servoshell with --webdriver after it has updated the test manifests.
        pid=""
        for _ in $(seq 1 180); do
            pid=$(pgrep -f -- '[b]in/servoshell --webdriver' | head -1 || true)
            [[ -n "${pid}" ]] && break
            sleep 1
        done
        line=$(ps -o args= -p "${pid}" | tr ' ' '\n' |
            grep -v '^--pref=\|^--certificate\|^--ignore\|^--enable\|^--hard-fail\|^--temporary\|^--window\|^about:' |
            tr '\n' ' ' || true)
        sleep 10
        {
            echo "-- ${name}: the command line of the first servoshell the runner started:"
            echo "${line}"
            echo "-- ${name}: processes with --content-process ten seconds later: $(pgrep -fc -- "^${OUT}/bin/servoshell .*[-]-content-process" || true)"
        } > "${OUT}/${name}.ps"
    ) &
    bash "${here}/run_slice.sh" "${name}" "${flags}" cookies webstorage
    wait
    cat "${OUT}/${name}.ps"
done
