#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Runs Test262 with Boa's own tester against Boa at the pin of decision record
# 0003, and prints the totals. See docs/design/boa-swap/test262.md.
#
# Usage: run_test262.sh <work directory> <variant>
#
# Variants:
#   published              what Boa's own CI runs: the tester's default features
#   published-no-annex-b   the same without `annex-b`
#   ours                   the features of decision record 0003, section 6
#   ours-no-annex-b        the same without `annex-b`
#   ours-intl              `ours` with `Intl` (`boa_engine/intl_bundled`), as the fork builds it since issue 516
#
# Environment:
#   BOA_REPOSITORY   where to clone Boa from (default: Boa's own repository,
#                    read only). Point it at our fork once there is one.
#   BOA_REF          the tag or branch to clone (default: v0.22)
#   BOA_COMMIT       the commit that has to be checked out
#                    (default: 337a3668a0dc86dd401ea20906e782249a64a228)
#
# It clones Boa and, through Boa's tester, Test262 (at the commit that
# `test262_config.toml` names) into the work directory, and builds there. It
# touches nothing else and installs nothing: it needs `git` and a Rust
# toolchain of 1.91 or later. It uses at most 8 build jobs.
#
# The Rust toolchain matters: Boa's `toLowerCase` and `toUpperCase` use the
# Unicode tables of the Rust standard library, so a toolchain with newer
# tables fails one test (staging/sm/String/string-upper-lower-mapping) that
# Boa's published figures pass. By default the script uses the toolchain that
# rust-toolchain.toml at the root of this repository pins, which is also the
# one the browser is built with. Set RUSTUP_TOOLCHAIN to choose another.

set -o errexit
set -o nounset
set -o pipefail

root=$(cd "$(dirname "${0}")/../../../.." && pwd)

if [[ "$#" -ne 2 ]]; then
    awk 'NR >= 9 { if (!/^#/) exit; sub(/^# ?/, ""); print }' "${0}" >&2
    exit 2
fi
work=${1}
variant=${2}

repository=${BOA_REPOSITORY:-https://github.com/boa-dev/boa.git}
ref=${BOA_REF:-v0.22}
pin=${BOA_COMMIT:-337a3668a0dc86dd401ea20906e782249a64a228}

case "${variant}" in
    published)
        flags=()
        patched=no
        ;;
    published-no-annex-b)
        flags=(--no-default-features --features boa_engine/intl_bundled,boa_engine/experimental)
        patched=no
        ;;
    ours)
        flags=(--no-default-features --features annex-b,boa_engine/xsum)
        patched=yes
        ;;
    ours-intl)
        flags=(--no-default-features --features annex-b,boa_engine/xsum,boa_engine/intl_bundled)
        patched=yes
        ;;
    ours-no-annex-b)
        flags=(--no-default-features --features boa_engine/xsum)
        patched=yes
        ;;
    *)
        echo "unknown variant '${variant}'" >&2
        exit 2
        ;;
esac

mkdir -p "${work}"
cd "${work}"
work=${PWD}

# Use the toolchain this repository pins (rust-toolchain.toml), unless the
# caller has chosen one. Boa builds with it, and it gives the figures below.
if [[ -z "${RUSTUP_TOOLCHAIN:-}" ]]; then
    channel=$(grep '^channel' "${root}/rust-toolchain.toml" | cut -d '"' -f 2)
    if [[ -n "${channel}" ]]; then
        export RUSTUP_TOOLCHAIN=${channel}
    fi
fi

if [[ ! -d boa/.git ]]; then
    git clone --depth 1 --branch "${ref}" "${repository}" boa
fi
cd boa
got=$(git rev-parse HEAD)
if [[ "${got}" != "${pin}" ]]; then
    echo "Boa is at ${got}, not at the pin ${pin}" >&2
    exit 1
fi

# Boa's tester takes `boa_runtime` with its default features, and those switch
# on `temporal`. Our feature set has no Temporal, so for our variants the
# workspace entry of `boa_runtime` is changed to leave its defaults off. This
# is the only change, it is in a manifest, and it changes no source file.
runtime_line='boa_runtime = { version = "~0.22.0", path = "core/runtime" }'
if [[ "${patched}" == yes ]]; then
    if grep --quiet --line-regexp --fixed-strings "${runtime_line}" Cargo.toml; then
        sed 's|^boa_runtime = { version = "~0.22.0", path = "core/runtime" }|boa_runtime = { version = "~0.22.0", path = "core/runtime", default-features = false }|' Cargo.toml > Cargo.toml.new
        mv Cargo.toml.new Cargo.toml
    fi
else
    git checkout --quiet -- Cargo.toml
fi
git diff --stat

echo "toolchain: $(cargo --version), $(rustc --version)"
build_start=$(date +%s)
cargo build --locked --release -j 8 -p boa_tester ${flags[@]+"${flags[@]}"}
build_end=$(date +%s)

results="${work}/results-${variant}"
rm -rf "${results}"
mkdir -p "${results}"
run_start=$(date +%s)
status=0
"${CARGO_TARGET_DIR:-target}/release/boa_tester" run -v -o "${results}" > "${results}.log" 2>&1 || status=$?
run_end=$(date +%s)
tail -7 "${results}.log"
if [[ "${status}" -ne 0 ]]; then
    echo "the tester exited with status ${status}" >&2
fi

echo "variant: ${variant}"
echo "features: ${flags[*]:-none given, so the default features of the tester}"
echo "build: $((build_end - build_start)) s"
echo "test run: $((run_end - run_start)) s (the first run in a work directory also clones Test262)"
echo "results: ${results}/latest.json"
