#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The measurement of milestone 4's document (docs/design/boa-swap/milestone-4.md, sections 4 and 9):
# which files of the four scripting crates do not build on Boa yet. Six `cargo check` runs, each
# writing its messages as JSON to the output directory, with the time and memory of each:
#
#   sb         servo-script-bindings with every web feature, on Boa
#   webcrypto  servo-script-webcrypto on Boa
#   webgpu     servo-script-webgpu on Boa
#   scriptA    servo-script on Boa with the web features, without script_webcrypto and script_webgpu
#   scriptmin  servo-script on Boa with no web feature
#   scriptsm   scriptA's command on SpiderMonkey: the errors that leaving out script_webcrypto causes
#              by itself, to subtract
#
# It edits the checkout (`script_on_boa.py manifests` and `stand-ins`, both for the measurement only)
# and restores every file it edited at the end, so run it in a checkout that you do not edit at the
# same time, such as the team's build container. Usage, from the root of a checkout that has built
# the workspace once:
#
#     docs/design/boa-swap/measure/script_on_boa.sh <output directory>
#     python3 docs/design/boa-swap/measure/script_on_boa.py report . \
#         <output directory>/sb.json <output directory>/webcrypto.json \
#         <output directory>/webgpu.json <output directory>/scriptA.json --files
#
# `cargo check` exits with 101 for the crates that do not build, as it must; the log says so.

set -u
OUT_DIR=${1:?usage: script_on_boa.sh <output directory>}
mkdir -p "$OUT_DIR"
M=docs/design/boa-swap/measure/script_on_boa.py
FILES="Cargo.toml Cargo.lock components/script/Cargo.toml components/script_webcrypto/Cargo.toml components/script_webgpu/Cargo.toml components/script_bindings/trace.rs preck/js/src/boa/typedarray.rs"
LOG=$OUT_DIR/log.txt
echo "start $(date -Is) head $(git rev-parse HEAD) load $(cut -d' ' -f1-3 /proc/loadavg)" > "$LOG"

run() { # label, then the arguments of cargo check
    local label=$1
    shift
    echo "== $label start $(date -Is) load $(cut -d' ' -f1-3 /proc/loadavg)" >> "$LOG"
    /usr/bin/time -v -o "$OUT_DIR/time-$label.txt" cargo check --message-format=json "$@" \
        > "$OUT_DIR/$label.json" 2> "$OUT_DIR/$label.err"
    echo "== $label exit $? end $(date -Is)" >> "$LOG"
    grep -E 'Elapsed|Maximum resident' "$OUT_DIR/time-$label.txt" >> "$LOG"
    tail -n 1 "$OUT_DIR/$label.err" >> "$LOG"
}

python3 $M stand-ins . >> "$LOG" 2>&1

# 1. script_bindings with every web feature.
run sb --locked -p servo-script-bindings --no-default-features \
    --features boa,subtlecrypto,webgpu,webgl,webxr,gamepad,devtools

# 2. The two crates beside script, the engine handed down by the rewritten manifests.
python3 $M manifests . >> "$LOG" 2>&1
run webcrypto --locked -p servo-script-webcrypto --no-default-features --features boa,subtlecrypto
run webgpu --locked -p servo-script-webgpu --no-default-features --features boa

# 3. script without script_webcrypto and script_webgpu, so that it is reached whatever they do.
git checkout -- Cargo.toml components/script/Cargo.toml components/script_webcrypto/Cargo.toml \
    components/script_webgpu/Cargo.toml
python3 $M manifests . --without-webcrypto >> "$LOG" 2>&1
run scriptA --offline --keep-going -p servo-script --no-default-features \
    --features boa,brotli-compression-stream,webgl,webxr,gamepad,devtools
run scriptmin --offline --keep-going -p servo-script --no-default-features --features boa
run scriptsm --offline --keep-going -p servo-script --no-default-features \
    --features spidermonkey,brotli-compression-stream,webgl,webxr,gamepad,devtools

# shellcheck disable=SC2086
git checkout -- $FILES
git status --short | grep -v '^??' >> "$LOG"
echo "end $(date -Is)" >> "$LOG"
