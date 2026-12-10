#!/bin/sh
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
set -u

if [ "$#" -ne 1 ]; then
    sed -n '8,19p' "$0" | sed 's/^# \{0,1\}//'
    exit 2
fi
out=$1
here=$(dirname "$0")
mkdir -p "$out" || exit 2

{
    echo "commit:     $(git rev-parse HEAD 2> /dev/null || echo unknown)"
    echo "changes:    $(git status --porcelain 2> /dev/null | wc -l) file(s) differ from the commit"
    echo "system:     $(uname -sm), kernel $(uname -r | cut -d. -f1-2)"
    echo "            $(sed -n 's/^PRETTY_NAME=//p' /etc/os-release 2> /dev/null | tr -d '"')"
    echo "display:    ${DISPLAY:-none}${WAYLAND_DISPLAY:+ (Wayland: $WAYLAND_DISPLAY)}"
    echo "servoshell: $(target/debug/servoshell --version 2>&1 | head -n 1)"
    # What servoshell's --sandbox needs from the kernel: namespaces made by an ordinary user,
    # and a tmpfs mounted inside one.
    echo "namespaces: $(unshare --user --map-root-user --mount --pid --fork mount -t tmpfs tmpfs /tmp 2>&1 &&
        echo 'an ordinary user can make user, mount and process namespaces and mount a tmpfs in them')"
} | tee "$out/environment.txt"

python3 "$here/probe.py" "$out" || exit 2

smoke() {
    name=$1
    shift
    echo
    echo "\$ target/debug/preck-headless smoke $*" | tee "$out/smoke-$name.txt"
    target/debug/preck-headless smoke "$@" >> "$out/smoke-$name.txt" 2>&1
    echo "exit code: $?" >> "$out/smoke-$name.txt"
    sed -n '2,$p' "$out/smoke-$name.txt"
}

smoke single
smoke multi --multiprocess

# Nothing of ours may be left running.
left=$(pgrep -u "$(id -u)" -x servoshell | wc -l)
echo
echo "servoshell processes left running at the end: $left" | tee -a "$out/environment.txt"
exit 0
