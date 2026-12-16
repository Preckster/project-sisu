# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fails when a colour or a size of the browser's window is below what WCAG 2.2 asks.

Usage: python3 etc/ci/check_palette.py [--self-test] [root of the checkout]

The colours and the sizes are in one file, `preck/shell/palette.toml`. The window is built from
that file (`preck/shell/build.rs` writes it out as Rust), and this script reads the same file, so
what is checked is what is drawn (issue #82, docs/design/ux/palette.md). For each of the three
variants (light, dark, high-contrast) it measures:

* every pair of text and background listed in `[text-pairs]`: at least 4.5 to 1 (WCAG 2.2,
  success criterion 1.4.3);
* every pair of a line or a ring and what is next to it, in `[edge-pairs]`: at least 3 to 1 (1.4.11);
* the sizes: a control at least 24 logical pixels high (2.5.8), and a ring at least 2 wide.

It also fails when the file itself is wrong: a colour that is not "#RRGGBB" or "#RRGGBBAA", a
variant that lacks a name the others have, a pair that names nothing, or a colour that no pair
measures (a colour nobody checks is the way for one to slip in). And it reads `[system-colours]`,
the table that says which of Windows' own colours the high-contrast variant takes while a contrast
theme is on, and fails on a pair that Microsoft does not name as one to use together: those are
the pairs that every contrast theme is made to give enough contrast.

`--self-test` changes the file in memory, in the ways listed in the function `self_test`, and
checks that the script fails each time, and that it passes the unchanged file.
"""

import copy
import re
import sys
import tomllib
from pathlib import Path
from typing import Any

FILE = "preck/shell/palette.toml"
VARIANTS = ["light", "dark", "high-contrast"]
TEXT_RATIO = 4.5
EDGE_RATIO = 3.0
# WCAG 2.2, success criterion 2.5.8 (target size, minimum).
MIN_TARGET = 24.0
# The UX direction (docs/design/ux-direction.md, section 8, item 10) asks for 24 at least and
# preferably 32; a smaller one than 32 is said, not failed.
PREFERRED_TARGET = 32.0
# The thickness that the W3C measures a focus outline by (WCAG 2.2, 2.4.13), and the UX direction.
MIN_RING = 2.0

# The Windows colours that the table [system-colours] may name, and the pairs that Microsoft
# says to use together (https://learn.microsoft.com/en-us/windows/apps/design/accessibility/
# high-contrast-themes: "Pair with"). A pair is the same either way round. WindowText is also what
# Microsoft says to use for borders, and GrayText only for what is disabled.
SYSTEM_NAMES = ["Window", "WindowText", "GrayText", "Highlight", "HighlightText"]
SYSTEM_PAIRS = [
    ("WindowText", "Window"),
    ("GrayText", "Window"),
    ("HighlightText", "Highlight"),
]
# Themes that a translucent system colour is laid over, to see that it holds in more than the one
# the variant spells out: (name, Window, WindowText). The last was read on Windows 11 by the
# trial of issue #80 (docs/design/ux/title-bar.md, section 3.3, and its results folder).
SYSTEM_THEMES = [
    ("black", (0, 0, 0), (255, 255, 255)),
    ("white", (255, 255, 255), (0, 0, 0)),
    ("seen on Windows 11", (32, 32, 32), (255, 255, 255)),
]

Rgba = tuple[int, int, int, int]
Rgb = tuple[int, int, int]


def parse_colour(text: Any) -> Rgba | None:
    """Reads "#RRGGBB" or "#RRGGBBAA". Returns None for anything else."""
    if not isinstance(text, str):
        return None
    found = re.fullmatch(r"#([0-9A-Fa-f]{6})([0-9A-Fa-f]{2})?", text)
    if not found:
        return None
    digits = found.group(1)
    alpha = int(found.group(2), 16) if found.group(2) else 255
    return (int(digits[0:2], 16), int(digits[2:4], 16), int(digits[4:6], 16), alpha)


def over(top: Rgba, below: Rgb) -> Rgb:
    """What `top` looks like laid over an opaque colour: Iced mixes the channels as they are."""
    alpha = top[3] / 255
    return (
        round(top[0] * alpha + below[0] * (1 - alpha)),
        round(top[1] * alpha + below[1] * (1 - alpha)),
        round(top[2] * alpha + below[2] * (1 - alpha)),
    )


def luminance(colour: Rgb) -> float:
    """The relative luminance of WCAG 2.2."""

    def channel(value: int) -> float:
        value_f = value / 255
        return value_f / 12.92 if value_f <= 0.03928 else ((value_f + 0.055) / 1.055) ** 2.4

    return 0.2126 * channel(colour[0]) + 0.7152 * channel(colour[1]) + 0.0722 * channel(colour[2])


def ratio(one: Rgb, other: Rgb) -> float:
    """The contrast ratio of two opaque colours. It is not rounded: 4.499 is not 4.5."""
    light, dark = sorted([luminance(one), luminance(other)], reverse=True)
    return (light + 0.05) / (dark + 0.05)


def hex_of(colour: Rgba | Rgb) -> str:
    return "#" + "".join(f"{part:02X}" for part in colour)


def opaque(colour: Rgba, below: Rgb) -> Rgb:
    return colour[:3] if colour[3] == 255 else over(colour, below)  # type: ignore[return-value]


def read(root: Path) -> dict[str, Any]:
    with open(root / FILE, "rb") as handle:
        return tomllib.load(handle)


def structure(data: dict[str, Any]) -> tuple[list[str], dict[str, dict[str, Rgba]]]:
    """Looks at the shape of the file. Returns what is wrong, and the colours of each variant."""
    problems: list[str] = []
    colours: dict[str, dict[str, Rgba]] = {}
    for table in ["sizes", "system-colours", "text-pairs", "edge-pairs", *VARIANTS]:
        if not isinstance(data.get(table), dict) or not data[table]:
            problems.append(f"[{table}] is missing or empty")
    if problems:
        return problems, colours

    roles = list(data["light"].keys())
    for variant in VARIANTS:
        colours[variant] = {}
        for name, text in data[variant].items():
            colour = parse_colour(text)
            if colour is None:
                problems.append(f'[{variant}] {name} = {text!r} is not a colour ("#RRGGBB" or "#RRGGBBAA")')
            else:
                colours[variant][name] = colour
        for name in roles:
            if name not in data[variant]:
                problems.append(f"[{variant}] has no {name}, which [light] has")
        for name in data[variant]:
            if name not in roles:
                problems.append(f"[{variant}] has {name}, which [light] does not have")

    for table in ["text-pairs", "edge-pairs"]:
        for key, names in data[table].items():
            if not (isinstance(names, list) and len(names) in (2, 3) and all(isinstance(n, str) for n in names)):
                problems.append(f"[{table}] {key} must be a list of two or three names")
                continue
            for name in names:
                if name not in roles:
                    problems.append(f"[{table}] {key} names {name}, which is not a colour")

    measured = {name for table in ["text-pairs", "edge-pairs"] for names in data[table].values() for name in names[:2]}
    # A third name is only what lies under the second, so it is not measured by being there.
    for name in roles:
        if name not in measured:
            problems.append(f"{name} is in no pair of [text-pairs] or [edge-pairs], so nothing checks it")
    return problems, colours


def measure(data: dict[str, Any], colours: dict[str, dict[str, Rgba]]) -> tuple[list[str], list[str]]:
    """Measures every pair in every variant. Returns the lines that say what was found, and the failures."""
    lines: list[str] = []
    failures: list[str] = []
    for table, needed in [("text-pairs", TEXT_RATIO), ("edge-pairs", EDGE_RATIO)]:
        for variant in VARIANTS:
            palette = colours[variant]
            for key, names in data[table].items():
                if any(name not in palette for name in names):
                    continue  # `structure` has said so
                first, second = names[0], names[1]
                under = names[2] if len(names) == 3 else None
                background = palette[second]
                if background[3] != 255:
                    if under is None:
                        failures.append(
                            f"{variant}: {key}: {second} is not opaque, and the pair does not say what is under it"
                        )
                        continue
                    base = opaque(palette[under], (0, 0, 0))
                    if palette[under][3] != 255:
                        failures.append(f"{variant}: {key}: {under}, which lies under {second}, is not opaque")
                        continue
                    background_rgb = over(background, base)
                else:
                    background_rgb = background[:3]  # type: ignore[assignment]
                foreground = opaque(palette[first], background_rgb)
                found = ratio(foreground, background_rgb)
                verdict = "ok  " if found >= needed else "FAIL"
                lines.append(
                    f"{verdict} {variant:<13} {key:<34} {first} {hex_of(foreground)} on "
                    f"{second} {hex_of(background_rgb)}: {found:.2f} to 1 (needs {needed})"
                )
                if found < needed:
                    failures.append(
                        f"{variant}: {key}: {first} {hex_of(foreground)} on {second} {hex_of(background_rgb)} "
                        f"is {found:.2f} to 1, and {needed} is needed"
                    )
    return lines, failures


def parse_system(text: Any) -> tuple[str, int] | None:
    """Reads "Name" or "Name@percent": a Windows colour, and how much of it is opaque."""
    if not isinstance(text, str):
        return None
    found = re.fullmatch(r"([A-Za-z]+)(?:@(\d{1,3}))?", text)
    if not found or found.group(1) not in SYSTEM_NAMES:
        return None
    percent = int(found.group(2)) if found.group(2) else 100
    return (found.group(1), percent) if percent <= 100 else None


def system(data: dict[str, Any]) -> tuple[list[str], list[str]]:
    """Looks at the table of Windows' colours. Returns the lines that say what was found, and the failures."""
    lines: list[str] = []
    failures: list[str] = []
    mapping: dict[str, tuple[str, int]] = {}
    roles = list(data["high-contrast"].keys())
    for name, text in data["system-colours"].items():
        parsed = parse_system(text)
        if parsed is None:
            failures.append(
                f"[system-colours] {name} = {text!r} is not one of {', '.join(SYSTEM_NAMES)} (or one with @percent)"
            )
        elif name not in roles:
            failures.append(f"[system-colours] {name} is not a colour of [high-contrast]")
        else:
            mapping[name] = parsed
    for name in roles:
        if name not in data["system-colours"]:
            failures.append(
                f"[system-colours] has no {name}: with a contrast theme on, it would stay at its colour in [high-contrast]"
            )

    for table in ["text-pairs", "edge-pairs"]:
        for key, names in data[table].items():
            first, second = names[0], names[1]
            if first not in mapping or second not in mapping:
                continue
            one, _ = mapping[first]
            other, percent = mapping[second]
            if percent != 100:
                # Laid over what is under it, in each of the themes: see SYSTEM_THEMES.
                if first != "text" or one != "WindowText" or other != "WindowText":
                    failures.append(f"{key}: a translucent {second} is only understood as WindowText under WindowText")
                    continue
                for theme, window, window_text in SYSTEM_THEMES:
                    below = over((*window_text, round(percent * 255 / 100)), window)
                    found = ratio(window_text, below)
                    ok = found >= TEXT_RATIO
                    lines.append(
                        f"{'ok  ' if ok else 'FAIL'} contrast theme  {key:<34} WindowText on WindowText at {percent}% "
                        f"over Window, in the {theme} theme: {found:.2f} to 1 (needs {TEXT_RATIO})"
                    )
                    if not ok:
                        failures.append(
                            f"{key}: in the {theme} theme the selection is {found:.2f} to 1, and {TEXT_RATIO} is needed"
                        )
                continue
            if (one, other) not in SYSTEM_PAIRS and (other, one) not in SYSTEM_PAIRS:
                failures.append(
                    f"{key}: {first} is {one} and {second} is {other} in [system-colours], and Microsoft does not "
                    f"name {one} and {other} as a pair"
                )
            else:
                lines.append(f"ok   contrast theme  {key:<34} {one} with {other}: a pair Microsoft names")
    return lines, failures


def sizes(data: dict[str, Any]) -> tuple[list[str], list[str]]:
    lines: list[str] = []
    failures: list[str] = []
    table = data["sizes"]
    for name, floor, why in [
        ("target", MIN_TARGET, "WCAG 2.2, success criterion 2.5.8"),
        ("ring_width", MIN_RING, "the UX direction and WCAG 2.2, 2.4.13"),
    ]:
        value = table.get(name)
        if not isinstance(value, (int, float)):
            failures.append(f"[sizes] has no number for {name}")
        elif value < floor:
            failures.append(f"[sizes] {name} is {value}, and {why} asks for {floor} at least")
        else:
            lines.append(f"ok   sizes         {name} is {value}, at least {floor} ({why})")
    target = table.get("target")
    if isinstance(target, (int, float)) and MIN_TARGET <= target < PREFERRED_TARGET:
        lines.append(f"note sizes         target is {target}: the UX direction prefers {PREFERRED_TARGET}")
    return lines, failures


def check(data: dict[str, Any]) -> tuple[list[str], list[str]]:
    problems, colours = structure(data)
    if problems:
        return [], problems
    lines, failures = measure(data, colours)
    more_lines, more_failures = system(data)
    size_lines, size_failures = sizes(data)
    return lines + more_lines + size_lines, failures + more_failures + size_failures


def self_test() -> int:
    """Changes the file in memory and checks that each change is noticed."""
    root = Path(__file__).resolve().parents[2]
    data = read(root)
    _, failures = check(data)
    if failures:
        print("check_palette.py --self-test: the file itself fails:\n  " + "\n  ".join(failures))
        return 1

    def changed(change: Any) -> dict[str, Any]:
        copy_of = copy.deepcopy(data)
        change(copy_of)
        return copy_of

    def set_colour(variant: str, name: str, value: str) -> Any:
        return lambda d: d[variant].__setitem__(name, value)

    cases: list[tuple[str, dict[str, Any]]] = [
        ("light text made grey", changed(set_colour("light", "text", "#999999"))),
        ("dark placeholder made dim", changed(set_colour("dark", "placeholder", "#555555"))),
        ("high-contrast disabled text made dim", changed(set_colour("high-contrast", "disabled_text", "#303030"))),
        ("light edge made faint", changed(set_colour("light", "edge", "#D0D0D0"))),
        ("dark ring made as dark as the window", changed(set_colour("dark", "ring", "#2A2A2A"))),
        ("a selection that hides the text", changed(set_colour("light", "selection", "#000000FF"))),
        ("a colour that is not a colour", changed(set_colour("light", "text", "black"))),
        ("a colour missing from a variant", changed(lambda d: d["dark"].pop("ring"))),
        (
            "a colour that no pair measures",
            changed(
                lambda d: [
                    v.__setitem__("spare", "#123456")
                    for v in (d["light"], d["dark"], d["high-contrast"], d["system-colours"])
                ]
            ),
        ),
        ("a pair that names nothing", changed(lambda d: d["text-pairs"].__setitem__("odd", ["text", "nothing"]))),
        ("a control too small to press", changed(lambda d: d["sizes"].__setitem__("target", 20.0))),
        ("a ring too thin", changed(lambda d: d["sizes"].__setitem__("ring_width", 1.0))),
        (
            "text on a hovered button in a colour that is not its pair",
            changed(lambda d: d["system-colours"].__setitem__("button_active_text", "WindowText")),
        ),
        (
            "a Windows colour that Microsoft keeps for links",
            changed(lambda d: d["system-colours"].__setitem__("ring", "Hotlight")),
        ),
        ("a role with no Windows colour", changed(lambda d: d["system-colours"].pop("edge"))),
    ]
    wrong = 0
    for name, case in cases:
        _, failures = check(case)
        if failures:
            print(f"ok    {name}: failed as it should ({failures[0]})")
        else:
            print(f"WRONG {name}: the check passed")
            wrong += 1
    if wrong:
        print(f"check_palette.py --self-test: {wrong} change(s) went unnoticed.")
        return 1
    print("check_palette.py --self-test: the file passes, and every change was noticed.")
    return 0


def main(arguments: list[str]) -> int:
    if "--self-test" in arguments:
        return self_test()
    paths = [argument for argument in arguments if not argument.startswith("-")]
    root = Path(paths[0]) if paths else Path(__file__).resolve().parents[2]
    try:
        data = read(root)
    except (OSError, tomllib.TOMLDecodeError) as error:
        print(f"check_palette.py: {FILE} could not be read: {error}")
        return 1
    lines, failures = check(data)
    for line in lines:
        print(line)
    if failures:
        print()
        print(f"check_palette.py: {len(failures)} problem(s) in {FILE}:")
        for failure in failures:
            print(f"  {failure}")
        print("Colours and sizes are in that file only. docs/design/ux/palette.md says what each is for.")
        return 1
    print(
        f"check_palette.py: every pair of text and background reaches {TEXT_RATIO} to 1, every edge {EDGE_RATIO} to 1."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
