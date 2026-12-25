#!/bin/bash
# Copyright (c) Preck.Dev
# Mutants of the reload of a `srcdoc` frame: each takes one rule out, and a test must fail.
file=components/constellation/constellation.rs
run() {
  ./mach test-unit -p servo -- -E 'binary(multiprocess) & test(srcdoc)' \
    >"$JOB_RESULTS/$1.log" 2>&1
  local code=$?
  {
    echo "## $1: exit $code"
    echo '```'
    grep -E '^ *(PASS|FAIL|TIMEOUT|SIGSEGV)|Summary|left:|right:|^error' "$JOB_RESULTS/$1.log" | sort -u | head -40
    echo '```'
  } >>"$JOB_RESULTS/summary.md"
}
mutant() {
  cp "$file" "$file.orig"
  if sed -i "$2" "$file" && ! cmp -s "$file" "$file.orig"; then
    run "$1"
  else
    echo "## $1: not applied" >>"$JOB_RESULTS/summary.md"
  fi
  mv "$file.orig" "$file"
}
run unchanged
# The reload is what the page asks for, not the stored load.
mutant no-stored-load '/load_data = shown;$/{N;N;/loads_srcdoc_again = true/s/.*/            drop(shown);/}'
# The stored load counts as one that no page of another event loop asks for.
mutant never-asked-for 's/load_data.js_eval_result.is_none() \&\&$/load_data.js_eval_result.is_none() \&\& (true ||/; s/!loads_srcdoc_again);/!loads_srcdoc_again));/'
# The address with the fragment takes the place of `about:srcdoc`.
mutant fragment-kept 's/if load_data.url.as_str() != "about:srcdoc" || !pipeline.url().matches_about_srcdoc() {/if true {/'
