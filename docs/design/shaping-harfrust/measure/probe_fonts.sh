#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Shapes a short Cyrillic text and a short Latin text in one installed font
# at a time, under the `compare` back end, and counts the differences.
#
# Usage: probe_fonts.sh OUT_DIR FAMILY...
#
# OUT_DIR is the directory of run_sites.py (it has wrap/compare.sh). Needs
# preck-headless in target/debug. Prints one line per family: the family, the
# number of "SHAPING DATA DIFFERENT" blocks and the number of shaping calls.

set -o errexit
set -o nounset
set -o pipefail

out="${1}"
shift
mkdir -p "${out}/probe"
for family in "$@"; do
    name="$(echo "${family}" | tr -c 'A-Za-z0-9\n' '_')"
    page="${out}/probe/${name}.html"
    log="${out}/probe/${name}.log"
    printf '<!doctype html><meta charset=utf-8><body style="font:16px/1.4 \x27%s\x27">\n<p>Добавить в корзину и с о\n<p>Add to basket and so on, AV To\n' "${family}" >"${page}"
    : >"${log}"
    PRECK_SERVOSHELL="${out}/wrap/compare.sh" SHAPING_STDOUT="${log}" \
        timeout 120 target/debug/preck-headless load "${page}" \
        --screenshot "${out}/probe/${name}.png" --text /dev/null --window-size 800x300 >/dev/null 2>&1 || true
    differences="$(grep -c 'SHAPING DATA DIFFERENT' "${log}" || true)"
    calls="$(grep -c 'Cumulative' "${log}" || true)"
    echo "${family}: ${differences} differences, ${calls} shaping calls"
done
