#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Summarises the output of preck-shaping-bench and hbbench.

Usage: bench_summary.py PASS.tsv...

Each file is one pass: the lines of `preck-shaping-bench` and of two `hbbench`
programs (see `speed.md`). A line is tab separated: label, library, mode,
text, group, rep, nanoseconds per call, glyphs, characters. The label starts
with `rust-bin` for the programs that carry HarfBuzz through `harfbuzz-sys`
and with `tarball` for the ones built from a release tarball.

Four subjects are compared:

    harfrust            HarfRust, from preck-shaping-bench
    sys-8.4.0           the HarfBuzz of harfbuzz-sys, from preck-shaping-bench
    tarball-8.4.0       HarfBuzz 8.4.0 built from its release tarball
    tarball-15.2.0      HarfBuzz 15.2.0 built from its release tarball

For every subject, mode, text and pass the median of the samples is taken (a
sample is the mean of about 100 ms of calls). The figure for a text is the
median of its pass medians; its spread is the smallest and largest pass
median. A group's total is the sum of the figures of its texts, and the
ratio is HarfRust's total over the other subject's (above 1 means HarfRust is
slower). The ratio of each pass is worked out on its own, to give the spread of the
ratio.
"""

import collections
import statistics
import sys

SUBJECTS = ["harfrust", "sys-8.4.0", "tarball-8.4.0", "tarball-15.2.0"]


def subject_of(label: str, library: str) -> str:
    if library == "harfrust":
        return "harfrust"
    version = library.removeprefix("harfbuzz-")
    return ("sys-" if label.startswith("rust-bin") else "tarball-") + version


def load(
    paths: list[str],
) -> tuple[
    dict[tuple[str, str, str], dict[int, float]],
    dict[str, tuple[str, int]],
    dict[str, set[tuple[str, int]]],
    int,
]:
    # medians[(subject, mode, text)][pass] = median ns
    samples = collections.defaultdict(list)
    info = {}  # text -> (group, characters)
    glyphs = collections.defaultdict(set)  # text -> {(subject, glyph count)}
    for number, path in enumerate(paths):
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                if line.startswith("#") or not line.strip():
                    continue
                label, library, mode, text, group, _rep, ns, count, characters = line.rstrip("\n").split("\t")
                subject = subject_of(label, library)
                samples[(subject, mode, text, number)].append(float(ns))
                info[text] = (group, int(characters))
                glyphs[text].add((subject, int(count)))
    for number, path in enumerate(paths):
        present = {subject for (subject, _mode, _text, n) in samples if n == number}
        missing = [name for name in SUBJECTS if name not in present]
        if missing:
            sys.exit(
                f"{path}: no lines for {', '.join(missing)}; "
                "a pass is the output of the three programs of step 2 in speed.md, section 5"
            )
    medians = collections.defaultdict(dict)
    for (subject, mode, text, number), values in samples.items():
        medians[(subject, mode, text)][number] = statistics.median(values)
    return medians, info, glyphs, len(paths)


def main() -> None:
    medians, info, glyphs, passes = load(sys.argv[1:])
    texts = list(info)
    print(f"{passes} passes; every figure is the median over the passes of the median of 7 samples of about 100 ms.\n")

    modes = sorted({mode for (_s, mode, _t) in medians}, key=["warm", "cold", "plan"].index)
    for mode in modes:
        print(f"### {mode}: ns for one call\n")
        print(
            "| text | group | chars | HarfRust | HarfBuzz 8.4.0 (harfbuzz-sys) | HarfBuzz 8.4.0 (tarball) | HarfBuzz 15.2.0 (tarball) | HarfRust / 8.4.0 | HarfRust / 15.2.0 |"
        )
        print("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |")
        for text in texts:
            figures = {s: statistics.median(medians[(s, mode, text)].values()) for s in SUBJECTS}
            group, characters = info[text]
            print(
                f"| {text} | {group} | {characters} | "
                + " | ".join(f"{figures[s]:,.0f}" for s in SUBJECTS)
                + f" | {figures['harfrust'] / figures['sys-8.4.0']:.2f} | {figures['harfrust'] / figures['tarball-15.2.0']:.2f} |"
            )
        print()

        print(f"### {mode}: totals and the ratio of HarfRust to each HarfBuzz\n")
        print("| group | HarfRust (ns) | vs 8.4.0 (harfbuzz-sys) | vs 8.4.0 (tarball) | vs 15.2.0 (tarball) |")
        print("| --- | ---: | --- | --- | --- |")
        for group in ("short", "long", "all"):
            members = [t for t in texts if group == "all" or info[t][0] == group]

            def total(subject: str, number: int | None = None) -> float:
                if number is None:
                    return sum(statistics.median(medians[(subject, mode, t)].values()) for t in members)
                return sum(medians[(subject, mode, t)][number] for t in members)

            cells = []
            for other in ("sys-8.4.0", "tarball-8.4.0", "tarball-15.2.0"):
                ratio = total("harfrust") / total(other)
                per_pass = [total("harfrust", n) / total(other, n) for n in range(passes)]
                cells.append(
                    f"{ratio:.3f} ({(ratio - 1) * 100:+.1f}%; passes {min(per_pass):.3f} to {max(per_pass):.3f})"
                )
            print(f"| {group} | {total('harfrust'):,.0f} | " + " | ".join(cells) + " |")
        print()

    different = {t: sorted(c) for t, c in glyphs.items() if len({n for _s, n in c}) > 1}
    print("Texts whose glyph count differs between subjects:", different if different else "none")


if __name__ == "__main__":
    main()
