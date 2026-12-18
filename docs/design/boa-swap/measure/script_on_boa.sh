#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# The measurement of milestone 4's document (docs/design/boa-swap/milestone-4.md, sections 4 and 10):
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
# and restores every file it edited when it ends, so run it in a checkout that you do not edit at
# the same time, such as the team's build container. Usage, from the root of a checkout that has
# built the workspace once:
#
#     docs/design/boa-swap/measure/script_on_boa.sh <output directory>
#     python3 docs/design/boa-swap/measure/script_on_boa.py report . \
#         <output directory>/sb.json <output directory>/webcrypto.json \
#         <output directory>/webgpu.json <output directory>/scriptA.json --files
#
# `cargo check` exits with 101 for the crates that do not build, as it must; the log says so, and
# the script goes on.

set -o errexit
set -o nounset
set -o pipefail

out_dir="${1:?usage: script_on_boa.sh <output directory>}"
mkdir -p "${out_dir}"
measure=docs/design/boa-swap/measure/script_on_boa.py
log="${out_dir}/log.txt"
echo "start $(date -Is) head $(git rev-parse HEAD) load $(cut -d' ' -f1-3 /proc/loadavg)" > "${log}"

restore() {
    git checkout -- Cargo.toml Cargo.lock components/script/Cargo.toml \
        components/script_webcrypto/Cargo.toml components/script_webgpu/Cargo.toml \
        components/script_bindings/trace.rs preck/js/src/boa/typedarray.rs
}
trap restore EXIT

run() { # label, then the arguments of cargo check
    local label="${1}"
    shift
    local status=0
    echo "== ${label} start $(date -Is) load $(cut -d' ' -f1-3 /proc/loadavg)" >> "${log}"
    /usr/bin/time -v -o "${out_dir}/time-${label}.txt" cargo check --message-format=json "$@" \
        > "${out_dir}/${label}.json" 2> "${out_dir}/${label}.err" || status=$?
    echo "== ${label} exit ${status} end $(date -Is)" >> "${log}"
    grep -E 'Elapsed|Maximum resident' "${out_dir}/time-${label}.txt" >> "${log}" || true
    tail -n 1 "${out_dir}/${label}.err" >> "${log}"
}

python3 "${measure}" stand-ins . >> "${log}" 2>&1

# 1. script_bindings with every web feature.
run sb --locked -p servo-script-bindings --no-default-features \
    --features boa,subtlecrypto,webgpu,webgl,webxr,gamepad,devtools

# 2. The two crates beside script, the engine handed down by the rewritten manifests.
python3 "${measure}" manifests . >> "${log}" 2>&1
run webcrypto --locked -p servo-script-webcrypto --no-default-features --features boa,subtlecrypto
run webgpu --locked -p servo-script-webgpu --no-default-features --features boa

# 3. script without script_webcrypto and script_webgpu, so that it is reached whatever they do.
git checkout -- Cargo.toml components/script/Cargo.toml components/script_webcrypto/Cargo.toml \
    components/script_webgpu/Cargo.toml
python3 "${measure}" manifests . --without-webcrypto >> "${log}" 2>&1
run scriptA --offline --keep-going -p servo-script --no-default-features \
    --features boa,brotli-compression-stream,webgl,webxr,gamepad,devtools
run scriptmin --offline --keep-going -p servo-script --no-default-features --features boa
run scriptsm --offline --keep-going -p servo-script --no-default-features \
    --features spidermonkey,brotli-compression-stream,webgl,webxr,gamepad,devtools

restore
trap - EXIT
git status --short | grep -v '^??' >> "${log}" || true
echo "end $(date -Is)" >> "${log}"
