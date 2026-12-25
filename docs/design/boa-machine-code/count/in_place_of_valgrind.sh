#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Stands in for Valgrind: runs the program as it is and gives it the name of the file to write.

set -o errexit
set -o nounset
set -o pipefail

while case "${1:-}" in --*) true ;; *) false ;; esac; do
    case "$1" in --callgrind-out-file=*) export HEAT_OUT="${1#*=}" ;; esac
    shift
done
exec "$@"
