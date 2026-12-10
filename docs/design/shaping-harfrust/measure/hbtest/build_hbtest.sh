#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds hbtest.c against a HarfBuzz release tarball (HarfBuzz's own amalgamated
# source, src/harfbuzz.cc), in a directory of your own. Installs nothing.
#
# Usage: build_hbtest.sh WORK_DIR harfbuzz-VERSION.tar.xz
# Result: WORK_DIR/hbtest-VERSION
#
# Needs a C++ compiler (C++17), as the build of servoshell does.

set -o errexit
set -o nounset
set -o pipefail

work="${1}"
tarball="${2}"
here="$(cd "$(dirname "${0}")" && pwd)"
version="$(basename "${tarball}" .tar.xz | sed 's/^harfbuzz-//')"

mkdir -p "${work}"
src="${work}/harfbuzz-${version}/src"
if [[ ! -f "${work}/harfbuzz-${version}.o" ]]; then
    tar -xJf "${tarball}" -C "${work}"
    # -O1 keeps the build short; nothing is needed beyond the shaper.
    c++ -std=c++17 -O1 -fno-exceptions -fno-rtti -DHAVE_OT -DHB_NO_MT -c "${src}/harfbuzz.cc" -I "${src}" -o "${work}/harfbuzz-${version}.o"
fi
cc -O1 -c "${here}/hbtest.c" -I "${src}" -o "${work}/hbtest-${version}.o"
c++ -o "${work}/hbtest-${version}" "${work}/hbtest-${version}.o" "${work}/harfbuzz-${version}.o" -lpthread
echo "built ${work}/hbtest-${version}"
