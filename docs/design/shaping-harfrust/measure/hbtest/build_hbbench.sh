#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds hbbench.c (the speed measure) against a HarfBuzz release tarball, in a
# directory of your own. Installs nothing. Like build_hbtest.sh, but optimised
# (-O3 -DNDEBUG, which is what a release build of harfbuzz-sys uses), and it
# fetches the tarball itself.
#
# Usage: build_hbbench.sh WORK_DIR VERSION      (for example: ./work 15.2.0)
# Result: WORK_DIR/hbbench-VERSION, and the SHA-256 of the tarball on standard output.
#
# Needs curl and a C++ compiler (C++17), as the build of servoshell does.

set -o errexit
set -o nounset
set -o pipefail

work="${1}"
version="${2}"
here="$(cd "$(dirname "${0}")" && pwd)"
tarball="${work}/harfbuzz-${version}.tar.xz"
src="${work}/harfbuzz-${version}/src"

mkdir -p "${work}"
if [[ ! -f "${tarball}" ]]; then
    curl -fsSL -o "${tarball}" "https://github.com/harfbuzz/harfbuzz/releases/download/${version}/harfbuzz-${version}.tar.xz"
fi
sha256sum "${tarball}"
if [[ ! -f "${work}/hb-${version}-O3.o" ]]; then
    tar -xJf "${tarball}" -C "${work}"
    c++ -std=c++17 -O3 -DNDEBUG -fno-exceptions -fno-rtti -DHAVE_OT -DHAVE_PTHREAD=1 -c "${src}/harfbuzz.cc" -I "${src}" \
        -o "${work}/hb-${version}-O3.o"
fi
cc -O2 -c "${here}/hbbench.c" -I "${src}" -o "${work}/hbbench-${version}.o"
c++ -o "${work}/hbbench-${version}" "${work}/hbbench-${version}.o" "${work}/hb-${version}-O3.o" -lpthread
echo "built ${work}/hbbench-${version}"
