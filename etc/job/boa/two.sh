#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Part 1: the elements of arrays. Part 2: the prototypes further up, on top of it (issue 561). Not for merging.
export OUT=$JOB_RESULTS
unset RUSTFLAGS
export RUSTUP_TOOLCHAIN=1.99.1
rustup toolchain install 1.99.1 --profile minimal -c rustfmt -c clippy
case $JOB_PART in
1) bash etc/job/boa/t262-each.sh base=81109a9fdb4b76fffe532b06ec6c6b8ef7badea3 elements=abfe3d101e81b4ad734ea1a2b03ce711ab8aa0c1 ;;
2) bash etc/job/boa/t262-each.sh base=81109a9fdb4b76fffe532b06ec6c6b8ef7badea3 further=dbd1ddcf1f12ecfffefed23ec81bb009f180040e ;;
esac
