#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Issue #1356: each rule about local files taken out, one at a time. The rows `none-*` must pass
# and every other row must fail by an assertion of the test.
set -uo pipefail

# No RUSTFLAGS="-D warnings": with one package fewer features are joined than in the checks, and
# unused code would stop the build before any test runs.
export NEXTEST_STATUS_LEVEL=pass

say() { echo "$*" | tee -a "$JOB_RESULTS/summary.md"; }

# swap FILE OLD NEW: replace one text, which must be there once.
swap() {
  python3 - "$@" <<'EOF' || exit 1
import sys
path, old, new = sys.argv[1:]
text = open(path).read()
assert text.count(old) == 1, (path, old, text.count(old))
open(path, "w").write(text.replace(old, new))
EOF
}

engine() { timeout 5400 ./mach test-unit -p servo local_file; }
broker() { timeout 1800 cargo test --locked -p preck-broker --test first_process_says a_load_of_a_file; }

# run NAME COMMAND: run it, keep its log, say how it ended, and end the same way.
run() {
  local name=$1 code
  "$2" >"$JOB_RESULTS/$name.log" 2>&1
  code=$?
  say "- $name: exit $code"
  grep -E "(PASS|FAIL|TIMEOUT) \[|^test .*(ok|FAILED)$|test result|panicked|to be true|in the console|^error" \
    "$JOB_RESULTS/$name.log" | tail -12 | tee -a "$JOB_RESULTS/summary.md"
  return "$code"
}

s=components/script
rows=(broker navigate frame new-tab window-open link form source-origin)

mutate() {
  case $1 in
    broker) swap preck/broker/src/constellation.rs \
      'if load.url.scheme() == "file" && !record' 'if false && load.url.scheme() == "file" && !record' ;;
    navigate) swap $s/navigation.rs \
      'if !may_load_a_file(&load_data, source_document' 'if false && !may_load_a_file(&load_data, source_document' ;;
    frame) swap $s/dom/html/embedded_content/htmliframeelement.rs \
      'if !may_load_a_file(' 'if false && !may_load_a_file(' ;;
    new-tab) swap $s/dom/document/document_event_handler.rs \
      'if !may_open(' 'if false && !may_open(' ;;
    window-open) swap $s/dom/window/windowproxy.rs '!may_open(' 'false && !may_open(' ;;
    link) swap $s/dom/html/links/relations.rs '!may_open(' 'false && !may_open(' ;;
    form) swap $s/dom/html/form_controls/htmlformelement.rs 'if !may_open(' 'if false && !may_open(' ;;
    source-origin) swap $s/navigation.rs \
      'source.origin().immutable().is_file_origin()' '(false && source.origin().immutable().is_file_origin())' ;;
  esac
}

# DRY_RUN=1: only show what each row changes.
if [ -n "${DRY_RUN:-}" ]; then
  for row in "${rows[@]}"; do
    mutate "$row"
    echo "== $row"
    git diff -U0 -- components preck | grep -E '^[+-][^+-]'
    git checkout -q -- components preck
  done
  exit 0
fi

run none-broker broker || { say "The clean broker test is red: nothing is proven."; exit 1; }
run none-engine engine || { say "The clean engine test is red: nothing is proven."; exit 1; }
for i in "${!rows[@]}"; do
  [ $((i % JOB_PARTS + 1)) -eq "$JOB_PART" ] || continue
  row=${rows[$i]}
  mutate "$row"
  if [ "$row" = broker ]; then run "$row" broker; else run "$row" engine; fi
  git checkout -q -- components preck
done
exit 0
