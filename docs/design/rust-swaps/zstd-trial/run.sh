#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Runs the trial as a job by hand (docs/checks.md, "Jobs by hand") on Linux, in four parts: the first
# measures and damages frames, the others fuzz. The results are in docs/design/rust-swaps.md.

set -o errexit
set -o nounset
set -o pipefail

FILES=(
    "${PWD}/resources/resource_protocol/license.html"
    "${PWD}/docs/checks.md"
    "${PWD}/Cargo.lock"
    "${PWD}/tests/wpt/tests/tools/third_party/pdf_js/pdf.worker.js"
    "${PWD}/tests/wpt/tests/svg/embedded/image-large-bitmap.svg"
    "${PWD}/tests/wpt/tests/wasm/core/js/f32.wast.js"
)
DURATION=1500

cd docs/design/rust-swaps/zstd-trial
cargo build --release
TRIAL="${PWD}/target/release/zstd-trial"

if [[ "${JOB_PART}" == 1 ]]; then
    NOISE="${PWD}/target/noise.bin"
    head -c 2000000 /dev/urandom > "${NOISE}"
    "${TRIAL}" check "${FILES[@]}" "${NOISE}" | tee "${JOB_RESULTS}/check.txt"
    "${TRIAL}" memory | tee "${JOB_RESULTS}/memory.txt"
    "${TRIAL}" speed "${FILES[@]}" "${NOISE}" | tee "${JOB_RESULTS}/speed.txt"
    "${TRIAL}" why 120 2 "${FILES[@]}" | tee "${JOB_RESULTS}/why.txt"
    "${TRIAL}" damage 600 3 "${FILES[@]}" | tee "${JOB_RESULTS}/damage.txt"
    exit 0
fi

case "${JOB_PART}" in
    2) CANDIDATES=(mzstd) ;;
    3) CANDIDATES=(zrip) ;;
    *) CANDIDATES=(ruzstd structured) ;;
esac
rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --version 0.13.2 --locked
for CANDIDATE in "${CANDIDATES[@]}"; do
    CORPUS="${PWD}/target/corpus-${CANDIDATE}"
    LOG="${JOB_RESULTS}/fuzz-${CANDIDATE}.txt"
    mkdir -p "${CORPUS}"
    "${TRIAL}" seeds "${CORPUS}" "${FILES[@]}"
    # A find ends the fuzzer with an error. The input is kept, and the next candidate still has its turn.
    TRIAL_DECODER="${CANDIDATE}" cargo +nightly fuzz run compare "${CORPUS}" -- \
        "-max_total_time=$((DURATION / ${#CANDIDATES[@]}))" -max_len=65536 -timeout=10 -rss_limit_mb=2048 \
        > "${LOG}" 2>&1 || echo "${CANDIDATE}: a find, or the fuzzer did not start"
    tail -n 40 "${LOG}"
done
if [[ -d fuzz/artifacts ]]; then
    cp -r fuzz/artifacts "${JOB_RESULTS}/"
fi
