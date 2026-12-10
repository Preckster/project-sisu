#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Renders preck/fonts-check/pages/text.html to a PNG with preck-headless, for the before and after
# comparison of docs/design/fonts-skrifa.md.
#
#   preck/fonts-check/render-text-page.sh OUTPUT.png
#
# Run it from any directory, on a checkout where these have been built:
#   ./mach build && ./mach build -p preck-headless
# The window size is fixed, so that two renderings of the same build are the same file, byte for
# byte.

set -o errexit
set -o nounset
set -o pipefail

if [[ "$#" -ne 1 ]]; then
    echo "usage: $0 OUTPUT.png" >&2
    exit 2
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
output="$1"
if [[ "${output}" != /* ]]; then
    output="$(pwd)/${output}"
fi

cd "${root}"
exec target/debug/preck-headless load "${root}/preck/fonts-check/pages/text.html" \
    --window-size 800x640 \
    --screenshot "${output}" \
    --text /dev/null
