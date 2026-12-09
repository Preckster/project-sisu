# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Compares the lock file of the probe with the lock file of the browser.

Usage: python3 lock_compare.py <browser Cargo.lock> <probe Cargo.lock>

For every package the probe needs (Boa and Wasmtime with the features the
probe switches on, and everything below them) it says whether the browser
already has it, has it at another version that Cargo would unify, or would
get a second copy of it.
"""

import collections
import re
import sys

PACKAGE = re.compile(r'\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"')


def packages(path: str) -> dict[str, set[str]]:
    found: dict[str, set[str]] = collections.defaultdict(set)
    with open(path, encoding="utf-8") as file:
        for name, version in PACKAGE.findall(file.read()):
            found[name].add(version)
    return found


def compatible_line(version: str) -> str:
    """The part of a version that Cargo treats as the compatibility line."""
    parts = version.split(".")
    if parts[0] != "0":
        return parts[0]
    if len(parts) > 1 and parts[1] != "0":
        return "0." + parts[1]
    return version


def main(browser_lock: str, probe_lock: str) -> None:
    browser, probe = packages(browser_lock), packages(probe_lock)
    probe.pop("boa-probe", None)
    same: list[str] = []
    new: list[str] = []
    unified: list[str] = []
    second: list[str] = []
    for name, versions in sorted(probe.items()):
        for version in sorted(versions):
            have = ", ".join(sorted(browser.get(name, ())))
            if name not in browser:
                new.append(f"{name} {version}")
            elif version in browser[name]:
                same.append(f"{name} {version}")
            elif any(compatible_line(version) == compatible_line(other) for other in browser[name]):
                unified.append(f"{name} {version} (browser has {have})")
            else:
                second.append(f"{name} {version} (browser has {have})")

    print(f"packages in the browser's lock file: {sum(len(v) for v in browser.values())}")
    print(f"packages the probe needs: {len(same) + len(new) + len(unified) + len(second)}")
    print(f"  in the browser's lock file at the same version: {len(same)}")
    print(f"  same name, compatible version (Cargo would unify them): {len(unified)}")
    print(f"  same name, incompatible version (a second copy): {len(second)}")
    print(f"  not in the browser's lock file: {len(new)}")
    print("\nSecond copies:")
    for line in second:
        print("  " + line)
    print("\nNew packages:")
    print("  " + ", ".join(new))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
