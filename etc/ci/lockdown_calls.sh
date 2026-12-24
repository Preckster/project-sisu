#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Measures what the content processes of a locked-down servoshell ask the kernel for (issue #937,
# docs/design/process-lockdown-linux.md, section 2.8). From the root of a checkout, on Linux, as a
# job by hand (docs/checks.md) with two parts: part 1 builds with SpiderMonkey, part 2 with Boa.
# It runs the smoke test in both logging modes and then directories of web platform tests in the
# mode `unlisted`, until LOCKDOWN_CALLS_MINUTES (default 200) have passed. It writes to
# $JOB_RESULTS:
#
#     smoke-unlisted.tsv, smoke-all.tsv, wpt-unlisted.tsv
#                  one line for each kind of process and call: in how many processes it was made
#     refused.tsv  the calls that the lockdown refused, by name only, in how many processes
#     peaks.txt    the most addresses (VmPeak), memory (VmHWM) and threads of any content process
#     summary.md   what ran, with its exit status

set -o errexit
set -o nounset
set -o pipefail

results=${JOB_RESULTS:?set JOB_RESULTS to a directory for the results}
part=${JOB_PART:-1}
minutes=${LOCKDOWN_CALLS_MINUTES:-200}
work=$(mktemp -d)
mkdir -p "${results}"
start=$(date +%s)

case "${part}" in
    1) engine=spidermonkey ;;
    2) engine=boa ;;
    *) echo "lockdown_calls: there are two parts, not a part ${part}" >&2; exit 2 ;;
esac
{
    echo "# Calls of content processes: ${engine}"
    echo
    echo "Kernel $(uname -r), $(uname -m)."
    echo
} > "${results}/summary.md"

if [[ ${engine} == boa ]]; then
    ./mach build --features boa --locked
else
    ./mach build --locked
fi
./mach build --locked -p preck-headless

# ours PATTERN: the processes that match and run a program of this checkout. Other checkouts of
# the same machine have processes of the same names, which are not ours to count or to end.
ours() {
    local pid
    for pid in $(pgrep -f -- "$1" || true); do
        if [[ $(readlink "/proc/${pid}/exe" 2> /dev/null) == "$(pwd -P)"/target/* ]]; then
            echo "${pid}"
        fi
    done
}

# The peaks of the content processes, five times a second. The samples go to a file that peaks()
# reads: an awk at the end of a pipe may hold its input until the stream ends (mawk does), and
# would have written nothing when it is ended.
: > "${work}/samples"
(
    while true; do
        for pid in $(ours '[-]-content-process'); do
            awk '/^(VmPeak|VmHWM|Threads):/ { print $1, $2 }' "/proc/${pid}/status" \
                >> "${work}/samples" 2> /dev/null || true
        done
        sleep 0.2
    done
) &
sampler=$!

# peaks: the highest value of each of the three so far.
peaks() {
    awk '$2 + 0 > most[$1] + 0 { most[$1] = $2 } END { for (name in most) print name, most[name] }' \
        "${work}/samples" > "${results}/peaks.txt"
}

# calls LOG...: for each kind of process and call, the number of processes that made it.
calls() {
    { grep -ahoE 'preck-lockdown-log: [a-z]+ process [0-9]+: [^"\\]* (is not on the list|was called)' "$@" || true; } |
        sed -E 's#^preck-lockdown-log: ([a-z]+) process ([0-9]+): (.*) (is not on the list|was called)$#\1\t\3\t\2#' |
        sort -u | cut -f1,2 | uniq -c |
        sed -E 's#^ *([0-9]+) (.*)$#\2\t\1#'
}

for mode in unlisted all; do
    status=0
    PRECK_LOCKDOWN_LOG=${mode} timeout 1800 target/debug/preck-headless smoke --sandbox --timeout 240 \
        > "${work}/smoke-${mode}.log" 2>&1 || status=$?
    calls "${work}/smoke-${mode}.log" > "${results}/smoke-${mode}.tsv"
    echo "- smoke test, mode ${mode}: exit status ${status}" >> "${results}/summary.md"
    grep -aE '^(ok|FAIL) ' "${work}/smoke-${mode}.log" | sed 's/^/    /' >> "${results}/summary.md" || true
    peaks
done

# The directories that reach furthest into the engine come first: a run that is out of time leaves
# out the last ones, and says so.
directories=(
    dom workers fetch IndexedDB webstorage html/semantics/embedded-content/media-elements wasm/jsapi
    FileAPI encoding xhr webmessaging websockets service-workers css/css-fonts html/canvas/element
    webaudio webgl streams WebCryptoAPI url performance-timeline compression webidl html/browsers
    html/semantics/scripting-1 cookies css/css-grid css/css-flexbox svg
)
for directory in "${directories[@]}"; do
    left=$((minutes * 60 - ($(date +%s) - start)))
    if ((left < 120)); then
        echo "- ${directory}: not run, out of time" >> "${results}/summary.md"
        continue
    fi
    name=${directory//\//-}
    began=$(date +%s)
    status=0
    PRECK_LOCKDOWN_LOG=unlisted timeout -k 30 $((left < 1500 ? left : 1500)) \
        ./mach test-wpt --processes 4 --bin target/debug/servoshell --binary target/debug/servoshell \
        --binary-arg=--multiprocess --binary-arg=--sandbox --log-raw "${work}/${name}.raw" \
        "tests/wpt/tests/${directory}" > "${work}/${name}.out" 2>&1 || status=$?
    for pid in $(ours 'target/debug/servoshell'); do
        kill -KILL "${pid}" 2> /dev/null || true
    done
    touch "${work}/${name}.raw"
    grep -ahE 'preck-lockdown(-log)?: ' "${work}/${name}.raw" > "${work}/${name}.wpt-log" || true
    echo "- ${directory}: exit status ${status} after $(($(date +%s) - began)) s," \
        "$(grep -ac '"action": *"test_end"' "${work}/${name}.raw" || true) tests ended" >> "${results}/summary.md"
    tail -n 15 "${work}/${name}.out"
    rm -f "${work}/${name}.raw"
    # Kept as they come, for a run that is ended from outside.
    cat "${work}"/*.wpt-log > "${work}/wpt.all"
    calls "${work}/wpt.all" > "${results}/wpt-unlisted.tsv"
    peaks
done

kill "${sampler}" 2> /dev/null || true
peaks

{ grep -ahoE 'preck-lockdown: [a-z]+ process [0-9]+: [a-z0-9_]+[( ][^"\\]*' "${work}"/*.log "${work}"/*.wpt-log || true; } |
    { grep -v 'open, socket and exec' || true; } |
    sed -E 's#^preck-lockdown: ([a-z]+) process ([0-9]+): ([a-z0-9_]+).*$#\1\t\3\t\2#' |
    sort -u | cut -f1,2 | uniq -c | sed -E 's#^ *([0-9]+) (.*)$#\2\t\1#' > "${results}/refused.tsv"

for file in peaks.txt smoke-unlisted.tsv refused.tsv wpt-unlisted.tsv; do
    printf '\n## %s\n\n~~~\n' "${file}" >> "${results}/summary.md"
    head -n 200 "${results}/${file}" >> "${results}/summary.md" || true
    echo '~~~' >> "${results}/summary.md"
done
