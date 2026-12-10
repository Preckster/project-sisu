#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds servoshell with both shaping back ends and keeps a copy of it.
#
# Usage: keep_binary.sh DIRECTORY
#
# Why a copy: in a build tree that several jobs share, any other job's build
# replaces target/debug/servoshell, and then it has no HarfBuzz back end. The
# copy is in DIRECTORY/target/debug/servoshell, with a link to the checkout's
# resources next to it, so that servoshell finds them as it does in a tree.
# Run the tests with --binary DIRECTORY/target/debug/servoshell.

set -o errexit
set -o nounset
set -o pipefail

dir="${1}"

./mach build --features harfbuzz
./mach build -p preck-headless
if ! grep -q "SHAPING DATA DIFFERENT" target/debug/servoshell; then
    echo "target/debug/servoshell has no HarfBuzz back end" >&2
    exit 3
fi
mkdir -p "${dir}/target/debug"
cp target/debug/servoshell "${dir}/target/debug/servoshell"
ln -sfn "$(pwd)/resources" "${dir}/resources"
ls -l "${dir}/target/debug/servoshell"
