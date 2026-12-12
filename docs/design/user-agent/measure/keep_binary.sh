#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds servoshell and preck-headless and keeps a copy of both.
#
# Usage: keep_binary.sh DIRECTORY
#
# Why a copy: in a build tree that several jobs share, any other job's build
# replaces target/debug/servoshell, and then the run of run_sites.py would use
# someone else's engine. The copy is in DIRECTORY/target/debug, with a link to the
# checkout's resources next to it, so that servoshell finds them as it does in a
# tree. Run run_sites.py from DIRECTORY with PRECK_HEADLESS and SERVOSHELL naming
# the copies (the same arrangement as docs/design/shaping-harfrust/measure/).

set -o errexit
set -o nounset
set -o pipefail

dir="${1}"

./mach build
./mach build -p preck-headless
mkdir -p "${dir}/target/debug"
cp target/debug/servoshell target/debug/preck-headless "${dir}/target/debug/"
ln -sfn "$(pwd)/resources" "${dir}/resources"
ls -l "${dir}/target/debug/"
