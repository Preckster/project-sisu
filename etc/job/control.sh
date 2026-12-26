#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The last release on its own profile: a trial of the script, and the control for the rehearsal (issue #1751).
export CONTROL=1
exec bash etc/job/rehearsal.sh
