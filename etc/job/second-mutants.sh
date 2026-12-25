#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Issue #1325: two mutants in the first process, each must fail a test of request_pages.rs.
set -u
out="$OUT/summary.md"
run() {
    cargo test -p preck-broker --test request_pages
}
if ! run; then
    echo "The tests fail without a mutant." >>"$out"
    exit 1
fi
status=0
mutant() {
    local name="$1" file="$2" expression="$3"
    sed -i "$expression" "$file"
    if git diff --quiet -- "$file"; then
        echo "$name: NOT APPLIED" >>"$out"
        status=1
    elif run; then
        echo "$name: SURVIVED" >>"$out"
        status=1
    else
        echo "$name: caught" >>"$out"
    fi
    git checkout -q -- "$file"
}
mutant "a page long gone counts for itself" preck/broker/src/resource.rs \
    's/ || record\.has_gone(page))/)/'
mutant "the network does not hear that the stand-in is gone" preck/broker/src/record.rs \
    '/let _ = network\.send(CoreResourceMsg::ForgetPreloadsOfPage($/,/));$/d'
exit $status
