#!/usr/bin/env bash
# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# The Boa fork's pull request 139: tests at its head, two mutants, and the instructions of each kernel
# before and after.
OUT=$JOB_RESULTS
export RUSTC_WRAPPER=
rustup toolchain install 1.99.1 --profile minimal -c rustfmt -c clippy
command -v valgrind || { sudo apt-get update -q; sudo apt-get install -y -q valgrind; } > "$OUT/apt.txt" 2>&1
valgrind --version
git clone -q https://github.com/Preckster/boa.git boa || exit 1
git -C boa checkout -q 3e66d51f55dab11e36db18b250fd375744dbcfd1 || exit 1
set -o nounset
tree=$PWD
export RUSTUP_TOOLCHAIN=1.99.1 CARGO_INCREMENTAL=0
base=5e356e17
cd boa || exit 1
: > rustfmt.toml
new=$(git rev-parse HEAD)
echo "head $new"
features=boa_engine/annex-b,boa_engine/float16,boa_engine/intl_bundled,boa_engine/xsum
export CARGO_TARGET_DIR=$tree/target/boa-names
new_tests=(-p boa_engine --features "$features" --test names_when_run --test late_global_names)
cargo fmt -p boa_ast -p boa_engine
git diff > "$OUT/formatted2.diff"
echo "fmt changed: $(git diff --shortstat)"
cargo test --no-fail-fast "${new_tests[@]}" > "$OUT/new2.log" 2>&1
echo "new=$?"
grep -E '^error|FAILED|test result|panicked|gives' -A4 "$OUT/new2.log" | head -60
cargo clippy --keep-going -p boa_ast -p boa_engine --all-targets --features "$features" -- -D warnings -A clippy::assert_is_empty -A clippy::struct_excessive_bools > "$OUT/clippy2.log" 2>&1
echo "clippy=$?"
grep -E '^(error|warning)' -A6 "$OUT/clippy2.log" | head -30
mutant() {
    cp "$2" "$OUT/kept.rs"
    sed -i "$3" "$2"
    cmp -s "$2" "$OUT/kept.rs" && echo "mutant $1: NOT APPLIED"
    cargo test --no-fail-fast "${new_tests[@]}" > "$OUT/mutant2-$1.log" 2>&1
    echo "mutant $1: exit $? $(grep -E '^error|^test .*FAILED' "$OUT/mutant2-$1.log" | tr '\n' ' ')"
    cp "$OUT/kept.rs" "$2"
}
mutant compiled-stays core/engine/src/script.rs 's/set_compiled_now(&name, false)/set_compiled_now(\&name, true)/'
mutant loop-trusts-any-const core/ast/src/scope.rs 's/(!scope.is_global()$/(true || !scope.is_global()/'

echo "=== KERNELS"
for side in before after; do
    commit=$new
    [ "$side" = before ] && commit=$base
    rm -rf "$tree/target/names-$side"
    git clone -q "$tree/boa" "$tree/target/names-$side"
    git -C "$tree/target/names-$side" checkout -q "$commit" || exit 1
    dir=$tree/target/names-bench-$side
    mkdir -p "$dir/src/bin"
    cp "$tree/docs/design/boa-swap/probe/src/bin/bench.rs" "$dir/src/bin/"
    printf '[package]\nname="boa-bench"\nversion="0.0.0"\nedition="2024"\npublish=false\n[workspace]\n[dependencies]\nboa_engine={path="%s/core/engine",default-features=false,features=["annex-b","float16","xsum","intl_bundled"]}\n[profile.release]\ndebug=false\n' "$tree/target/names-$side" > "$dir/Cargo.toml"
    CARGO_TARGET_DIR="$dir/target" cargo build -j 8 --release --manifest-path "$dir/Cargo.toml" 2>&1 | grep -E '^error|Finished'
done
for k in 0 1 2 3 4 5; do
    sed "s/for (var k = 0; k < kernels.length; k++) {\$/for (var k = $k; k < $k + 1; k++) {/" "$tree/docs/design/boa-swap/probe/bench/kernels.js" > "$OUT/kernel-$k.js"
    for side in before after; do
        valgrind --tool=cachegrind --cache-sim=no --cachegrind-out-file=/dev/null \
            "$tree/target/names-bench-$side/target/release/bench" "$OUT/kernel-$k.js" > "$OUT/cg-$k-$side.txt" 2>&1 &
    done
    wait
    for side in before after; do
        echo "$side $(grep -m1 '^BENCH' "$OUT/cg-$k-$side.txt" | cut -d' ' -f2) $(grep -E 'I +refs' "$OUT/cg-$k-$side.txt")"
    done
done
echo "end"
