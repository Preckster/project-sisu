<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The HarfBuzz side of `preck-shaping-check`

This crate is a measuring tool, and **it is not part of the browser**. Until issue #70 the HarfBuzz parts lived in `preck/shaping-check` behind a feature called `harfbuzz`. They were moved here so that `cargo tree` for the browser's workspace lists no `harfbuzz-sys` (the plan, `docs/design/shaping-harfrust.md`, step 5). The `[workspace]` table in `Cargo.toml` keeps this crate out of the root workspace, so the root `Cargo.lock` has no entry for it. Its own `Cargo.lock` is kept next to it, so that a run is repeatable.

What is here:

| File | What |
| --- | --- |
| `src/lib.rs` | `shape_with_harfbuzz`, `harfbuzz_version` and `HarfbuzzShaper`: the same cases and workloads as `preck-shaping-check`, shaped through `harfbuzz-sys` 0.8 (HarfBuzz 8.4.0, built from the copy the crate carries). The `unsafe` FFI is here, with its reasons in the comments. |
| `src/bin/compare.rs` | `preck-shaping-compare`: prints, for each case, whether HarfBuzz and HarfRust agree; with `--golden` it prints the golden file. |
| `src/bin/bench.rs` | `preck-shaping-bench`: times HarfRust and HarfBuzz on the same texts (`../../speed.md`). |
| `tests/golden.rs` | Checks `preck/shaping-check/golden/harfbuzz.txt` against a live HarfBuzz. |

Run them from this directory. A C++ compiler is needed, because `harfbuzz-sys` builds HarfBuzz from source. The build goes to `target/harfbuzz-side` at the root of the repository (`.cargo/config.toml` here), not to a `target` next to this file, because `./mach test-tidy` would fail on the files in one. Nothing in the browser's checks runs these programs.

```sh
cargo test                                         # the golden file against a live HarfBuzz
cargo run --bin preck-shaping-compare              # the table; "0 of 21 cases differ"
cargo run -q --bin preck-shaping-compare -- --golden > ../../../../../preck/shaping-check/golden/harfbuzz.txt   # record again
cargo build --release --bin preck-shaping-bench    # the speed measure; a debug build says nothing about speed
```

The scripts and C programs in `..` (`hbtest/`, `run_page.sh`, `keep_binary.sh` and the others) are the record of how issues #67 and #69 were measured. Those that build servoshell with `--features harfbuzz` or set `--pref fonts_shaping_backend=harfbuzz` or `compare` no longer work on a tree after issue #70, because the back end is gone; use a commit before it to repeat them. The C programs in `hbtest/` (`hbtest.c`, `hbbench.c`) build HarfBuzz from release tarballs and have nothing to do with the browser's build.
