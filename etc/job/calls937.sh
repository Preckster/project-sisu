#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue #937: the calls of content processes before and after the Servo merge of pull request 1264
# (docs/decisions/0001-servo-fork-layout.md). Four parts: 1 and 2 are the commit before the merge
# with SpiderMonkey and Boa, 3 and 4 the merge itself.
{
    set -u
    before=2f25d3d8f1
    after=de271b2e3d3
    case "${JOB_PART}" in
        1) engine=1; commit=${before} ;;
        2) engine=2; commit=${before} ;;
        3) engine=1; commit=${after} ;;
        4) engine=2; commit=${after} ;;
    esac
    if ! git cat-file -e "${commit}^{commit}" 2> /dev/null; then
        git fetch -q --filter=blob:none --unshallow origin || git fetch -q origin dev || exit 1
    fi
    git checkout -q "${commit}" || exit 1
    echo "measured commit: $(git rev-parse HEAD)" > "${JOB_RESULTS}/commit.txt"
    JOB_PART=${engine} LOCKDOWN_CALLS_MINUTES=265 bash etc/ci/lockdown_calls.sh
    exit
}
