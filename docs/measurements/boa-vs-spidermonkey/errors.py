#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Which errors the scripts gave, per engine configuration: how the shim and the report's list of gaps were made.

Usage: errors.py OUT_DIR [--top N]

Reads OUT_DIR/raw/matrix-*.tsv, which holds the first line of each error. Prints, for every
configuration, how many files ended `ok`, `threw` and `aborted`, the commonest kinds of error,
and, for Boa, the commonest messages of the files that were `ok` on both SpiderMonkey
configurations and not `ok` on Boa (the "Boa gaps"). Messages can name things of the page, so this
output is for the person who runs it and is not committed; the report quotes only messages of
the engine itself ("X is not defined" for a name the platform provides, "not a constructor").
"""

import collections
import glob
import re
import sys


def message(error: str) -> str:
    """The error without the place it happened at, and with names of the page's own variables kept."""
    error = re.sub(r"\s*\(.*", "", error)
    return error[:100]


def main() -> None:
    args = sys.argv[1:]
    top = 40
    if "--top" in args:
        index = args.index("--top")
        top = int(args[index + 1])
        del args[index : index + 2]
    if len(args) != 1:
        sys.exit(__doc__)
    rows: dict[tuple[str, str, str, str], tuple[str, str]] = {}
    for path in sorted(glob.glob(f"{args[0]}/raw/matrix-*.tsv")):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                fields = line.rstrip("\n").split("\t")
                if len(fields) < 8 or fields[3] in ("engine", "process"):
                    continue
                run, config, position, name, outcome = fields[:5]
                rows[(run, config, position, name)] = (outcome, fields[7])
    configs = sorted({key[1] for key in rows})
    for config in configs:
        mine = {key: value for key, value in rows.items() if key[1] == config}
        outcomes = collections.Counter(outcome for outcome, _ in mine.values())
        kinds = collections.Counter(message(error).split(":")[0] for outcome, error in mine.values() if outcome != "ok")
        print(f"== {config}: {dict(outcomes)}")
        print("   kinds:", dict(kinds.most_common(8)))
    print("== Boa gaps: not ok on Boa, ok on both SpiderMonkey configurations")
    counts: collections.Counter = collections.Counter()
    sites: dict[str, set[str]] = collections.defaultdict(set)
    counted: set[tuple[str, str]] = set()
    for (run, config, position, name), (outcome, error) in sorted(rows.items()):
        if config != "boa" or outcome == "ok" or (position, name) in counted:
            continue
        if all(rows.get((run, other, position, name), ("", ""))[0] == "ok" for other in ("sm-jit", "sm-nojit")):
            counted.add((position, name))  # one count per file, however many runs there were
            text = outcome + ": " + message(error)
            counts[text] += 1
            sites[text].add(position)
    for text, count in counts.most_common(top):
        print(f"{count:5} files {len(sites[text]):4} sites  {text}")
    print("== Not ok on all three: the commonest messages on SpiderMonkey, no JIT (names the shim lacks)")
    both = collections.Counter()
    for (run, config, position, name), (outcome, error) in rows.items():
        if config == "sm-nojit" and outcome != "ok":
            both[message(error)] += 1
    for text, count in both.most_common(top):
        print(f"{count:5}  {text}")


if __name__ == "__main__":
    main()
