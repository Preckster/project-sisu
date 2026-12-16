#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Runs everything that docs/design/process-split.md reports for Linux, and keeps the output.
#
# Usage, from the root of a checkout in which `./mach build` and
# `./mach build -p preck-headless` have run:
#
#     docs/design/process-split/probe/run.sh OUT_DIR
#
# It writes into OUT_DIR:
#   environment.txt          the commit, the system, the version of servoshell
#   linux-<mode>.txt         what probe.py found in each mode (see probe.py)
#   smoke-<mode>.txt         the headless smoke test in each mode, with its exit code
#
# The exit code is 0 when everything could be run. What each run found is in its file.

set -o errexit
set -o nounset
set -o pipefail

if [[ "$#" -ne 1 ]]; then
    echo "usage: docs/design/process-split/probe/run.sh OUT_DIR" >&2
    exit 2
fi
out="${1}"
here="$(dirname "${0}")"
mkdir -p "${out}"

# What servoshell's --sandbox needs from the kernel: namespaces made by an ordinary user, and a
# tmpfs mounted inside one.
if namespaces="$(unshare --user --map-root-user --mount --pid --fork mount -t tmpfs tmpfs /tmp 2>&1)"; then
    namespaces="an ordinary user can make user, mount and process namespaces and mount a tmpfs in them"
fi

{
    echo "commit:     $(git rev-parse HEAD 2> /dev/null || echo unknown)"
    echo "changes:    $(git status --porcelain 2> /dev/null | wc -l) file(s) differ from the commit"
    echo "system:     $(uname -sm), kernel $(uname -r | cut -d. -f1-2)"
    echo "            $(sed -n 's/^PRETTY_NAME=//p' /etc/os-release 2> /dev/null | tr -d '"')"
    echo "display:    ${DISPLAY:-none}${WAYLAND_DISPLAY:+ (Wayland: ${WAYLAND_DISPLAY})}"
    echo "servoshell: $(target/debug/servoshell --version 2>&1 | head -n 1)"
    echo "namespaces: ${namespaces}"
} | tee "${out}/environment.txt"

python3 "${here}/probe.py" "${out}" || exit 2

smoke() {
    local name="${1}"
    shift
    local file="${out}/smoke-${name}.txt"
    local code=0
    # \044 is a dollar sign: the line reads as the command that was typed.
    printf '\044 %s\n' "target/debug/preck-headless smoke${*:+ $*}" > "${file}"
    target/debug/preck-headless smoke "$@" >> "${file}" 2>&1 || code="$?"
    echo "exit code: ${code}" >> "${file}"
    echo
    cat "${file}"
}

smoke single
smoke multi --multiprocess

# Nothing of ours may be left running.
left="$(pgrep -u "$(id -u)" -x servoshell | wc -l || true)"
echo
echo "servoshell processes left running at the end: ${left}" | tee -a "${out}/environment.txt"
exit 0
