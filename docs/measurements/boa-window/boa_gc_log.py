#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Has Boa's collector print how long each collection took, when BOA_GC_LOG is set (issue #1871).

Usage: boa_gc_log.py on|off

SpiderMonkey prints this itself (JS_GC_PROFILE); Boa does not. So that no other build pays for it, the few
lines are put into Cargo's checkout of our Boa for the measured build and taken out again after it. Run
`cargo fetch` first.
"""

import os
import sys
import tomllib
from pathlib import Path

ANCHOR = "    fn collect(gc: &mut BoaGc) {\n"
ADDED = """        struct Timed(std::time::Instant);
        impl Drop for Timed {
            fn drop(&mut self) {
                if std::env::var_os("BOA_GC_LOG").is_some() {
                    eprintln!("BOAGC {:.3}", self.0.elapsed().as_secs_f64() * 1000.0);
                }
            }
        }
        let _timed = Timed(std::time::Instant::now());
"""


def main() -> None:
    if sys.argv[1:] not in (["on"], ["off"]):
        sys.exit(__doc__)
    root = Path(__file__).resolve().parents[3]
    with open(root / "Cargo.toml", "rb") as handle:
        revision = tomllib.load(handle)["workspace"]["dependencies"]["boa_gc"]["rev"]
    home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    found = list(home.glob(f"git/checkouts/boa-*/{revision[:7]}/core/gc/src/lib.rs"))
    if not found:
        sys.exit(f"boa_gc_log.py: no checkout of Boa at {revision} under {home}: run cargo fetch")
    for source in found:
        text = source.read_text(encoding="utf-8").replace(ADDED, "")
        if text.count(ANCHOR) != 1:
            sys.exit(f"boa_gc_log.py: {source} has not the one `fn collect` that this expects")
        if sys.argv[1] == "on":
            text = text.replace(ANCHOR, ANCHOR + ADDED)
        source.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
