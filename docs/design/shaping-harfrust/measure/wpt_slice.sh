#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Runs one slice of the Web Platform Tests with one shaping back end.
#
# Usage: wpt_slice.sh OUT_DIR BACKEND NAME [OPTION...] DIRECTORY...
#
# BACKEND is harfrust, harfbuzz or compare. The raw log is
# OUT_DIR/wpt-BACKEND-NAME.log and the elapsed time is printed. Run it from the
# root of a checkout, with the servoshell that keep_binary.sh made in
# OUT_DIR/target/debug. Everything after NAME is passed on to ./mach test-wpt
# (for example "--repeat 10", then a test).

set -o errexit
set -o nounset
set -o pipefail

out="${1}"
backend="${2}"
name="${3}"
shift 3

binary="${out}/target/debug/servoshell"
if ! grep -q "SHAPING DATA DIFFERENT" "${binary}"; then
    echo "${binary} has no HarfBuzz back end" >&2
    exit 3
fi

start="$(date +%s)"
# ./mach test-wpt exits with 1 whenever a test has an unexpected result, which
# Servo's tree always has; that is not an error of the run.
./mach test-wpt --processes 8 --binary "${binary}" --pref "fonts_shaping_backend=${backend}" \
    --log-raw "${out}/wpt-${backend}-${name}.log" "$@" >"${out}/wpt-${backend}-${name}.out" 2>&1 || true
end="$(date +%s)"
lines="$(grep -c 'test_end' "${out}/wpt-${backend}-${name}.log" || true)"
echo "wpt ${backend} ${name}: $((end - start)) s elapsed, ${lines} test_end lines"
