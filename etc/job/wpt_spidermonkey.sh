#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Every web platform test on SpiderMonkey's build, before a release (issue #1751): parts 1 and 2 of the whole run,
# to be compared with the run of the same two parts on de77a2ec (51896766416).
set -euo pipefail
[[ "$JOB_PARTS" == 2 ]]
exec bash docs/design/boa-swap/measure/whole_run.sh
