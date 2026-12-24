#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Adds up times on the clock (issue #561, step 6).

Usage: clock.py check-elsewhere-clock.tsv

For each number of cores and each time: every run's sum over the sites against "off" in the same run, and on how many
sites the median is shorter or longer than with "off".
"""

import statistics
import sys

NAMES = ("fcp", "dcl", "load")


def main() -> None:
    with open(sys.argv[1], encoding="utf-8") as handle:
        rows = [line.rstrip("\n").split("\t") for line in handle][1:]
    times: dict[tuple[str, str, int, str, str], float] = {}
    for cores, run, site, config, *values in rows:
        for name, value in zip(NAMES, values):
            if value:
                times[cores, name, int(run), site, config] = float(value)
    configs = list(dict.fromkeys(row[3] for row in rows))
    runs = sorted({int(row[1]) for row in rows})
    sites = sorted({row[2] for row in rows})
    for cores in dict.fromkeys(row[0] for row in rows):
        for name in NAMES:
            sums: dict[str, list[float]] = {config: [] for config in configs}
            for run in runs:
                whole = [site for site in sites if all((cores, name, run, site, one) in times for one in configs)]
                for config in configs:
                    sums[config].append(sum(times[cores, name, run, site, config] for site in whole))
            seconds = " ".join(f"{value / 1000:.1f}" for value in sums["off"])
            print(f"\n{cores} cores, {name}; off, seconds per run: {seconds}")
            for config in configs:
                if config == "off":
                    continue
                ratios = [one / off for one, off in zip(sums[config], sums["off"])]
                per_site = []
                for site in sites:
                    medians = [
                        statistics.median(times[key] for run in runs if (key := (cores, name, run, site, one)) in times)
                        for one in (config, "off")
                    ]
                    per_site.append(medians[0] / medians[1])
                shorter = sum(ratio < 1 for ratio in per_site)
                print(
                    f"  {config:7} median {statistics.median(ratios):.3f} ({min(ratios):.3f} to {max(ratios):.3f}), "
                    f"{shorter} of {len(sites)} sites shorter"
                )


if __name__ == "__main__":
    main()
