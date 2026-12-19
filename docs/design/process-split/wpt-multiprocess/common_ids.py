# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""The test ids that are in every one of several digests.

Usage: python3 common_ids.py IDS DIGEST [DIGEST ...] > common-ids.txt

IDS is the list of the 63,968 test ids of the default selection (one id for each line). A run in which a slice was killed
(#357: the build slot's memory limit) has no result for the tests of that slice; the ids that are in the digests of all
the runs are the tests that can be compared across them. Prints them, in the order of IDS, and on standard error the
number of ids and the number kept. A digest may be compressed (`.xz`).
"""

import json
import lzma
import sys


def tests_of(path: str) -> set[str]:
    opener = lzma.open if path.endswith(".xz") else open
    found: set[str] = set()
    with opener(path, "rt", encoding="utf-8", errors="replace") as handle:
        for line in handle:
            if line.startswith('{"action":"test_result"'):
                found.add(json.loads(line)["test"])
    return found


def main(arguments: list[str]) -> int:
    if len(arguments) < 2:
        sys.stderr.write(__doc__ or "")
        return 2
    with open(arguments[0], encoding="utf-8") as handle:
        ids = [line.strip() for line in handle if line.strip()]
    sets = [tests_of(path) for path in arguments[1:]]
    keep = [test for test in ids if all(test in found for found in sets)]
    for test in keep:
        print(test)
    print(len(ids), len(keep), file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
