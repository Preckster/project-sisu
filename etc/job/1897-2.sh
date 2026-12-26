#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# The Boa fork's pull request 139 against the branch it goes into.
# Part 1: the instructions of each kernel, built as the browser's release is ("ship": fat LTO, one codegen
#         unit) and as Cargo builds a release by default ("release"), with the functions they are spent in.
# Part 2: format, all tests, Clippy, and Test262 before and after.
OUT=$JOB_RESULTS
export RUSTC_WRAPPER=
rustup toolchain install 1.99.1 --profile minimal -c rustfmt -c clippy
export RUSTUP_TOOLCHAIN=1.99.1 CARGO_INCREMENTAL=0
set -o nounset
tree=$PWD
base=d42d3d132aefaa0bdd094df299eddac40636b1de
new=76f904ffa913d441ed44781c2776a515f09e4ad5
git clone -q https://github.com/Preckster/boa.git boa || exit 1
mkdir -p target
for side in before after; do
    commit=$new
    [ "$side" = before ] && commit=$base
    git clone -q "$tree/boa" "$tree/target/names-$side"
    git -C "$tree/target/names-$side" checkout -q -B t262 "$commit" || exit 1
    echo "$side $(git -C "$tree/target/names-$side" rev-parse HEAD)"
done

if [ "$JOB_PART" = 1 ]; then
    { sudo apt-get update -q; sudo apt-get install -y -q valgrind; } > "$OUT/apt.txt" 2>&1
    valgrind --version || exit 1
    for side in before after; do
        dir=$tree/target/bench-$side
        mkdir -p "$dir/src/bin"
        cp "$tree/docs/design/boa-swap/probe/src/bin/bench.rs" "$dir/src/bin/"
        cat > "$dir/Cargo.toml" << EOF
[package]
name = "boa-bench"
version = "0.0.0"
edition = "2024"
publish = false
[workspace]
[dependencies]
boa_engine = { path = "$tree/target/names-$side/core/engine", default-features = false, features = ["annex-b", "float16", "xsum", "intl_bundled"] }
[profile.release]
debug = "line-tables-only"
[profile.ship]
inherits = "release"
lto = "fat"
codegen-units = 1
EOF
        # The same versions of all crates on both sides.
        [ "$side" = after ] && cp "$tree/target/bench-before/Cargo.lock" "$dir/Cargo.lock"
        for profile in ship release; do
            CARGO_TARGET_DIR="$dir/target" cargo build --profile $profile --manifest-path "$dir/Cargo.toml" 2>&1 |
                grep -E '^error|Finished'
        done
    done
    for k in 0 1 2 3 4 5; do
        sed "s/for (var k = 0; k < kernels.length; k++) {\$/for (var k = $k; k < $k + 1; k++) {/" \
            "$tree/docs/design/boa-swap/probe/bench/kernels.js" > "$OUT/kernel-$k.js"
        for profile in ship release; do
            for side in before after; do
                valgrind --tool=cachegrind --cache-sim=no --cachegrind-out-file="$OUT/cg-$k-$profile-$side.out" \
                    "$tree/target/bench-$side/target/$profile/bench" "$OUT/kernel-$k.js" \
                    > "$OUT/cg-$k-$profile-$side.txt" 2>&1 &
            done
        done
        wait
        for profile in ship release; do
            for side in before after; do
                file=$OUT/cg-$k-$profile-$side
                { cg_annotate --no-annotate "$file.out" || cg_annotate --auto=no "$file.out"; } 2>&1 |
                    cut -c1-260 | sed -n '1,150p' > "$file.functions.txt"
                gzip "$file.out"
                echo "$profile $side $(grep -m1 '^BENCH' "$file.txt" | cut -d' ' -f2)" \
                    "$(grep -E 'I +refs' "$file.txt" | sed 's/.*refs: *//; s/,//g')"
            done
        done | tee "$OUT/refs-$k.txt"
        awk '{ if ($2 == "before") b = $NF; else printf "%s %s %+.2f %%\n", $1, $3, ($NF / b - 1) * 100 }' "$OUT/refs-$k.txt"
    done
    echo "end"
    exit 0
fi

features=boa_engine/annex-b,boa_engine/float16,boa_engine/intl_bundled,boa_engine/xsum
cd "$tree/target/names-after" || exit 1
: > rustfmt.toml
cargo fmt -p boa_ast -p boa_engine
git diff > "$OUT/formatted3.diff"
echo "fmt changed: $(git diff --shortstat)"
git checkout -q .
rm -f rustfmt.toml
export CARGO_TARGET_DIR=$tree/target/boa-names
cargo test --no-fail-fast -p boa_ast -p boa_parser -p boa_engine -p regress --features "$features" > "$OUT/tests.log" 2>&1
echo "tests=$?"
grep -E '^test result|FAILED|panicked|^error' "$OUT/tests.log"
cargo clippy --keep-going -p boa_ast -p boa_engine --all-targets --features "$features" -- -D warnings \
    -A clippy::assert_is_empty -A clippy::struct_excessive_bools > "$OUT/clippy.log" 2>&1
echo "clippy=$?"
rm -rf "$CARGO_TARGET_DIR"
unset CARGO_TARGET_DIR
cd "$tree" || exit 1
for side in before after; do
    BOA_REPOSITORY="file://$tree/target/names-$side" BOA_REF=t262 \
        BOA_COMMIT=$(git -C "$tree/target/names-$side" rev-parse HEAD) CARGO_TARGET_DIR=$tree/target/t262 \
        bash docs/design/boa-swap/measure/run_test262.sh "$tree/target/names-t262-$side" ours-intl > "$OUT/t262-$side.txt" 2>&1
    echo "test262 $side: $?"
    tail -n 14 "$OUT/t262-$side.txt"
    cp "$tree/target/names-t262-$side/results-ours-intl/latest.json" "$OUT/t262-$side.json"
done
"$tree/target/t262/release/boa_tester" compare "$OUT/t262-before.json" "$OUT/t262-after.json" 2>&1 | tail -60
echo "end"
