#!/bin/bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Temporary job of #1482: not part of the pull request.
set -x
FORK_REV=1e75d52faeefeb251fced0159198b40d991b4c3c
F="$RUNNER_TEMP/fork"
git clone -q https://github.com/Preckster/ipc-channel.git "$F"
git -C "$F" checkout -q "$FORK_REV"
export CARGO_NET_RETRY=5
R="$JOB_RESULTS"

use_fork() {
  printf '\n[patch."https://github.com/Preckster/ipc-channel"]\nipc-channel = { path = "%s" }\n' "$F" >>Cargo.toml
}

case "$JOB_PART" in
1)
  : >"$RUNNER_TEMP/rustfmt.toml"
  cd "$F" || exit 1
  export CARGO_TARGET_DIR="$RUNNER_TEMP/forktarget"
  rustup component add rustfmt clippy
  cargo fmt
  git diff >"$R/fork-fmt.diff"
  cargo test 2>&1 | tee "$R/fork-test.log" | tail -60
  cargo clippy --all-targets 2>&1 | tail -20
  cargo test --features force-inprocess depth 2>&1 | tail -20
  cp src/depth.rs "$RUNNER_TEMP/depth.rs"
  # Mutants: each of the five ways down no longer counts, and the bound is one further.
  for m in deserializer:visit_some newtype:visit_newtype_struct seq:visit_seq map:visit_map data:visit_enum bound:bound; do
    cp "$RUNNER_TEMP/depth.rs" src/depth.rs
    if [ "$m" = bound:bound ]; then
      sed -i 's/if depth >= MOST_NESTED_LEVELS/if depth > MOST_NESTED_LEVELS/' src/depth.rs
    elif [ "$m" = deserializer:visit_some ]; then
      perl -0pi -e 's/(fn visit_some.*?)Self::below\(self.depth, deserializer\)\?/$1Self::same(self.depth, deserializer)/s' src/depth.rs
    elif [ "$m" = newtype:visit_newtype_struct ]; then
      perl -0pi -e 's/(fn visit_newtype_struct.*?)Self::below\(self.depth, deserializer\)\?/$1Self::same(self.depth, deserializer)/s' src/depth.rs
    else
      sed -i "s/Self::below(self.depth, ${m%%:*})?/Self::same(self.depth, ${m%%:*})/" src/depth.rs
    fi
    git diff --stat src/depth.rs
    echo "MUTANT ${m#*:}: $(timeout 600 cargo test depth_tests 2>&1 | grep -E '^test .*FAILED|^test result|SIGSEGV|overflow' | tr '\n' ' ')" | tee -a "$R/summary.md"
  done
  ;;
2)
  use_fork
  cargo test -p preck-broker --no-fail-fast 2>&1 | tee "$R/broker-test.log" | grep -E 'FAILED|panicked|^test result|^error|overflow' | tail -60
  cargo test -p servo-canvas 2>&1 | tail -15
  cp Cargo.lock "$R/Cargo.lock"
  git checkout Cargo.toml Cargo.lock
  ./mach fmt 2>&1 | tail -5
  git diff >"$R/fmt.diff"
  ;;
3)
  # Measure: the deepest message of each type that is read, and every refused one.
  python3 - "$F" <<'EOF'
import pathlib, sys
root = pathlib.Path(sys.argv[1]) / "src"
def sub(name, old, new):
    p = root / name
    s = p.read_text()
    assert old in s, old
    p.write_text(s.replace(old, new, 1))
sub("depth.rs", "        Ok(Bounded {\n            inner: other,", "        DEEPEST.with(|d| d.set(d.get().max(depth + 1)));\n        Ok(Bounded {\n            inner: other,")
sub("depth.rs", "pub(crate) struct Bounded<T> {", "thread_local!(pub(crate) static DEEPEST: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });\n\npub(crate) fn note(name: &str, ok: bool) {\n    use std::io::Write;\n    static SEEN: std::sync::Mutex<Vec<(String, usize)>> = std::sync::Mutex::new(Vec::new());\n    let depth = DEEPEST.with(|d| d.replace(0));\n    let mut seen = SEEN.lock().unwrap();\n    let new = match seen.iter_mut().find(|s| s.0 == name) {\n        Some(s) if s.1 >= depth => false,\n        Some(s) => { s.1 = depth; true },\n        None => { seen.push((name.to_owned(), depth)); true },\n    };\n    if new || !ok {\n        let line = format!(\"IPCDEPTH {depth} {} {name}\\n\", if ok { \"read\" } else { \"REFUSED\" });\n        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(\"/tmp/ipcdepth.log\") {\n            let _ = f.write_all(line.as_bytes());\n        }\n    }\n}\n\npub(crate) struct Bounded<T> {")
sub("ipc.rs", "                        .map_err(|e| e.into());\n", "                        .map_err(|e| e.into());\n                    crate::depth::note(std::any::type_name::<T>(), result.is_ok());\n")
EOF
  use_fork
  report() {
    echo "### $1" >>"$R/summary.md"
    sort -k2,2nr /tmp/ipcdepth.log | awk '{print}' >"$R/depth-$1.log"
    { echo "refused: $(grep -c REFUSED /tmp/ipcdepth.log)"; head -12 "$R/depth-$1.log" | cut -c1-300; } >>"$R/summary.md"
    rm -f /tmp/ipcdepth.log
  }
  ./mach build --use-crown -p preck-headless 2>&1 | tail -5
  python3 etc/ci/smoke_runs.py target/debug/preck-headless default sandbox 2>&1 | tee "$R/smoke.log" | tail -30
  report smoke
  cargo test -p servo --test multiprocess 2>&1 | tee "$R/multiprocess.log" | grep -E 'FAILED|panicked|^test result|^error' | tail -30
  report multiprocess
  ;;
esac
