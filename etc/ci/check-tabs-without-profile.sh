#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The tabs come back without --profile (issue #1126, docs/checks.md). The account's folder,
# ${XDG_DATA_HOME}/web-browser, holds what the page test of the tabs left, with "the tabs from
# last time" on. A window is started with no argument, and a second start hands it one more
# address: the tabs that are written then must be those of last time and that one.
#
# Usage, in a display: check-tabs-without-profile.sh <preck-shell>

set -o errexit
set -o nounset
set -o pipefail

program="$1"
folder="${XDG_DATA_HOME}/web-browser"
tabs="${folder}/last-tabs.txt"

before="$(grep --count . "${tabs}")"
if [[ "${before}" -lt 3 ]]; then
    echo "expected the three tabs of the page test in ${tabs}, found ${before}"
    exit 1
fi
address="$(head --lines=1 "${tabs}")"

"${program}" &
window="$!"
trap 'kill "${window}" 2>/dev/null || true' EXIT

# The window has the folder once its lock is taken. Until it looks for second starts, one gives
# up after ten seconds, and without a display it then ends with an error: it is tried again.
for _ in $(seq 100); do
    if ! flock --nonblock "${folder}/lock" true; then
        break
    fi
    sleep 0.2
done
handed=false
for _ in $(seq 6); do
    if env --unset=DISPLAY --unset=WAYLAND_DISPLAY timeout 60 "${program}" "${address}"; then
        handed=true
        break
    fi
done
if [[ "${handed}" != true ]]; then
    echo "the window did not take the address of a second start"
    exit 1
fi

expected="$((before + 1))"
found=0
for _ in $(seq 300); do
    found="$(grep --count . "${tabs}" || true)"
    if [[ "${found}" -eq "${expected}" ]]; then
        echo "the ${before} tabs of last time came back without --profile"
        exit 0
    fi
    sleep 0.2
done
echo "expected ${expected} tabs to be written, found ${found}:"
cat "${tabs}"
exit 1
