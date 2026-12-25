#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Typing in the address field sends nothing (issue #551, test T1 of
# docs/design/ux/address-field.md). The window opens two pages of its own in tabs, keeps a
# bookmark, and types eight texts one character at a time, among them names that would be
# looked up and a number that would be connected to in advance. The kernel is asked, and no
# internet socket and no socket of a service that looks names up may appear. Two controls,
# which show that the trace would have seen them: the same run that then presses Enter on an
# address of a server on the loopback address, and one that presses Enter on a name that
# does not exist, which must show the name lookup.
#
# Usage, from the root of the repository: bash etc/ci/check_typing.sh PATH-OF-PRECK-SHELL
# It needs `strace`, `xvfb-run` and RUNNER_TEMP, a folder for the profiles and the traces.

set -o errexit
set -o nounset
set -o pipefail

program=$1
typing() {
  local run="${1}"
  shift
  trace="${RUNNER_TEMP}/preck-shell-typing-${run}.strace"
  xvfb-run -a -s "-screen 0 1280x1024x24" strace -f -qq -e trace=network -o "${trace}" "${program}" --check-typing --profile "${RUNNER_TEMP}/preck-typing-${run}" "$@"
  echo "${run}: $(wc -l < "${trace}") network calls, $(grep -c 'AF_INET' "${trace}" || true) of them to an internet address"
}
lookup='htons\(53\)|systemd/resolve|avahi-daemon'
typing quiet
if grep -E "AF_INET|${lookup}" "${RUNNER_TEMP}/preck-shell-typing-quiet.strace"; then
  echo "::error::typing in the address field used the network"
  exit 1
fi
python3 -m http.server 8732 --bind 127.0.0.1 --directory preck/shell/tests/pages > "${RUNNER_TEMP}/typing-server.log" 2>&1 &
server=$!
trap 'kill "${server}"' EXIT
sleep 2
typing enter --check-typing-enter 127.0.0.1:8732/one.html
grep -q 'htons(8732)' "${RUNNER_TEMP}/preck-shell-typing-enter.strace" || { echo "::error::the trace is blind: Enter on an address made no connection that it saw"; exit 1; }
typing lookup --check-typing-enter tripwire.invalid/
grep -qE "${lookup}" "${RUNNER_TEMP}/preck-shell-typing-lookup.strace" || { echo "::error::the trace is blind: Enter on a name made no name lookup that it saw"; exit 1; }
