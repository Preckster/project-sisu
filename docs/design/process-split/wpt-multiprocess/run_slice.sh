#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# One slice of a run, on the machine that builds, from the root of the checkout:
#
#     bash docs/design/process-split/wpt-multiprocess/run_slice.sh NAME "FLAGS" DIRECTORY...
#
# It needs ${OUT} (a directory for the results) and the binary in ${OUT}/bin/servoshell.
# NAME is the name of the slice's files, for example `single-1-d03`. FLAGS are added to the
# command line of `./mach test-wpt` (for several processes, `--binary-arg=--multiprocess`; for one
# process, empty). While the tests run, a sampler counts the processes started with
# `--content-process` once a second. A run that takes longer than ${SLICE_TIMEOUT} seconds (default
# 1800) is stopped. The files, in ${OUT}/logs:
#
#     NAME.log.xz      the raw log cut down by slice_filter.py, then compressed
#     NAME.out         what `./mach test-wpt` printed
#     NAME.processes   one line per second: the number of content processes then
#     NAME.pids        the process numbers of every content process seen
#     NAME.mem         every 2 seconds: seconds since the start, then the memory of the build slot's
#                      cgroup in MiB (all, anonymous, shared, file cache), when the cgroup can be read
#     NAME.time        the elapsed seconds of the `./mach test-wpt` command
#     NAME.status      its exit status (1 is usual: some test always has an unexpected result;
#                      124 and 137 mean it was stopped for taking too long)

set -o errexit
set -o nounset
set -o pipefail

# Something on the shared build machine wipes /dev/shm now and then, also in the middle of a run (seen in
# 4 of 76 slices). The test runner keeps its named semaphores there, and when they go it cannot start
# new browsers: "FileNotFoundError ... sem_unlink", "Max restarts exceeded", and the rest of the slice's
# tests are never run, in one process as well as in several. So the slice runs in a mount namespace with
# a /dev/shm of its own (an unprivileged user namespace; root there is the build user outside).
if [[ -z "${PRIVATE_SHM:-}" ]]; then
    exec env PRIVATE_SHM=1 unshare --user --map-root-user --mount \
        bash -c 'mount -t tmpfs tmpfs /dev/shm && exec bash "${0}" "${@}"' "${0}" "${@}"
fi

name=${1}
flags=${2}
shift 2

here=$(dirname "${0}")
logs=${OUT}/logs
mkdir -p "${logs}"
rm -f "${logs}/${name}".*

(
    while true; do
        # Anchored to the servoshell that is being tested, so that no other command that only
        # mentions the option (a grep, another sampler) is counted.
        pgrep -f -- "^${OUT}/bin/servoshell .*[-]-content-process" > "${logs}/${name}.now" || true
        wc -l < "${logs}/${name}.now" >> "${logs}/${name}.processes"
        cat "${logs}/${name}.now" >> "${logs}/${name}.pids"
        sleep 1
    done
) &
sampler=${!}

# The memory of the cgroup this command runs in (the build machine limits it): all, anonymous, shared
# memory (the private /dev/shm is part of it) and file cache. Nothing is written when it cannot be read.
cgroup=/sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup 2> /dev/null)
memsampler=
if [[ -r "${cgroup}/memory.current" && -r "${cgroup}/memory.stat" ]]; then
    (
        t0=$(date +%s)
        while true; do
            echo "$(($(date +%s) - t0))" \
                "$(($(cat "${cgroup}/memory.current") / 1048576))" \
                "$(awk '$1 == "anon" { a = $2 } $1 == "shmem" { s = $2 } $1 == "file" { f = $2 } END { printf "%d %d %d", a / 1048576, s / 1048576, f / 1048576 }' "${cgroup}/memory.stat")" \
                >> "${logs}/${name}.mem"
            sleep 2
        done
    ) &
    memsampler=${!}
fi

start=$(date +%s)
# A run that does not end (the runner has been seen to hang near its end) is stopped.
status=0
# shellcheck disable=SC2086
timeout -k 30 "${SLICE_TIMEOUT:-1800}" ./mach test-wpt --processes 8 --bin "${OUT}/bin/servoshell" --binary "${OUT}/bin/servoshell" ${flags} \
    --log-raw "${logs}/${name}.raw" "${@}" > "${logs}/${name}.out" 2>&1 || status=${?}
echo $(($(date +%s) - start)) > "${logs}/${name}.time"
echo "${status}" > "${logs}/${name}.status"
# After a timeout the runner leaves its servoshell behind, and that keeps the build lock.
for leftover in $(pgrep -f -- "${OUT}/bin/servoshell" || true); do
    kill -KILL "${leftover}" 2> /dev/null || true
done

kill "${sampler}" ${memsampler} 2> /dev/null || true
wait "${sampler}" ${memsampler} 2> /dev/null || true
rm -f "${logs}/${name}.now"
sort -un "${logs}/${name}.pids" -o "${logs}/${name}.pids"

python3 "${here}/slice_filter.py" "${logs}/${name}.raw" | xz -6 -T2 > "${logs}/${name}.log.xz"
rm -f "${logs}/${name}.raw"
echo "run_slice: ${name}: ./mach test-wpt exited with ${status} after $(cat "${logs}/${name}.time") s;" \
    "most content processes at once: $(sort -n "${logs}/${name}.processes" | tail -1)," \
    "different ones seen: $(wc -l < "${logs}/${name}.pids")"
