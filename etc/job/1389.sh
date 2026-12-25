#!/usr/bin/env bash
#
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Mutants for issue #1389: each rule taken out must turn a test red.
set -u
# No -D warnings: a build of -p servo alone has dead code in another crate.
file=components/constellation/constellation.rs
summary="$JOB_RESULTS/summary.md"
failed=0

run() { # name, expected (pass|fail)
    log="$JOB_RESULTS/$1.log"
    if ./mach test-unit -p servo --nextest-profile ci reload_on_the_news just_after_a_crash \
        >"$log" 2>&1; then got=pass; else got=fail; fi
    echo "- $1: expected $2, got $got" >>"$summary"
    grep -E '^ *(PASS|FAIL|TIMEOUT|SIGSEGV|ABORT)|Summary|panicked|no page|left:|right:|^error' "$log" |
        tail -n 40
    [ "$got" = "$2" ] || failed=1
}

mutate() { # old, new
    OLD="$1" NEW="$2" python3 - "$file" <<'EOF'
import os, sys
path = sys.argv[1]
text = open(path).read()
assert text.count(os.environ["OLD"]) == 1, os.environ["OLD"]
open(path, "w").write(text.replace(os.environ["OLD"], os.environ["NEW"]))
EOF
}

run head pass

# Reload tells the lost page to load again, as before pull request 1350.
mutate 'self.lost_page(webview_id, pipeline_id) {' \
    'self.lost_page(webview_id, pipeline_id).filter(|_| false) {' || exit 1
run no-lost-page-on-reload fail
git checkout -q "$file"

# The reload of a lost page keeps what a form sent.
mutate 'let mut load_data = load_data.for_reload_after_crash();' \
    'let mut load_data = load_data.clone();' || exit 1
run form-sent-again fail
git checkout -q "$file"

exit $failed
