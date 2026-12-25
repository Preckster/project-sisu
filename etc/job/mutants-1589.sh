#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Mutants for #1589: each takes one new rule out, and the new tests must fail.
set -u
summary="$JOB_RESULTS/summary.md"
run() {
  ./mach test-unit -p servo --nextest-profile ci replace_with_a_fragment >"$JOB_RESULTS/$1.log" 2>&1
  local code=$?
  echo "- $1: exit $code, $(grep -E 'Summary .*tests? run' "$JOB_RESULTS/$1.log" | tail -1)" >>"$summary"
  return $code
}
mutate() { # name, file, old, new
  python3 - "$2" "$3" "$4" <<'EOF'
import sys
path, old, new = sys.argv[1:]
text = open(path).read()
assert text.count(old) == 1, (path, old, text.count(old))
open(path, "w").write(text.replace(old, new))
EOF
  if [ $? -ne 0 ]; then echo "- $1: NOT APPLIED" >>"$summary"; return; fi
  run "$1"
  git checkout -q -- "$2"
}

run baseline
mutate distance-ignored-for-a-fragment components/constellation/constellation_webview.rs \
  '.replace_history_state(pipeline_id, history_state_id, url, behind);' \
  '.replace_history_state(pipeline_id, history_state_id, url, if history_state_id.is_none() { 0 } else { behind });'
mutate held-page-takes-the-fragment components/constellation/constellation.rs \
  'if !held {' \
  'if !held || history_state_id.is_none() {'
cat "$summary"
