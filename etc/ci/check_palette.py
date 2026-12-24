# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Fails when a colour or a size of the browser's window is below what WCAG 2.2 asks.

Usage: python3 etc/ci/check_palette.py [--self-test] [root of the checkout]

The colours and the sizes are in one file, `preck/shell/palette.toml`. The window is built from
that file (`preck/shell/build.rs` writes it out as Rust), and this script reads the same file, so
what is checked is what is drawn (issues #82 and #544, docs/design/ux/palette.md). The variants
are those of the four palettes (fjord, birch and aurora light and dark, kaamos dark) and high
contrast. For each it measures:

* every pair of text and background listed in `[text-pairs]`: at least 4.5 to 1 (WCAG 2.2,
  success criterion 1.4.3);
* every pair of `[edge-pairs]`, what is recognised only by its outline or shape and what is next
  to it: at least 3 to 1 (1.4.11);
* the pairs of `[line-pairs]`, the border of the design: listed as exempt in the palettes, at
  least 3 to 1 in high contrast. A border is used only where the thing inside it is recognised by
  its own words or icon, so only the role `edge` may stand in such a pair.

In each palette it also measures the promise that the design makes of its twelve colours (each
text colour 4.5 to 1 on both background and surface, on accent 4.5 to 1 on accent), and in the two
tables of tab-group colours each name on its band (4.5 to 1). The sizes: a control at least 24
logical pixels high (2.5.8), and a ring at least 2 wide.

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
PALETTES = ["fjord-light", "fjord-dark", "birch-light", "birch-dark", "aurora-light", "aurora-dark", "kaamos-dark"]
HIGH = "high-contrast"
VARIANTS = [*PALETTES, HIGH]
# The twelve colours that every palette has.
COLOURS = [
    "background",
    "surface",
    "raised",
    "border",
    "text",
    "muted_text",
    "accent",
    "on_accent",
    "success",
    "warning",
    "danger",
    "info",
]
# The four that say how something went: text on background and surface only.
STATUS = ["success", "warning", "danger", "info"]
STATUS_GROUND = ["background", "surface"]
# What the design says of a palette, as (colour, what it is on).
PROMISES = [
    *((text, ground) for text in ["text", "muted_text", *STATUS] for ground in ["background", "surface"]),
    ("on_accent", "accent"),
]
# The roles that the rules of the design tie to one of the twelve colours.
TIED = {"edge": "border", "outline": "muted_text", "ring": "accent"}
GROUPS = ["groups-light", "groups-dark"]
# The colours that nothing is read against, and so nothing measures.
FIXED = ["page_blank", "shadow"]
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


def parse_role(text: Any) -> tuple[str, int] | None:
    """Reads "name" or "name@percent" of [roles]: one of the twelve colours, and how much of it."""
    if not isinstance(text, str):
        return None
    found = re.fullmatch(r"([a-z_]+)(?:@(\d{1,3}))?", text)
    if not found or found.group(1) not in COLOURS:
        return None
    percent = int(found.group(2)) if found.group(2) else 100
    return (found.group(1), percent) if percent <= 100 else None


def read_colours(table: str, values: dict[str, Any], problems: list[str]) -> dict[str, Rgba]:
    colours: dict[str, Rgba] = {}
    for name, text in values.items():
        colour = parse_colour(text)
        if colour is None:
            problems.append(f'[{table}] {name} = {text!r} is not a colour ("#RRGGBB" or "#RRGGBBAA")')
        else:
            colours[name] = colour
    return colours


def same_names(table: str, have: dict[str, Any], wanted: list[str], of: str, problems: list[str]) -> None:
    for name in wanted:
        if name not in have:
            problems.append(f"[{table}] has no {name}, which {of} has")
    for name in have:
        if name not in wanted:
            problems.append(f"[{table}] has {name}, which {of} does not have")


def structure(data: dict[str, Any]) -> tuple[list[str], dict[str, dict[str, Rgba]]]:
    """Looks at the shape of the file. Returns what is wrong, and the colours of each variant's roles."""
    problems: list[str] = []
    colours: dict[str, dict[str, Rgba]] = {}
    tables = ["sizes", "fixed", "roles", "system-colours", "text-pairs", "edge-pairs", "line-pairs", *VARIANTS, *GROUPS]
    for table in tables:
        if not isinstance(data.get(table), dict) or not data[table]:
            problems.append(f"[{table}] is missing or empty")
    if problems:
        return problems, colours

    read_colours("fixed", data["fixed"], problems)
    same_names("fixed", data["fixed"], FIXED, "this check's list", problems)

    roles = list(data["roles"].keys())
    taken: dict[str, tuple[str, int]] = {}
    for role, text in data["roles"].items():
        parsed = parse_role(text)
        if parsed is None:
            problems.append(f"[roles] {role} = {text!r} is not one of the twelve colours (or one with @percent)")
        else:
            taken[role] = parsed
    for role, colour in TIED.items():
        if data["roles"].get(role) != colour:
            problems.append(f"[roles] {role} must be {colour}: the design's rule for borders, outlines and the ring")

    for palette in PALETTES:
        twelve = read_colours(palette, data[palette], problems)
        same_names(palette, data[palette], COLOURS, "the twelve", problems)
        colours[palette] = {}
        for role, (name, percent) in taken.items():
            if name in twelve:
                red, green, blue, alpha = twelve[name]
                colours[palette][role] = (red, green, blue, (alpha * percent + 50) // 100)

    colours[HIGH] = read_colours(HIGH, data[HIGH], problems)
    same_names(HIGH, data[HIGH], roles, "[roles]", problems)

    measured: set[str] = set()
    for table in ["text-pairs", "edge-pairs", "line-pairs"]:
        for key, names in data[table].items():
            if not (isinstance(names, list) and len(names) in (2, 3) and all(isinstance(n, str) for n in names)):
                problems.append(f"[{table}] {key} must be a list of two or three names")
                continue
            for name in names:
                if name not in roles:
                    problems.append(f"[{table}] {key} names {name}, which is not a colour")
            # A third name is only what lies under the second, so it is not measured by being there.
            measured.update(names[:2])
            if table == "line-pairs" and names[0] != "edge":
                problems.append(f"[line-pairs] {key}: only the border (edge) is exempt, and this is {names[0]}")
            on = taken.get(names[1], ("", 0))[0]
            if table == "text-pairs" and taken.get(names[0], ("", 0))[0] in STATUS and on not in STATUS_GROUND:
                problems.append(f"[text-pairs] {key}: {names[0]} is text on background and surface only")
    for name in roles:
        if name not in measured:
            problems.append(f"{name} is in no pair of [text-pairs], [edge-pairs] or [line-pairs], so nothing checks it")

    names = list(data[GROUPS[0]].keys())
    for table in GROUPS:
        same_names(table, data[table], names, f"[{GROUPS[0]}]", problems)
        for name, pair in data[table].items():
            if not (isinstance(pair, list) and len(pair) == 2 and all(parse_colour(c) for c in pair)):
                problems.append(f"[{table}] {name} must be two colours, the name's and the band's")
    return problems, colours


def verdict_line(where: str, key: str, what: str, found: float, needed: float) -> str:
    verdict = "ok  " if found >= needed else "FAIL"
    return f"{verdict} {where:<13} {key:<34} {what}: {found:.2f} to 1 (needs {needed})"


def measure(data: dict[str, Any], colours: dict[str, dict[str, Rgba]]) -> tuple[list[str], list[str]]:
    """Measures every pair in every variant. Returns the lines that say what was found, and the failures."""
    lines: list[str] = []
    failures: list[str] = []
    for table, needed in [("text-pairs", TEXT_RATIO), ("edge-pairs", EDGE_RATIO), ("line-pairs", EDGE_RATIO)]:
        for variant in VARIANTS:
            palette = colours[variant]
            for key, names in data[table].items():
                if any(name not in palette for name in names):
                    continue  # `structure` has said so
                first, second = names[0], names[1]
                if table == "line-pairs" and variant != HIGH:
                    lines.append(
                        f"exempt {variant:<11} {key:<34} {first} on {second}: "
                        f"{ratio(palette[first][:3], palette[second][:3]):.2f} to 1, a border (not measured)"
                    )
                    continue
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
                what = f"{first} {hex_of(foreground)} on {second} {hex_of(background_rgb)}"
                lines.append(verdict_line(variant, key, what, found, needed))
                if found < needed:
                    failures.append(f"{variant}: {key}: {what} is {found:.2f} to 1, and {needed} is needed")
    return lines, failures


def measure_colours(data: dict[str, Any]) -> tuple[list[str], list[str]]:
    """The design's promise of the twelve colours of each palette, and the tab-group colours."""
    lines: list[str] = []
    failures: list[str] = []
    pairs: list[tuple[str, str, Any, Any]] = []
    for palette in PALETTES:
        for text, ground in PROMISES:
            pairs.append((palette, f"{text}_on_{ground}", data[palette][text], data[palette][ground]))
    for table in GROUPS:
        for name, (text, band) in data[table].items():
            pairs.append((table, name, text, band))
    # The words of a tab in a group are read on the group's band.
    for palette in PALETTES:
        table = "groups-light" if palette.endswith("-light") else "groups-dark"
        for name, (_, band) in data[table].items():
            pairs.append((palette, f"text_on_{name}_band", data[palette]["text"], band))
    for where, key, first, second in pairs:
        ground = parse_colour(second)
        text = parse_colour(first)
        assert ground and text  # `structure` has said so
        found = ratio(opaque(text, ground[:3]), ground[:3])
        lines.append(verdict_line(where, key, f"{first} on {second}", found, TEXT_RATIO))
        if found < TEXT_RATIO:
            failures.append(f"{where}: {key}: {first} on {second} is {found:.2f} to 1, and {TEXT_RATIO} is needed")
    # The ring of the keyboard, which is the accent, between two things on a band.
    for palette in PALETTES:
        table = "groups-light" if palette.endswith("-light") else "groups-dark"
        for name, (_, band) in data[table].items():
            ring = data[palette]["accent"]
            ground = parse_colour(band)
            colour = parse_colour(ring)
            assert ground and colour  # `structure` has said so
            found = ratio(opaque(colour, ground[:3]), ground[:3])
            lines.append(verdict_line(palette, f"ring_on_{name}_band", f"{ring} on {band}", found, EDGE_RATIO))
            if found < EDGE_RATIO:
                failures.append(
                    f"{palette}: ring_on_{name}_band: {ring} on {band} is {found:.2f} to 1, and {EDGE_RATIO} is needed"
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
    roles = list(data["roles"].keys())
    for name, text in data["system-colours"].items():
        parsed = parse_system(text)
        if parsed is None:
            failures.append(
                f"[system-colours] {name} = {text!r} is not one of {', '.join(SYSTEM_NAMES)} (or one with @percent)"
            )
        elif name not in roles:
            failures.append(f"[system-colours] {name} is not a role")
        else:
            mapping[name] = parsed
    for name in roles:
        if name not in data["system-colours"]:
            failures.append(
                f"[system-colours] has no {name}: with a contrast theme on, it would stay at its colour in [high-contrast]"
            )

    for table in ["text-pairs", "edge-pairs", "line-pairs"]:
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
        ("small_target", MIN_TARGET, "WCAG 2.2, success criterion 2.5.8"),
        ("tab_height", MIN_TARGET, "WCAG 2.2, success criterion 2.5.8"),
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
    colour_lines, colour_failures = measure_colours(data)
    lines, failures = lines + colour_lines, failures + colour_failures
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

    def put(table: str, name: str, value: Any) -> Any:
        return lambda d: d[table].__setitem__(name, value)

    def ring_gone(palette: str) -> Any:
        # The mark on the accent keeps its contrast, so only the ring is lost.
        def change(d: dict[str, Any]) -> None:
            d[palette]["accent"] = d[palette]["background"]
            d[palette]["on_accent"] = d[palette]["text"]

        return change

    def status_on_raised(d: dict[str, Any]) -> None:
        # Raised made like the window, so that only the rule can refuse the pair.
        for palette in PALETTES:
            d[palette]["raised"] = d[palette]["background"]
        d["text-pairs"]["odd"] = ["danger", "strip"]

    def everywhere(name: str) -> Any:
        def change(d: dict[str, Any]) -> None:
            d["roles"][name] = "text"
            d["high-contrast"][name] = "#FFFFFF"
            d["system-colours"][name] = "WindowText"

        return change

    cases: list[tuple[str, dict[str, Any]]] = [
        *(
            (f"{palette}: text made like the window", changed(put(palette, "text", data[palette]["background"])))
            for palette in PALETTES
        ),
        *((f"{palette}: the ring made like the window", changed(ring_gone(palette))) for palette in PALETTES),
        ("muted text made faint", changed(put("birch-light", "muted_text", "#AAA79F"))),
        ("a warning that does not show on the surface", changed(put("aurora-light", "warning", "#D08A20"))),
        ("text on the accent made faint", changed(put("fjord-light", "on_accent", "#8FB0FF"))),
        ("a palette that lacks a colour", changed(lambda d: d["kaamos-dark"].pop("info"))),
        ("a palette with a thirteenth colour", changed(put("fjord-dark", "extra", "#123456"))),
        ("a palette that is missing", changed(lambda d: d.pop("aurora-dark"))),
        ("a group's name faint on its band", changed(put("groups-light", "teal", ["#7fd0c8", "#d3efec"]))),
        ("a dark group's name faint on its band", changed(put("groups-dark", "pink", ["#8a4a66", "#47202f"]))),
        ("a group that the dark table lacks", changed(lambda d: d["groups-dark"].pop("blue"))),
        ("a group with one colour", changed(put("groups-light", "blue", ["#1d4ed8"]))),
        # The name is read on both of these bands, so only the other measures can refuse them.
        ("a band too dark for the words of a tab", changed(put("groups-light", "teal", ["#ffffff", "#000000"]))),
        ("a band on which the ring is lost", changed(put("groups-light", "teal", ["#000000", "#9a9a9a"]))),
        ("high-contrast text made like the window", changed(put("high-contrast", "text", "#000000"))),
        ("high-contrast disabled text made dim", changed(put("high-contrast", "disabled_text", "#303030"))),
        ("high-contrast border made faint", changed(put("high-contrast", "edge", "#303030"))),
        ("an outline drawn as a border", changed(put("roles", "outline", "border"))),
        ("a border that is not the border", changed(put("roles", "edge", "text"))),
        ("a ring that is not the accent", changed(put("roles", "ring", "text"))),
        ("a role of a colour that no palette has", changed(put("roles", "panel", "shadow"))),
        ("a selection that hides the text", changed(put("roles", "selection", "text"))),
        ("an outline exempted as a border", changed(put("line-pairs", "odd", ["outline", "background"]))),
        ("a status colour as text on raised", changed(status_on_raised)),
        ("a colour that is not a colour", changed(put("fjord-light", "text", "black"))),
        ("a high-contrast colour missing", changed(lambda d: d["high-contrast"].pop("ring"))),
        ("a colour that no pair measures", changed(everywhere("spare"))),
        ("a third colour that nothing measures", changed(put("fixed", "spare", "#123456"))),
        ("a pair that names nothing", changed(put("text-pairs", "odd", ["text", "nothing"]))),
        ("a control too small to press", changed(put("sizes", "target", 20.0))),
        ("a small control too small to press", changed(put("sizes", "small_target", 20.0))),
        ("a tab too low to press", changed(put("sizes", "tab_height", 20.0))),
        ("a ring too thin", changed(put("sizes", "ring_width", 1.0))),
        (
            "text on a hovered button in a colour that is not its pair",
            changed(put("system-colours", "button_active_text", "WindowText")),
        ),
        ("a Windows colour that Microsoft keeps for links", changed(put("system-colours", "ring", "Hotlight"))),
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
        f"check_palette.py: every pair of text and background reaches {TEXT_RATIO} to 1, every outline and ring "
        f"{EDGE_RATIO} to 1; the borders of the palettes are exempt."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
