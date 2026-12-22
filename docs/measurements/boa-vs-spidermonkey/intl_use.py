#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Issue #523: static count of Intl use in the scripts of the target sites (plain HTTP, no engine).

Fetches https://<site>/ , reads the <script> elements (inline and src), fetches external
scripts (as record_sites.py does: no cookies, the page as referrer) and counts API names.
Usage: intl_use.py SITES_CSV OUT_JSON  (SITES_CSV is `docs/measurements/compatibility-target-sites.csv`).
Writes OUT_JSON (per site counts) and prints how many sites name each API (`results/intl-use.txt`).
"""

import concurrent.futures
import csv
import gzip
import json
import re
import sys
import urllib.parse
import urllib.request
import zlib
from html.parser import HTMLParser

UA = "Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0"
PATTERNS = {
    "Intl.NumberFormat": r"Intl\s*\.\s*NumberFormat",
    "Intl.DateTimeFormat": r"Intl\s*\.\s*DateTimeFormat",
    "Intl.RelativeTimeFormat": r"RelativeTimeFormat",
    "Intl.DisplayNames": r"Intl\s*\.\s*DisplayNames",
    "Intl.DurationFormat": r"DurationFormat",
    "Intl.PluralRules": r"Intl\s*\.\s*PluralRules",
    "Intl.ListFormat": r"Intl\s*\.\s*ListFormat",
    "Intl.Collator": r"Intl\s*\.\s*Collator",
    "Intl.Segmenter": r"Intl\s*\.\s*Segmenter",
    "Intl.Locale": r"Intl\s*\.\s*Locale\b",
    "Intl.getCanonicalLocales/supportedValuesOf": r"Intl\s*\.\s*(getCanonicalLocales|supportedValuesOf)",
    "resolvedOptions": r"resolvedOptions\s*\(",
    "formatToParts": r"formatToParts\s*\(",
    "formatRange": r"formatRange(ToParts)?\s*\(",
    "toLocaleString(": r"\.toLocaleString\s*\(",
    "toLocaleDateString(": r"\.toLocaleDateString\s*\(",
    "toLocaleTimeString(": r"\.toLocaleTimeString\s*\(",
    "toLocale*Case": r"\.toLocale(Upper|Lower)Case\s*\(",
    "localeCompare": r"\.localeCompare\s*\(",
    "style:currency": r"""style\s*:\s*["']currency["']""",
    "style:percent": r"""style\s*:\s*["']percent["']""",
    "style:unit": r"""style\s*:\s*["']unit["']""",
    "notation:compact": r"""notation\s*:\s*["']compact["']""",
    "dateStyle/timeStyle": r"\b(dateStyle|timeStyle)\s*:",
    "hour12/hourCycle": r"\b(hour12|hourCycle)\s*:",
    "timeZone:": r"\btimeZone(Name)?\s*:",
}
RX = {k: re.compile(v) for k, v in PATTERNS.items()}


class P(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=False)
        self.scripts = []  # (src, text)
        self._cur = None

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag == "script":
            a = dict(attrs)
            t = (a.get("type") or "").lower().strip()
            if t in ("", "text/javascript", "application/javascript", "module", "application/x-javascript"):
                self._cur = [a.get("src") or "", ""]

    def handle_data(self, data: str) -> None:
        if self._cur is not None:
            self._cur[1] += data

    def handle_endtag(self, tag: str) -> None:
        if tag == "script" and self._cur is not None:
            self.scripts.append(tuple(self._cur))
            self._cur = None


def fetch(url: str, referer: str | None = None, limit: int = 8 * 1024 * 1024, timeout: int = 20) -> tuple[str, str]:
    req = urllib.request.Request(
        url,
        headers={
            "User-Agent": UA,
            "Accept-Encoding": "gzip, deflate",
            "Accept": "*/*",
            **({"Referer": referer} if referer else {}),
        },
    )
    with urllib.request.urlopen(req, timeout=timeout) as r:
        data = r.read(limit)
        enc = r.headers.get("Content-Encoding", "")
        if enc == "gzip":
            data = gzip.decompress(data)
        elif enc == "deflate":
            data = zlib.decompress(data)
        return data.decode("utf-8", "replace"), r.geturl()


def site(row: dict[str, str]) -> dict:
    pos, name = row["position"], row["site"]
    out = {"position": int(pos), "site": name, "ok": False, "scripts": 0, "bytes": 0, "counts": {}}
    try:
        html, final = fetch(f"https://{name}/")
    except Exception as e:  # noqa
        out["error"] = repr(e)[:120]
        return out
    p = P()
    try:
        p.feed(html)
    except Exception:
        pass
    texts = []
    for src, text in p.scripts:
        if src:
            try:
                t, _ = fetch(urllib.parse.urljoin(final, src), referer=final)
                texts.append(t)
            except Exception:
                pass
        else:
            texts.append(text)
    out["ok"] = True
    out["scripts"] = len(texts)
    out["bytes"] = sum(len(t) for t in texts)
    for k, rx in RX.items():
        n = sum(len(rx.findall(t)) for t in texts)
        if n:
            out["counts"][k] = n
    return out


if __name__ == "__main__":
    rows = list(csv.DictReader(open(sys.argv[1], newline="")))
    with concurrent.futures.ThreadPoolExecutor(16) as ex:
        res = list(ex.map(site, rows))
    json.dump(res, open(sys.argv[2], "w"), indent=1)
    ok = [r for r in res if r["ok"]]
    print("sites", len(res), "read", len(ok), "with scripts", sum(1 for r in ok if r["scripts"]))
    sites = {}
    occurrences = {}
    for r in ok:
        for k, n in r["counts"].items():
            sites[k] = sites.get(k, 0) + 1
            occurrences[k] = occurrences.get(k, 0) + n
    for k, v in sorted(sites.items(), key=lambda kv: -kv[1]):
        print(f"{k:45s} sites={v:4d} occurrences={occurrences[k]}")
