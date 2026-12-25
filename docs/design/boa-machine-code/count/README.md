<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The count behind section 1 of boa-machine-code.md

Two measurements of the same scripts, put together: a counter in Boa says how much runs in hot code, and Callgrind says in which functions the instructions are.

| File | What it does |
| --- | --- |
| `heat.rs`, `patch_heat.py` | The counter, and the script that puts it into a checkout of Boa and into `preck/js-measure`. Not for a merge |
| `in_place_of_valgrind.sh` | Runs the program with the counter where a script would start Valgrind |
| `heat_sum.py` | The table "Which code is hot" |
| `bound.py` | The six groups (their rules are `GROUPS`) and the limits for a first visit |
| `kernels_apart.py`, `loops.py` | The six hot loops, each in a process of its own, and their table |
| `callgrind.py` | Reads Callgrind's files, for the others |
| `results/` | What `heat_sum.py`, `bound.py` and `loops.py` printed on 24 December 2026 |

## The build that was counted

The fork's `8a98813e` with three topics merged into it, in this order: `9fae1d76` (`late-parse-switch`), `e5443e7e` (`lean-calls`) and `ea2cacfc` (`plain-get`). The merge itself (`c7fce1a4`) was local and is not in the public fork. The four commits are, all of them in `preck-0.22`, and merging them again gives exactly the same files. `patch_heat.py` also fits `preck-0.22` at `5676058b`, of the evening of that day; that build was not made.

## Again

From the top of the repository. `BOA` is a checkout of the fork, `RECORDING` a recording of the heavy sites as [`bench.py`](../../../measurements/boa-speed/bench.py) wants it. The scripts of the sites belong to others and are not in the repository, so a new recording gives slightly different figures, and needs a `frozen.tsv` of its own (`bench.py freeze`).

```sh
COUNT=docs/design/boa-machine-code/count
build() {
    cargo build --release -p preck-js-measure --no-default-features --features boa \
        --config "patch.'https://github.com/Preckster/boa'.boa_engine.path='$BOA/core/engine'" \
        --config "patch.'https://github.com/Preckster/boa'.boa_gc.path='$BOA/core/gc'"
}
sites() {
    python3 docs/measurements/boa-speed/bench.py run "$RECORDING" docs/measurements/compatibility-target-sites.csv \
        --label "$1" --runs 0 --count-runs 1 --no-kernels --first-only --keep-profiles "out/$1" --builds "$1=out/$1-program"
}
mkdir -p out

# Callgrind, on the build without the counter. The names of the functions need debug information.
CARGO_PROFILE_RELEASE_DEBUG=1 build && cp target/release/preck-js-measure out/profile-program
sites profile
python3 $COUNT/kernels_apart.py out/profile-program out/loops-profile

# The counter.
python3 $COUNT/patch_heat.py "$BOA" . && build && cp target/release/preck-js-measure out/heat-program
export VALGRIND=$PWD/$COUNT/in_place_of_valgrind.sh
sites heat
python3 $COUNT/kernels_apart.py out/heat-program out/loops-heat

python3 $COUNT/heat_sum.py out/heat/*
python3 $COUNT/bound.py out/profile/* -- out/heat/*
python3 $COUNT/loops.py out/loops-profile out/loops-heat
```

Afterwards, `git checkout preck/js-measure` takes the counter out of the browser's checkout again.
