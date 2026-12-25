#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Reads a Callgrind file: the instructions of each function, alone and with what it calls."""

import re
from collections import defaultdict
from typing import NamedTuple


class Profile(NamedTuple):
    total: int
    own: dict[str, int]
    called: dict[str, int]


def read(path: str) -> Profile:
    names: dict[str, str] = {}

    def name(text: str) -> str:
        match = re.match(r"\((\d+)\)(?: (.*))?$", text)
        if not match:
            return text
        if match[2]:
            names[match[1]] = match[2]
        return names.get(match[1], text)

    own: dict[str, int] = defaultdict(int)
    called: dict[str, int] = defaultdict(int)
    function = target = ""
    after_call = False
    with open(path, encoding="utf-8", errors="replace") as file:
        for line in file:
            line = line.rstrip("\n")
            if line.startswith("fn="):
                function = name(line[3:])
            elif line.startswith("cfn="):
                target = name(line[4:])
            elif line.startswith("calls="):
                after_call = True
            elif line and (line[0].isdigit() or line[0] in "+-*"):
                parts = line.split()
                cost = int(parts[-1]) if len(parts) > 1 else 0
                if not after_call:
                    own[function] += cost
                elif target != function:
                    called[target] += cost
                after_call = False
    return Profile(sum(own.values()), own, called)
