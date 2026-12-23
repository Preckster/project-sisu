#!/usr/bin/env bash

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds the plan's `bench` program against Boa 0.22.0 and runs the six
# kernels on it three times (or $RUNS times). Prints the same lines as
# run_kernels.sh.
#
# Usage, from the root of a checkout, with `cargo` on the path:
#
#     docs/design/boa-swap/measure/bench_boa.sh [pin | defaults | fork | features=<list>]
#
# `pin` (the default) builds Boa as decision record 0003 pins it: default
# features off, `annex-b`, `float16` and `xsum` on. The label is `boa`.
# `defaults` builds it with its default features, as the probe of the plan
# does (those are `float16`, `xsum` and `temporal`). The label is
# `boa-defaults`. `fork` builds the commit of our fork, and the features, that
# the browser has today (the line `boa_engine` of the root `Cargo.toml`); the
# label is `boa-fork`. `features=a,b` builds it with default features off and
# the features a and b on; the label is `boa-a,b`.
#
# It builds a copy of the probe's `bench` program in `target/boa-bench-<mode>`,
# with a manifest of its own, so that the probe's other programs and Wasmtime
# are not built and the probe's manifest is not touched. Except for `fork`,
# Boa comes from crates.io, so the code that runs is upstream's; the package
# `boa_engine` 0.22.0 was published from the commit of the tag `v0.22`.

set -o errexit
set -o nounset
set -o pipefail

mode="${1:-pin}"
case "${mode}" in
    pin)
        label=boa
        dependency='{ version = "=0.22.0", default-features = false, features = ["annex-b", "float16", "xsum"] }'
        ;;
    defaults)
        label=boa-defaults
        dependency='"=0.22.0"'
        ;;
    fork)
        label=boa-fork
        dependency="$(sed -n 's/^boa_engine = //p' Cargo.toml)"
        ;;
    features=*)
        list="${mode#features=}"
        label="boa-${list}"
        quoted="$(printf '%s' "${list}" | sed 's/[^,][^,]*/"&"/g')"
        dependency="{ version = \"=0.22.0\", default-features = false, features = [${quoted}] }"
        mode="$(printf '%s' "${list}" | tr ',' '-')"
        ;;
    *)
        echo "usage: bench_boa.sh [pin | defaults | fork | features=<list>]" >&2
        exit 2
        ;;
esac
scratch="${PWD}/target/boa-bench-${mode}"
mkdir -p "${scratch}/src/bin"
cp docs/design/boa-swap/probe/src/bin/bench.rs "${scratch}/src/bin/bench.rs"
cat > "${scratch}/Cargo.toml" <<EOF
[package]
name = "boa-bench"
version = "0.0.0"
edition = "2024"
publish = false

[workspace]

[dependencies]
boa_engine = ${dependency}

[profile.release]
debug = false
EOF
CARGO_TARGET_DIR="${scratch}/target" cargo build --release --manifest-path "${scratch}/Cargo.toml" >&2
for run in $(seq "${RUNS:-3}"); do
    "${scratch}/target/release/bench" docs/design/boa-swap/probe/bench/kernels.js \
        | sed -n "s/^\(BENCH .*\)/${label} ${run} \1/p"
done
