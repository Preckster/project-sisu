#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue 15 of milestone 4 of the Boa plan (docs/design/boa-swap/milestone-4.md, sections 3 (item 6) and 7).
# Renders the build-check page without script (build-check-no-script.html, in this folder) with a servoshell, and
# says whether the render is what the issue asks of it.
#
#   check-page.sh plain SERVOSHELL OUT.png [PAGE]   one process:  servoshell --headless --exit --output OUT.png PAGE
#   check-page.sh ban   SERVOSHELL OUT.png [PAGE]   content process under the test lockdown:
#                                            servoshell --multiprocess --sandbox --headless --exit --output OUT.png PAGE
#   check-page.sh same  A.png B.png          the two files are the same bytes
#
# PAGE is the name of a file of this folder (default: build-check-no-script.html). Since issue 540 the folder has a
# second page, build-check-slots.html, which has a <details> with content and a shadow tree with a slotted node:
# the nodes that layout reads through a slot (a Boa build once read them through a cast that is undefined behaviour).
#
# `plain` and `ban` fail when servoshell does not end with status 0 in 120 seconds, when it logs a panic (a stub of
# the Boa build that was reached panics: D3 of the milestone), when it writes no PNG, and `ban` also when no content
# process said that it was locked down with new machine code banned. servoshell's log goes to OUT.png.log and is
# printed when the check fails. The program is the SpiderMonkey build's or the Boa build's; the command is the same.
set -o errexit
set -o nounset
set -o pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
page="${here}/build-check-no-script.html"

fail() {
    echo "check-page.sh: ${*}" >&2
    exit 1
}

# A PNG file starts with these eight bytes.
is_png() {
    [[ "$(head -c 8 "${1}" | od -An -tx1 | tr -d ' \n')" == "89504e470d0a1a0a" ]]
}

render() {
    local mode="${1}" program="${2}" output="${3}"
    local options=(--headless --exit --output "${output}")
    if [[ "${mode}" == ban ]]; then
        options=(--multiprocess --sandbox "${options[@]}")
    fi
    local log="${output}.log"
    rm -f "${output}"
    local status=0
    RUST_BACKTRACE=1 timeout 120 "${program}" "${options[@]}" "file://${page}" >"${log}" 2>&1 || status=${?}
    local problem=""
    if [[ "${status}" -ne 0 ]]; then
        problem="servoshell ended with status ${status} (124 is the 120 second limit)"
    elif grep -qE "panicked|panic_hook|The page could not be shown" "${log}"; then
        problem="servoshell logged a panic or a page that could not be shown"
    elif [[ ! -s "${output}" ]] || ! is_png "${output}"; then
        problem="servoshell wrote no PNG file"
    elif [[ "${mode}" == ban ]] && ! grep -qE \
        "^preck-lockdown: content process [0-9]+: open, socket and exec are refused .*new machine code is banned" \
        "${log}"; then
        problem="no content process said that it was locked down with new machine code banned (it did not start, or the ban was not on)"
    fi
    if [[ -n "${problem}" ]]; then
        echo "--- log of servoshell (${log})" >&2
        cat "${log}" >&2
        fail "${mode}: ${problem}"
    fi
    echo "check-page.sh: ${mode}: ok, $(wc -c <"${output}") bytes, sha256 $(sha256sum "${output}" | cut -d' ' -f1)"
}

case "${1:-}" in
plain | ban)
    [[ "${#}" -eq 3 || "${#}" -eq 4 ]] || fail "usage: check-page.sh ${1} SERVOSHELL OUT.png [PAGE]"
    if [[ "${#}" -eq 4 ]]; then
        page="${here}/${4}"
        [[ -f "${page}" ]] || fail "no page ${4} in ${here}"
    fi
    render "${1}" "${2}" "${3}"
    ;;
same)
    [[ "${#}" -eq 3 ]] || fail "usage: check-page.sh same A.png B.png"
    cmp "${2}" "${3}" || fail "${2} and ${3} are not the same bytes"
    echo "check-page.sh: same: ${2} and ${3} are the same $(wc -c <"${2}") bytes, sha256 $(sha256sum "${2}" | cut -d' ' -f1)"
    ;;
*)
    fail "usage: check-page.sh plain|ban SERVOSHELL OUT.png, or check-page.sh same A.png B.png"
    ;;
esac
