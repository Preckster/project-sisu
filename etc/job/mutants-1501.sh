#!/usr/bin/env bash
# Copyright (c) Preck.Dev
# Issue #1501: the new tests pass as the code is, and each mutant makes one fail.
set -u
summary="$JOB_RESULTS/summary.md"

run() { # name
    local log="$JOB_RESULTS/$1"
    ./mach test-unit -p servo-paint font_resources >"$log-paint.log" 2>&1
    echo "- $1 paint: $?" >>"$summary"
    cargo test --locked -p preck-broker --test fonts >"$log-broker.log" 2>&1
    echo "- $1 broker: $?" >>"$summary"
    ./mach test-unit -p servo test_the_record_of_font_keys >"$log-engine.log" 2>&1
    echo "- $1 engine: $?" >>"$summary"
    grep -hE "FAIL|panicked|the record holds|FAILED" "$log"-*.log | head -30 >>"$summary"
}

mutant() { # name file old new
    python3 - "$2" "$3" "$4" <<'PY' || { echo "- $1: not applied" >>"$summary"; return; }
import pathlib, sys
path, old, new = sys.argv[1:]
text = pathlib.Path(path).read_text()
assert old in text
pathlib.Path(path).write_text(text.replace(old, new))
PY
    run "$1"
    git checkout -q -- "$2"
}

run as-it-is
mutant deleted-keys-stay components/paint/font_resources.rs "self.open.remove(&" "let _ = (&"
mutant nothing-is-told preck/broker/src/paint.rs "let _ = painting.send(Ok(message));" "drop(message);"
mutant first-gate-tells preck/broker/src/paint.rs "if fonts.holders > 0 {" "if false {"
mutant pages-are-not-waited-for components/paint/font_resources.rs "!ended.pipelines.iter().any(|page| is_here(*page))" "{ let _ = (&ended, &is_here); true }"
