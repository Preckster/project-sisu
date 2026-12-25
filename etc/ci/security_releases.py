#!/usr/bin/env python3

# Copyright (c) Preck.Dev
#
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

"""Says which security releases of the code that we pin are new (issue #931).

Usage:
    python3 etc/ci/security_releases.py --state FILE    what is new since the last run with this file
    python3 etc/ci/security_releases.py                 everything that is open now; nothing is remembered
    python3 etc/ci/security_releases.py --as-of 2026-12-09T23:30:00Z
                                                        what a first run at that moment would have said
    python3 etc/ci/security_releases.py --self-test     the tests, without a network

A scheduled job runs it with `--state`. It prints nothing when there is nothing new. It reads `Cargo.lock` of our
branch `dev` (or the file given with `--lock`) and compares it with:

* the newest releases on crates.io of the packages in `WATCHED`, and says which of them Servo has;
* Mozilla's security advisories, of which it names the entries for code that we share with Firefox;
* Mozilla's commits to WebRender and Stylo on the branch of the Firefox ESR that our SpiderMonkey is from, because
  we pin forks of these two and a version number does not say what a fork lacks;
* the advisories of the projects in `REPOSITORIES`, which appear there on the day of the release;
* the database osv.dev (RustSec and GitHub's advisories), for every package of `Cargo.lock`.

A source that cannot be read, or one of Mozilla's advisories, is named in the first run of the day (UTC) that fails
there. Later runs of that day do not repeat it, so their silence says nothing about that source.
Only what was reported is remembered, so a later run reports what this one missed.

GitHub answers 60 questions an hour without a token, which is enough for one run. GITHUB_TOKEN or GH_TOKEN is used if
it is set. The program only reads.
"""

import argparse
import contextlib
import datetime
import email.message
import functools
import io
import json
import os
import re
import sys
import tempfile
import time
import tomllib
import urllib.error
import urllib.parse
import urllib.request
from typing import Any, Callable, Iterable

OURS = "preck-dev/project-sisu"
SERVO = "servo/servo"
FIREFOX = "mozilla-firefox/firefox"
ADVISORIES = "mozilla/foundation-security-advisories"

# The packages whose newest release is looked up, and what each is.
WATCHED = {
    "mozjs": "SpiderMonkey, the Rust part",
    "mozjs_sys": "SpiderMonkey",
    "webrender": "WebRender (we pin our fork)",
    "stylo": "Stylo (we pin our fork)",
    "cssparser": "the CSS parser (we pin our fork)",
    "boa_engine": "Boa (we pin our fork)",
    "wasmtime": "WebAssembly for Boa",
    "skrifa": "fonts",
    "fontsan": "the check of web fonts, C++",
    "mozangle": "ANGLE, C++",
    "image": "pictures",
    "image-webp": "pictures, WebP",
    "png": "pictures, PNG",
    "gif": "pictures, GIF",
    "ico": "pictures, ICO",
    "zune-jpeg": "pictures, JPEG",
    "resvg": "pictures, SVG",
    "usvg": "pictures, SVG",
}

# Projects that publish advisories of their own on GitHub, or could.
REPOSITORIES = (
    "bytecodealliance/wasmtime",
    "boa-dev/boa",
    "servo/servo",
    "servo/mozjs",
    "servo/stylo",
    "servo/webrender",
    "googlefonts/fontations",
    "image-rs/image",
    "image-rs/image-png",
    "image-rs/image-gif",
    "image-rs/image-webp",
    "etemesi254/zune-image",
    "linebender/resvg",
)

# The names that Mozilla's advisories give to components that we share with Firefox.
SHARED_COMPONENTS = (
    (re.compile(r"JavaScript"), "mozjs"),
    (re.compile(r"Graphics: WebRender"), "webrender"),
    (re.compile(r"CSS "), "stylo"),
)
# The same by the files that mended the fault, for entries whose component does not say it.
SHARED_PATHS = {
    "js/src": "mozjs",
    "gfx/wr": "webrender",
    "servo": "stylo",
    "gfx/angle": "mozangle",
    "gfx/ots": "fontsan",
    "third_party/rust": "a Rust package that Firefox has a copy of",
}
# Our copies of these two are forks, so their commits are listed one by one.
FORKED_PATHS = ("gfx/wr", "servo")

# How far back a first run looks for advisories and commits, and every run for commits.
WINDOW = datetime.timedelta(days=14)
# A fault is mended in Firefox's source weeks before its advisory.
MENDED_BEFORE = datetime.timedelta(days=90)
# How many of Mozilla's advisories a first run reads. Two months at the pace of 2026.
FIRST_ADVISORIES = 40

Fetch = Callable[..., bytes]
Version = tuple[int, ...]


class Item:
    """One thing to report. It is new if none of its keys has been reported before."""

    def __init__(self, section: str, text: str, keys: list[str]) -> None:
        self.section = section
        self.text = text
        self.keys = keys


def fetch_from_network(url: str, data: bytes | None = None) -> bytes:
    headers = {"User-Agent": f"security_releases.py (https://github.com/{OURS})"}
    token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    if token and url.startswith("https://api.github.com/"):
        headers["Authorization"] = f"Bearer {token}"
    for wait in (5, 20, None):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, data, headers), timeout=60) as answer:
                return answer.read()
        except OSError as error:  # HTTPError, URLError and a timeout are all OSErrors
            refused = isinstance(error, urllib.error.HTTPError) and error.code < 500
            if refused or wait is None:
                raise
            time.sleep(wait)
    raise AssertionError("not reached")


def moment(text: str) -> datetime.datetime:
    """An ISO date or time; without a zone it is UTC, and a date alone is its last second."""
    found = datetime.datetime.fromisoformat(text)
    if len(text) == 10:
        found = found.replace(hour=23, minute=59, second=59)
    return found if found.tzinfo else found.replace(tzinfo=datetime.timezone.utc)


def day(when: datetime.datetime) -> str:
    return f"{when.day} {when:%B %Y}"


def stamp(when: datetime.datetime) -> str:
    return when.astimezone(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def plain(text: str) -> str:
    """Somebody else's text on one line, with nothing in it that links to a project or calls a person."""
    return " ".join(text.split()).replace("#", "").replace("@", "(at)")


def version_of(text: str) -> Version | None:
    """The numbers of a release; None for a pre-release. mozjs_sys counts its releases after a hyphen."""
    found = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)(?:-(\d+))?(?:\+.*)?", text)
    return tuple(int(part or 0) for part in found.groups()) if found else None


def line_of(version: Version) -> Version:
    """The releases that Cargo takes for one another: the same first number that is not zero."""
    return version[:1] if version[0] else version[:2]


def newest(versions: list[str]) -> str:
    return max(versions, key=lambda text: version_of(text) or (0,))


def in_range(version: Version, text: str) -> bool | None:
    """Whether a version is in a range like `>= 37.0.0, < 48.0.12`. None if the range is not one."""
    if not text.strip():
        return None
    inside = True
    for part in text.split(","):
        found = re.fullmatch(r"\s*(<=|>=|<|>|=)?\s*v?(\d+)(?:\.(\d+))?(?:\.(\d+))?\s*", part)
        if not found:
            return None
        limit = tuple(int(number or 0) for number in found.groups()[1:])
        mine = version[:3]
        inside &= {
            "<": mine < limit,
            "<=": mine <= limit,
            ">": mine > limit,
            ">=": mine >= limit,
        }.get(found[1], mine == limit)
    return inside


def holds_a_fix(version: Version, patched: str) -> bool:
    """Whether a version is one of the mended ones, for a range without an end like `>= 29.0.0`."""
    fixes = [version_of(text.strip()) for text in patched.split(",")]
    known = [fix for fix in fixes if fix]
    if len(known) != len(fixes):
        return False
    in_line = [fix for fix in known if line_of(fix) == line_of(version)]
    return version >= min(in_line) if in_line else version > max(known)


def packages_of(lock: str) -> dict[str, list[str]]:
    """Name and versions of the packages of a Cargo.lock that come from somewhere else."""
    found: dict[str, list[str]] = {}
    for package in tomllib.loads(lock)["package"]:
        if "source" in package:
            found.setdefault(package["name"], []).append(package["version"])
    if not found:
        raise ValueError("Cargo.lock names no package")
    return found


def scalar(text: str) -> str:
    text = text.strip()
    if len(text) > 1 and text[0] == text[-1] == "'":
        return text[1:-1].replace("''", "'")
    if len(text) > 1 and text[0] == text[-1] == '"':
        return json.loads(text)
    return text


def read_advisory(text: str) -> dict[str, Any]:
    """The parts that we need of one of Mozilla's advisories. Python has no reader for YAML of its own.

    People type these files, so entries may be indented by any width. A line that does not fit is an error.
    """
    advisory: dict[str, Any] = {"announced": None, "impact": "", "fixed_in": [], "faults": []}
    top = key = ""
    entry = field = 0  # How far the names of the entries are indented, and the fields of this entry.
    for line in text.splitlines():
        words = line.strip()
        indent = len(line) - len(line.lstrip())
        if not words or words.startswith("#"):
            continue
        if found := re.fullmatch(r"(\w+):(.*)", line):
            top = found[1]
            if top == "announced":
                date = re.sub(r"(\d)(?:st|nd|rd|th)\b", r"\1", scalar(found[2]))
                advisory["announced"] = datetime.datetime.strptime(date, "%B %d, %Y").replace(
                    tzinfo=datetime.timezone.utc
                )
            elif top == "impact":
                advisory["impact"] = scalar(found[2])
        elif top == "fixed_in" and (found := re.fullmatch(r"- (.+)", words)):
            advisory["fixed_in"].append(scalar(found[1]))
        elif top == "advisories":
            entry = entry or indent
            if indent <= entry:
                found = re.fullmatch(r"([\w-]+):", words)
                if indent < entry or not found:
                    raise ValueError(f"a line among the entries that cannot be read: {words[:60]}")
                advisory["faults"].append({"id": found[1], "title": [], "impact": [], "bugs": []})
                key, field = "", 0
                continue
            fault = advisory["faults"][-1]
            field = field or indent
            if key == "bugs" and (found := re.fullmatch(r"- url:(.*)", words)):
                fault["bugs"] += re.findall(r"\d{5,}", found[1])
            elif indent == field and (found := re.fullmatch(r"(\w+):(.*)", words)):
                key = found[1]
                if key in ("title", "impact"):
                    fault[key].append(found[2].strip())
            elif indent <= field:
                raise ValueError(f"a line of {fault['id']} that cannot be read: {words[:60]}")
            elif key in ("title", "impact"):
                fault[key].append(words)
    for fault in advisory["faults"]:
        for key in ("title", "impact"):
            lines = fault[key]
            block = bool(lines) and re.fullmatch(r"[|>][+-]?", lines[0])
            fault[key] = " ".join(lines[1:]) if block else scalar(" ".join(lines))
    if not advisory["announced"] or not advisory["fixed_in"]:
        raise ValueError("an advisory without a date or a product")
    if any(not fault["title"] for fault in advisory["faults"]) or (top == "advisories" and not advisory["faults"]):
        raise ValueError("an advisory with an entry that cannot be read")
    return advisory


def component_of(title: str) -> str | None:
    """`JavaScript: GC` from "Use-after-free in the JavaScript: GC component"."""
    found = re.search(r".*\bin (?:the )?(.+?) component\b", title)
    return found[1] if found else None


class Check:
    def __init__(
        self, fetch: Fetch, now: datetime.datetime, state: dict[str, Any] | None, replay: bool = False
    ) -> None:
        self.fetch = fetch
        self.now = now
        self.replay = replay
        state = state or {}
        self.seen: set[str] = set(state.get("seen", []))
        # Mozilla's advisories that have been read, with the hash of each: one that changes is read again.
        self.files: dict[str, str] = dict(state.get("advisories", {}))
        # Until they have been read once, old entries are left out.
        self.first = not self.files
        # Those that the first run could not read, with its time: their old entries are still left out later.
        self.unread: dict[str, str] = dict(state.get("unread", {}))
        self.items: list[Item] = []
        self.packages: dict[str, list[str]] = {}
        self.servo: dict[str, list[str]] | None = None
        self.ref = "dev"
        self.commits_seen: dict[tuple[str, str], list[dict[str, Any]]] = {}

    # Reading

    def json(self, url: str, question: Any = None) -> Any:
        return json.loads(self.fetch(url, json.dumps(question).encode()) if question is not None else self.fetch(url))

    def github(self, address: str, **query: str) -> Any:
        return self.json(
            f"https://api.github.com/repos/{address}" + (f"?{urllib.parse.urlencode(query)}" if query else "")
        )

    def text(self, repository: str, ref: str, path: str) -> str:
        return self.fetch(f"https://raw.githubusercontent.com/{repository}/{ref}/{path}").decode()

    def ref_of(self, repository: str, branch: str) -> str:
        """The branch, or in a replay the commit that it was at."""
        if not self.replay:
            return branch
        return self.github(f"{repository}/commits", sha=branch, until=stamp(self.now), per_page="1")[0]["sha"]

    def commits(self, path: str, since: datetime.datetime) -> list[dict[str, Any]]:
        """Mozilla's commits to a path on the branch of our ESR, up to now."""
        key = (path, stamp(since))
        if key not in self.commits_seen:
            found: list[dict[str, Any]] = []
            for page in range(1, 11):
                query = {"sha": self.esr_branch(), "path": path, "since": stamp(since), "until": stamp(self.now)}
                answer = self.github(f"{FIREFOX}/commits", **query, per_page="100", page=str(page))
                found += answer
                if len(answer) < 100:
                    break
            else:
                raise ValueError(f"over 1000 commits to {path}")
            self.commits_seen[key] = found
        return self.commits_seen[key]

    def spidermonkey(self) -> Version:
        found = version_of(newest(self.packages["mozjs_sys"]))
        if not found:
            raise ValueError("the version of mozjs_sys in Cargo.lock cannot be read")
        return found[:3]

    def esr_branch(self) -> str:
        return f"esr{self.spidermonkey()[0]}"

    # Reporting

    def add(self, section: str, text: str, *keys: str) -> None:
        if not self.seen.intersection(keys):
            self.items.append(Item(section, text, list(keys)))
        # Also what has a new name for something that was reported: both names are known from now on.
        self.seen.update(keys)

    def ours(self, name: str) -> str:
        return "we have " + ", ".join(self.packages[name])

    # The sources

    def each(self, names: Iterable[str], read: Callable[[str], None]) -> None:
        """Reads all, also after one that fails, and then says which failed."""
        failed = []
        for name in names:
            try:
                read(name)
            except Exception as error:
                failed.append(f"{name} ({type(error).__name__}: {error})")
        if failed:
            raise ValueError("; ".join(failed))

    def releases(self, name: str) -> None:
        if name not in self.packages:
            if self.replay:
                return  # It came later.
            raise ValueError("it is watched and is not in Cargo.lock: correct the list WATCHED")
        folder = f"{len(name)}/{name[0]}" if len(name) == 3 else f"{name[:2]}/{name[2:4]}"
        lines = self.fetch(f"https://index.crates.io/{folder}/{name}").decode().splitlines()
        published = {}
        for release in map(json.loads, lines):
            version = version_of(release["vers"])
            when = moment(release["pubtime"]) if release.get("pubtime") else None
            if version and not release["yanked"] and not (self.replay and when and when > self.now):
                published[version] = (release["vers"], when)
        pins = [version for text in self.packages[name] if (version := version_of(text))]
        if not published or not pins:
            raise ValueError("no release can be read")
        # The newest of all, and the newest that each of our versions can move to without a change elsewhere.
        wanted = {max(published)} if max(published) > max(pins) else set()
        for pin in pins:
            same_line = [version for version in published if line_of(version) == line_of(pin)]
            if same_line and max(same_line) > pin:
                wanted.add(max(same_line))
        for version in sorted(wanted):
            text, when = published[version]
            servo = "Servo's lock file could not be read"
            if self.servo is not None:
                has = self.servo.get(name, [])
                servo = "Servo has it too" if text in has else f"Servo has {', '.join(has) or 'none'}"
            since = f" of {day(when)}" if when else ""
            said = f"{name} {text}{since} ({WATCHED[name]}): {self.ours(name)}. {servo}."
            self.add("Newer releases", said, f"crate:{name}:{text}")

    def mozilla(self) -> None:
        listed = {}
        for year in (self.now.year - 1, self.now.year):
            try:
                answer = self.github(f"{ADVISORIES}/contents/announce/{year}")
            except urllib.error.HTTPError as error:
                # The first advisory of a year makes the folder.
                if error.code == 404 and year == self.now.year and self.now.month == 1:
                    continue
                raise
            for file in answer:
                if found := re.fullmatch(r"mfsa(\d+)-(\d+)\.yml", file["name"]):
                    listed[(int(found[1]), int(found[2]))] = (file["path"], file["sha"])
        if not listed:
            raise ValueError("the list of advisories is empty")
        order = sorted(listed)
        to_read = [listed[number] for number in order if self.files.get(listed[number][0]) != listed[number][1]]
        if self.first:
            to_read = [listed[number] for number in order[-FIRST_ADVISORIES:]]
        ref = self.ref_of(ADVISORIES, "main")
        dates = [self.now]

        def read(path: str, sha: str) -> None:
            # In a replay the list is today's, and an advisory that is newer than the replay does not exist yet.
            try:
                advisory = read_advisory(self.text(ADVISORIES, ref, path))
            except urllib.error.HTTPError as error:
                if self.replay and error.code == 404:
                    return
                raise
            dates.append(advisory["announced"])
            if advisory["announced"] > self.now:
                return  # It is read again when its day has come.
            first = moment(self.unread[path]) if path in self.unread else self.now if self.first else None
            self.advisory(os.path.basename(path).removesuffix(".yml"), advisory, first and first - WINDOW)
            self.files[path] = sha

        # Only what has been read is remembered, so one that cannot be read is tried again and hides no other.
        self.files = {path: sha for path, sha in listed.values() if (path, sha) not in to_read}
        failed = {}
        for path, sha in to_read:
            if not self.source(f"Mozilla's advisory {path}", functools.partial(read, path, sha)):
                if self.first or path in self.unread:
                    failed[path] = self.unread.get(path, stamp(self.now))
        self.unread = failed
        if self.replay and min(dates) > self.now - WINDOW:
            raise ValueError(f"a replay of {day(self.now)} is too far back: raise FIRST_ADVISORIES")

    def advisory(self, name: str, advisory: dict[str, Any], after: datetime.datetime | None) -> None:
        """Reports the entries. Those of an advisory that is not from `after` a time are old."""
        mine = self.spidermonkey()
        esr, product = None, ""
        for text in advisory["fixed_in"]:
            if found := re.fullmatch(r"Firefox (ESR )?(\d+)(?:\.(\d+))?(?:\.(\d+))?", text):
                version = tuple(int(number or 0) for number in found.groups()[1:])
                if not found[1]:
                    product = product or text
                elif version[0] == mine[0]:
                    esr, product = version, text
        if not product:
            return
        recent = after is None or advisory["announced"] > after
        for fault in advisory["faults"]:
            component = component_of(fault["title"])
            shared = next((part for name_of, part in SHARED_COMPONENTS if component and name_of.match(component)), None)
            lacking = esr is not None and esr > mine
            if not (recent or lacking) or self.seen.intersection([f"mozilla:{fault['id']}"]):
                continue
            if not shared and component is None:
                shared = "the entry names no component: read it"
            if not shared and esr:
                since = advisory["announced"] - MENDED_BEFORE
                shared = next(
                    (part for path, part in SHARED_PATHS.items() if self.mends(path, since, fault["bugs"])), None
                )
            # Firefox's own version of SpiderMonkey is not ours: what concerns ours is in the advisory of the ESR.
            if not shared or (shared == "mozjs" and not lacking) or (not recent and shared != "mozjs"):
                continue
            section = f"Mozilla's advisory {name} of {day(advisory['announced'])}, {product}"
            if esr:
                has = "has" if not lacking else "does not have"
                section += f" (our SpiderMonkey is {'.'.join(map(str, mine))} and {has} it)"
            bugs = f" (Mozilla's bug {', '.join(fault['bugs'])})" if fault["bugs"] else ""
            text = f"{shared}: {fault['id']}, {fault['impact'] or 'no impact given'}: {plain(fault['title'])}{bugs}"
            self.add(section, text, f"mozilla:{fault['id']}")

    def mends(self, path: str, since: datetime.datetime, bugs: list[str]) -> bool:
        subjects = [commit["commit"]["message"].splitlines()[0] for commit in self.commits(path, since)]
        return bool({bug for subject in subjects for bug in re.findall(r"\b[Bb]ug (\d+)", subject)}.intersection(bugs))

    def forks(self) -> None:
        for path in FORKED_PATHS:
            for commit in self.commits(path, self.now - WINDOW):
                when = moment(commit["commit"]["committer"]["date"])
                subject = plain(commit["commit"]["message"].splitlines()[0])
                self.add(
                    f"Mozilla's commits to {SHARED_PATHS[path]} on {self.esr_branch()} (not each one mends a fault)",
                    f"{commit['sha'][:12]}, {day(when)}: {subject}",
                    f"commit:{commit['sha']}",
                )

    def projects(self, repository: str) -> None:
        for advisory in self.github(f"{repository}/security-advisories", state="published", per_page="100"):
            when = moment(advisory["published_at"])
            if when > self.now or advisory.get("withdrawn_at"):
                continue
            verdicts, mended = [], set()
            for entry in advisory["vulnerabilities"] or [{}]:
                name = (entry.get("package") or {}).get("name") or ""
                if name not in self.packages:
                    # Servo's own packages, and an entry without a name. Another package is not in our build.
                    verdicts.append(None if not name or repository == SERVO else False)
                    continue
                for text in self.packages[name]:
                    version = version_of(text)
                    verdict = in_range(version, entry.get("vulnerable_version_range") or "") if version else None
                    if verdict and version and holds_a_fix(version, entry.get("patched_versions") or ""):
                        verdict = False
                    verdicts.append(verdict)
                    if verdict is not False and entry.get("patched_versions"):
                        mended.add(f"{name} {entry['patched_versions']}")
            if True in verdicts:
                judged = "It concerns the version that we pin"
            elif None in verdicts and when > self.now - WINDOW:
                judged = "The versions do not say whether it concerns us: read it"
            else:
                continue
            keys = [f"fault:{advisory['ghsa_id']}"]
            if advisory.get("cve_id"):
                keys.append(f"fault:{advisory['cve_id']}")
            self.add(
                f"Advisories of {repository}",
                f"{advisory['ghsa_id']} of {day(when)}, {advisory['severity'] or 'no severity given'}: "
                f"{plain(advisory['summary'])}. {judged}. Mended in: {', '.join(sorted(mended)) or 'not said'}.",
                *keys,
            )

    def database(self) -> None:
        ignored = set()
        for entry in tomllib.loads(self.text(OURS, self.ref, "deny.toml"))["advisories"]["ignore"]:
            ignored.add(entry if isinstance(entry, str) else entry["id"])
        pins = [(name, version) for name, versions in sorted(self.packages.items()) for version in versions]
        concerned: dict[str, set[tuple[str, str]]] = {}
        for start in range(0, len(pins), 500):
            part = pins[start : start + 500]
            queries = [{"package": {"name": name, "ecosystem": "crates.io"}, "version": pin} for name, pin in part]
            results = self.json("https://api.osv.dev/v1/querybatch", {"queries": queries})["results"]
            if len(results) != len(part):
                raise ValueError("osv.dev did not answer for every package")
            for pin, result in zip(part, results):
                if result.get("next_page_token"):
                    raise ValueError(f"osv.dev has more about {pin[0]} than one answer holds")
                for fault in result.get("vulns", []):
                    concerned.setdefault(fault["id"], set()).add(pin)
        for name, where in sorted(concerned.items()):
            if f"fault:{name}" in self.seen or name in ignored:
                continue
            fault = self.json(f"https://api.osv.dev/v1/vulns/{name}")
            names = [name, *fault.get("aliases", [])]
            if fault.get("withdrawn") or moment(fault["published"]) > self.now or ignored.intersection(names):
                continue
            affected = [entry for entry in fault["affected"] if entry["package"]["name"] in {pin[0] for pin in where}]
            kinds = {(entry.get("database_specific") or {}).get("informational") for entry in affected}
            if kinds and kinds <= {"unmaintained", "notice"}:
                continue
            mended = {
                event["fixed"]
                for entry in affected
                for span in entry.get("ranges", [])
                for event in span["events"]
                if "fixed" in event
            }
            severity = (fault.get("database_specific") or {}).get("severity") or "no severity given"
            self.add(
                "Known faults of packages in Cargo.lock (osv.dev)",
                f"{', '.join(sorted(f'{pin} {version}' for pin, version in where))}: {name} of "
                f"{day(moment(fault['published']))}, {severity.lower()}: {plain(fault.get('summary') or 'no summary')}. "
                f"Mended in: {', '.join(sorted(mended)) or 'no release yet'}.",
                *(f"fault:{one}" for one in names),
            )

    def media(self) -> None:
        """Published builds hold no decoder of sound or video, so none is watched. Say so if that changes."""
        workflow = self.text(OURS, self.ref, ".github/workflows/release-build.yml")
        builds = [line for line in workflow.splitlines() if re.match(r"\s*(?:\.[\\/])?mach build\b", line)]
        if not builds:
            raise ValueError("release-build.yml has no `mach build` that can be read")
        if any("--media-stack dummy" not in line for line in builds):
            self.add(
                "This check",
                "A published build is no longer made with `--media-stack dummy`. Its decoders of sound and video are "
                "not watched: add them.",
                "media",
            )

    def run(self, lock: str | None = None) -> None:
        def pins() -> None:
            self.ref = self.ref_of(OURS, "dev")
            self.packages = packages_of(lock or self.text(OURS, self.ref, "Cargo.lock"))

        def servo() -> None:
            self.servo = packages_of(self.text(SERVO, self.ref_of(SERVO, "main"), "Cargo.lock"))

        if not self.source("our Cargo.lock on dev, so nothing was compared", pins):
            return
        self.source("Servo's Cargo.lock", servo)
        self.source("the releases on crates.io", lambda: self.each(WATCHED, self.releases))
        self.source("Mozilla's advisories", self.mozilla)
        self.source("Mozilla's commits to WebRender and Stylo", self.forks)
        self.source("the advisories of the projects on GitHub", lambda: self.each(REPOSITORIES, self.projects))
        self.source("osv.dev", self.database)
        self.source("how published builds are made", self.media)

    def source(self, name: str, read: Callable[[], None]) -> bool:
        try:
            read()
            return True
        except Exception as error:  # Whatever is wrong with one source, the others are still read.
            text = f"Could not read {name}: {type(error).__name__}: {plain(str(error))[:300]}"
            self.add("NOT CHECKED", text, f"failed:{name}:{self.now:%Y-%m-%d}")
            return False

    def report(self) -> str:
        if not self.items:
            return ""
        sections: dict[str, list[str]] = {}
        for item in self.items:
            sections.setdefault(item.section, []).append(item.text)
        lines = [f"Security releases of what we pin, {day(self.now)}: {len(self.items)} new"]
        for section, texts in sections.items():
            lines += ["", section + ":", *(f"- {text}" for text in texts)]
        return "\n".join(lines) + "\n"

    def state(self) -> dict[str, Any]:
        return {"seen": sorted(self.seen), "advisories": self.files, "unread": self.unread}


def read_state(path: str) -> dict[str, Any] | None:
    """None before the first run. A file that cannot be read is an error: a new one would repeat everything."""
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8") as file:
        state = json.load(file)
    if not isinstance(state.get("seen"), list) or not isinstance(state.get("advisories"), dict):
        raise ValueError(f"{path} is not a state of this program")
    return state


def write_state(path: str, state: dict[str, Any]) -> None:
    with open(path + ".new", "w", encoding="utf-8") as file:
        json.dump(state, file, indent=1)
    os.replace(path + ".new", path)


# The tests. The releases, their times, the entries and the bug numbers are the real ones of December 2026, cut short.

LOCK = """
[[package]]
name = "preck-shell"
version = "0.1.0"
"""
OLD_PINS = {"mozjs": "0.29.0", "mozjs_sys": "153.8.0-1", "wasmtime": "48.0.11"}
RELEASES = {
    "mozjs": [
        ("0.29.0", "2026-12-03T22:20:01Z"),
        ("0.29.1", "2026-12-09T18:32:28Z"),
        ("0.29.2", "2026-12-23T09:48:38Z"),
    ],
    "mozjs_sys": [
        ("153.8.0-1", "2026-12-03T22:19:27Z"),
        ("153.9.0-0", "2026-12-09T18:31:54Z"),
        ("153.9.0-1", "2026-12-23T09:48:04Z"),
    ],
    "wasmtime": [
        ("48.0.11", "2026-12-04T20:57:08Z"),
        ("48.0.12", "2026-12-17T20:39:18Z"),
        ("52.0.0", "2026-12-21T01:38:27Z"),
    ],
}
ESR = """## mfsa2026-138.yml
announced: December 08, 2026
impact: high
fixed_in:
- Firefox ESR 153.9
title: Security Vulnerabilities fixed in Firefox ESR 153.9
advisories:
  CVE-2026-1:
    title: 'Use-after-free in the JavaScript: GC component'
    impact: high
    reporter: Mozilla
    bugs:
      - url: 2000001
  CVE-2026-135502:
    title: 'Site isolation issue in the Graphics: WebRender component'
    impact: high
    reporter: Mozilla
    bugs:
      - url: 2054707
  CVE-2026-2:
    title: Incorrect boundary conditions in the Layout component
    impact: high
    bugs:
      - url: 2000002
  CVE-2026-3:
    title: Incorrect boundary conditions in the Layout component
    impact: high
    bugs:
      - url: 2000003
"""
MAINLINE = """announced: December 08, 2026
impact: high
fixed_in:
- Firefox 162
advisories:
  CVE-2026-4:
    title: 'Use-after-free in the JavaScript Engine: JIT component'
    impact: high
  CVE-2026-5:
    title: Memory safety bugs that call @everyone, see #1
    impact: high
"""
THUNDERBIRD = MAINLINE.replace("Firefox 162", "Thunderbird 162").replace("CVE-2026-", "CVE-2026-9")


def lock_of(changes: dict[str, str]) -> str:
    """All that is watched, in version 1.0.0 or the versions given, which may be several or none."""
    text = LOCK
    for name in WATCHED:
        for version in changes.get(name, "1.0.0").split():
            text += f'[[package]]\nname = "{name}"\nversion = "{version}"\nsource = "registry+x"\n'
    return text


class FakeNetwork:
    """Answers as the real addresses do, from the data above.

    `broken` are parts of addresses that fail, `missing` those that do not exist, and `altered` holds changes to answers.
    """

    def __init__(self, pins: dict[str, str]) -> None:
        self.lock = lock_of(pins)
        self.servo = lock_of(OLD_PINS)
        self.broken: set[str] = set()
        self.missing: set[str] = set()
        self.altered: dict[str, Callable[[Any], Any]] = {}
        self.asked: list[str] = []
        old = MAINLINE.replace("December 08", "September 08").replace("CVE-2026-", "CVE-2026-8")
        self.files = {"mfsa2026-138.yml": ESR, "mfsa2026-136.yml": MAINLINE, "mfsa2026-140.yml": THUNDERBIRD}
        self.files["mfsa2026-100.yml"] = old
        self.commits: dict[str, list[tuple[str, str, str]]] = {
            "gfx/wr": [("a" * 40, "2026-12-08T10:00:00Z", "Bug 2099999 - Clamp.  a=RyanVM\n\nAfter bug 2000003.")],
            "servo": [("b" * 40, "2026-11-01T10:00:00Z", "Bug 2000002.  a=RyanVM")],
        }
        self.faults: dict[str, dict[str, Any]] = {}
        self.projects: dict[str, list[dict[str, Any]]] = {}
        self.workflow = """
        # mach build without it
      - name: Build (mach build --release)
          .\\mach build --release --media-stack dummy
          if ($LASTEXITCODE -ne 0) { throw 'mach build --release failed' }
"""

    def __call__(self, url: str, data: bytes | None = None) -> bytes:
        self.asked.append(url)
        if any(part in url for part in self.broken):
            raise urllib.error.URLError("broken")
        if any(part in url for part in self.missing):
            raise urllib.error.HTTPError(url, 404, "Not Found", email.message.Message(), None)
        answer = self.answer(url, data)
        for part, change in self.altered.items():
            if part in url:
                answer = json.dumps(change(json.loads(answer))).encode()
        return answer

    def answer(self, url: str, data: bytes | None) -> bytes:
        address = urllib.parse.urlsplit(url)
        query = dict(urllib.parse.parse_qsl(address.query))
        last = address.path.rsplit("/", 1)[-1]
        if address.netloc == "index.crates.io":
            releases = RELEASES.get(last, [("1.0.0", "2026-01-01T00:00:00Z"), ("1.1.0-beta.1", "2026-01-02T00:00:00Z")])
            lines = [json.dumps({"vers": vers, "yanked": False, "pubtime": when}) for vers, when in releases]
            return "\n".join([*lines, json.dumps({"vers": "999.0.0", "yanked": True})]).encode()
        if address.netloc == "raw.githubusercontent.com":
            if last == "Cargo.lock":
                return (self.servo if "servo/servo" in url else self.lock).encode()
            if last == "deny.toml":
                return b'[advisories]\nignore = ["RUSTSEC-2026-0001"]'
            return (self.workflow if last == "release-build.yml" else self.files[last]).encode()
        if address.netloc == "api.osv.dev":
            if last != "querybatch":
                return json.dumps(self.faults[last]).encode()
            assert data
            names = [query["package"]["name"] for query in json.loads(data)["queries"]]
            of = {
                name: [{"id": i} for i, f in self.faults.items() if f["affected"][0]["package"]["name"] == name]
                for name in names
            }
            return json.dumps({"results": [{"vulns": of[name]} if of[name] else {} for name in names]}).encode()
        if "/contents/announce/" in url:
            found = [name for name in self.files if name.startswith(f"mfsa{last}-")]
            return json.dumps(
                [{"name": n, "path": f"announce/{last}/{n}", "sha": str(hash(self.files[n]))} for n in found]
            ).encode()
        if last == "security-advisories":
            return json.dumps(self.projects.get("/".join(address.path.split("/")[2:4]), [])).encode()
        if "path" in query:
            assert query["sha"] == "esr153"
            found = [c for c in self.commits.get(query["path"], []) if query["since"] <= c[1] <= query["until"]]
            size = int(query["per_page"])
            found = found[size * (int(query["page"]) - 1) :][:size]
            return json.dumps(
                [{"sha": s, "commit": {"message": m, "committer": {"date": d}}} for s, d, m in found]
            ).encode()
        return json.dumps([{"sha": "c" * 40}]).encode()


def self_test() -> int:
    def run(
        network: FakeNetwork, when: str, state: dict[str, Any] | None = None, replay: bool = False
    ) -> tuple[str, Any]:
        check = Check(network, moment(when), state, replay)
        check.run()
        return check.report(), check.state()

    def wasmtime(name: str, versions: str, package: str = "wasmtime") -> dict[str, Any]:
        entry = {"package": {"name": package}, "patched_versions": "48.0.12", "vulnerable_version_range": versions}
        common = {"cve_id": None, "severity": "high", "summary": "Winch #7", "published_at": "2026-12-17T20:59:51Z"}
        return {"ghsa_id": name, "vulnerabilities": [entry], **common}

    def fault(name: str, aliases: list[str], package: str = "png", kind: str | None = None) -> dict[str, Any]:
        spans = [{"events": [{"introduced": "0"}, {"fixed": "1.0.1"}]}]
        affected = [{"package": {"name": package}, "ranges": spans, "database_specific": {"informational": kind}}]
        return {
            "id": name,
            "aliases": aliases,
            "published": "2026-12-01T00:00:00Z",
            "summary": "Overflow",
            "affected": affected,
        }

    # The criterion of the issue: with the pin of 9 December, the release of that evening is found that evening.
    network = FakeNetwork(OLD_PINS)
    said, state = run(network, "2026-12-09T22:30:00Z", replay=True)
    assert "mozjs_sys 153.9.0-0 of 9 December 2026 (SpiderMonkey): we have 153.8.0-1. Servo has 153.8.0-1." in said, (
        said
    )
    assert "mozjs 0.29.1 of 9 December 2026" in said and "0.29.2" not in said, said
    assert (
        "mfsa2026-138 of 8 December 2026, Firefox ESR 153.9 (our SpiderMonkey is 153.8.0 and does not have it)" in said
    ), said
    assert (
        "- mozjs: CVE-2026-1, high: Use-after-free in the JavaScript: GC component (Mozilla's bug 2000001)" in said
    ), said
    assert "NOT CHECKED" not in said, said
    # An hour before the release only the advisory was there, and before the advisory nothing.
    said, _ = run(network, "2026-12-09T17:30:00Z", replay=True)
    assert "mozjs_sys 153.9" not in said and "- mozjs: CVE-2026-1," in said, said
    said, _ = run(network, "2026-12-07T17:30:00Z", replay=True)
    assert said == "", said

    # The entries: by component, by the commit that mends it, without a component; not the others.
    said, state = run(network, "2026-12-09T22:30:00Z")
    assert "- webrender: CVE-2026-135502," in said and "- stylo: CVE-2026-2," in said, said
    assert "CVE-2026-3" not in said and "CVE-2026-4" not in said and "CVE-2026-9" not in said, said
    assert "- the entry names no component: read it: CVE-2026-5, high" in said, said
    assert "aaaaaaaaaaaa, 8 December 2026: Bug 2099999 - Clamp. a=RyanVM" in said and "bbbbbbbbbbbb" not in said, said
    assert "#" not in said and "@" not in said, said

    # Nothing is said twice, and nothing when nothing is new. What is new then is said alone.
    said, state = run(network, "2026-12-10T22:30:00Z", state)
    assert said == "", said
    network.files["mfsa2026-150.yml"] = (
        ESR.replace("December 08", "December 20").replace("153.9", "153.9.1").replace("CVE-2026-", "CVE-2026-7")
    )
    said, state = run(network, "2026-12-20T22:30:00Z", state)
    assert "CVE-2026-71," in said and "CVE-2026-1," not in said and said.count("\n- ") == 3, said

    # With 153.9 its faults of the engine are mended. Our forks of the others may still lack the change.
    said, _ = run(FakeNetwork({**OLD_PINS, "mozjs_sys": "153.9.0-1", "mozjs": "0.29.2"}), "2026-12-23T22:30:00Z")
    assert "CVE-2026-1," not in said and "mozjs" not in said, said
    assert "- webrender: CVE-2026-135502," not in run(network, "2026-12-30T00:00:00Z")[0], "older than the window"
    said, _ = run(FakeNetwork({"mozjs_sys": "153.9.0-1", "wasmtime": "48.0.11"}), "2026-12-10T22:30:00Z")
    assert "- webrender: CVE-2026-135502," in said and "is 153.9.0 and has it" in said, said

    # The newest release of all, and the one in the line that we have.
    said, _ = run(FakeNetwork(OLD_PINS), "2026-12-23T22:30:00Z")
    assert "wasmtime 48.0.12" in said and "wasmtime 52.0.0" in said and "beta" not in said and "999" not in said, said

    # Advisories of a project: in our range, outside it, of a package that we do not build, and one that cannot be judged.
    network = FakeNetwork(OLD_PINS)
    network.projects["bytecodealliance/wasmtime"] = [
        wasmtime("GHSA-in", ">= 37.0.0, < 48.0.12"),
        wasmtime("GHSA-out", ">=49.0.0, <50.0.4"),
        wasmtime("GHSA-other", "< 99.0.0", "wasmtime-wasi-http"),
        wasmtime("GHSA-unclear", "main as of May"),
    ]
    no_end = wasmtime("GHSA-no-end", ">= 29.0.0")
    no_end["vulnerabilities"][0]["patched_versions"] = "36.0.5, 41.0.1"
    network.projects["bytecodealliance/wasmtime"].append(no_end)
    said, state = run(network, "2026-12-18T00:00:00Z")
    assert "GHSA-no-end" not in said, said
    assert (
        "GHSA-in of 17 December 2026, high: Winch 7. It concerns the version" in said and "wasmtime 48.0.12" in said
    ), said
    assert "GHSA-unclear" in said and "GHSA-out" not in said and "GHSA-other" not in said, said
    # The database gets the same fault days later under another name. An ignored and an unmaintained one are no news.
    network.faults = {
        "RUSTSEC-2026-0693": fault("RUSTSEC-2026-0693", ["GHSA-in"], "wasmtime"),
        "RUSTSEC-2026-0001": fault("RUSTSEC-2026-0001", []),
        "RUSTSEC-2026-0002": fault("RUSTSEC-2026-0002", [], kind="unmaintained"),
        "GHSA-ignored": fault("GHSA-ignored", ["RUSTSEC-2026-0001"]),
    }
    said, state = run(network, "2026-12-18T12:00:00Z", state)
    assert "RUSTSEC" not in said and "GHSA" not in said, said
    network.faults["GHSA-png"] = fault("GHSA-png", ["CVE-2026-6"], kind="unsound")
    said, state = run(network, "2026-12-18T12:00:00Z", state)
    assert "- png 1.0.0: GHSA-png of 1 December 2026, no severity given: Overflow. Mended in: 1.0.1." in said, said

    # A source that fails is named once a day, the others are read, and what it had is reported later.
    network = FakeNetwork(OLD_PINS)
    network.broken = {"foundation-security-advisories"}
    said, state = run(network, "2026-12-09T22:30:00Z")
    assert "Could not read Mozilla's advisories: URLError" in said and "mozjs_sys 153.9.0-1" in said, said
    assert run(network, "2026-12-09T23:30:00Z", state)[0] == "", "the same day"
    assert "NOT CHECKED" in run(network, "2026-12-10T22:30:00Z", state)[0], "the next day"
    network.broken = set()
    said, _ = run(network, "2026-12-10T22:30:00Z", state)
    assert "- mozjs: CVE-2026-1," in said and "CVE-2026-85" not in said, said
    network.broken = {"project-sisu"}
    assert "nothing was compared" in run(network, "2026-12-10T22:30:00Z")[0]
    network.broken = {"png"}
    said, state = run(network, "2026-12-09T22:30:00Z")
    assert (
        "Could not read the releases on crates.io: ValueError: png (URLError" in said and "wasmtime 52.0.0" in said
    ), said
    network.broken = set()
    assert run(network, "2026-12-09T22:30:00Z", state)[0] == "", "what was found beside a failure is remembered"

    # One advisory that cannot be read is named and hides no other. It is tried again, and what it has is said then.
    broken = ESR.replace("    title: 'Site", "    name: 'Site")
    unreadable = "Could not read Mozilla's advisory announce/2026/mfsa2026-138.yml: ValueError"
    network = FakeNetwork(OLD_PINS)
    network.files["mfsa2026-138.yml"] = broken
    old = network.files["mfsa2026-100.yml"]
    network.files["mfsa2026-100.yml"] = old.replace("announced: ", "announced: on ")
    said, state = run(network, "2026-12-09T22:30:00Z")
    assert unreadable in said and "mfsa2026-100.yml: ValueError" in said and "CVE-2026-5," in said, said
    assert run(network, "2026-12-09T23:30:00Z", state)[0] == "", "the same day"
    said, state = run(network, "2026-12-25T22:30:00Z", state)
    assert unreadable in said and "CVE-2026-5," not in said, said
    # Mended weeks later: what was new at the first run is said, and what was old then is not.
    network.files.update({"mfsa2026-138.yml": ESR, "mfsa2026-100.yml": old})
    said, state = run(network, "2026-12-30T22:30:00Z", state)
    assert "- mozjs: CVE-2026-1," in said and "- webrender: CVE-2026-135502," in said, said
    assert "CVE-2026-85" not in said and "NOT CHECKED" not in said and not state["unread"], said
    # What has been read is not read again.
    network.asked.clear()
    assert run(network, "2026-12-30T23:30:00Z", state)[0] == ""
    assert not [url for url in network.asked if "/main/announce/" in url], network.asked
    # The same after the first run, with a new one that cannot be read beside a new one that can.
    network.files["mfsa2026-151.yml"] = broken.replace("CVE-2026-", "CVE-2026-6").replace("138", "151")
    network.files["mfsa2026-152.yml"] = MAINLINE.replace("CVE-2026-", "CVE-2026-7")
    said, state = run(network, "2026-12-31T05:30:00Z", state)
    assert "announce/2026/mfsa2026-151.yml: ValueError" in said and "CVE-2026-75," in said, said
    network.files["mfsa2026-151.yml"] = ESR.replace("CVE-2026-", "CVE-2026-6")
    said, state = run(network, "2026-12-31T11:30:00Z", state)
    assert "- mozjs: CVE-2026-61," in said and "- webrender: CVE-2026-6135502," in said, said
    assert "CVE-2026-75," not in said, said
    # One that is there before its day is read again on that day.
    network.files["mfsa2027-1.yml"] = MAINLINE.replace("December 08, 2026", "January 02, 2027").replace(
        "2026-", "2027-"
    )
    said, state = run(network, "2027-01-01T11:30:00Z", state)
    assert said == "", said
    assert "CVE-2027-5," in run(network, "2027-01-02T11:30:00Z", state)[0]

    # The forms in which these files are typed.
    typed = read_advisory(ESR)
    assert [fault["bugs"] for fault in typed["faults"]] == [["2000001"], ["2054707"], ["2000002"], ["2000003"]]
    head, entries = ESR.split("advisories:\n")
    deeper = entries.replace("\n    ", "\n     ")
    assert deeper != entries and read_advisory(f"{head}advisories:\n{deeper}") == typed, "fields with 5 spaces"
    mixed = deeper.replace("     title: 'Use", "    title: 'Use", 1).replace("     impact", "    impact", 1)
    mixed = mixed.replace("     reporter", "    reporter", 1).replace("     bugs", "    bugs", 1)
    assert read_advisory(f"{head}advisories:\n{mixed}") == typed, "one entry with 4 spaces, the others with 5"
    wide = "".join(f"  {line}\n" for line in entries.splitlines())
    assert read_advisory(f"{head}advisories:\n{wide}") == typed, "names with 4 spaces"
    for date in ("December 8th, 2026", "December 08, 2026"):
        assert read_advisory(ESR.replace("December 08, 2026", date)) == typed, date
    for date, number in (("1st", 1), ("2nd", 2), ("3rd", 3), ("15th", 15)):
        assert read_advisory(ESR.replace("08", date, 1))["announced"].day == number, date
    title = "title: Incorrect boundary conditions in the Layout component"
    for form in (
        "title: |\n      Incorrect boundary conditions in the Layout component",
        title.replace(" in ", "\n      in "),
    ):
        assert read_advisory(ESR.replace(title, form)) == typed, form
    said_so = "    description: |\n      A text.\n      title: Not the title\n    bugs:\n"
    assert read_advisory(ESR.replace("    bugs:\n", said_so)) == typed, "a description that looks like a field"
    for right, wrong in (
        ("  CVE-2026-2:", "  CVE-2026-2: x"),
        ("  CVE-2026-2:", " CVE-2026-2:"),
        ("    reporter: Mozilla", "    reporter Mozilla"),
    ):
        try:
            read_advisory(ESR.replace(right, wrong))
        except ValueError:
            continue
        raise AssertionError(f"a line that cannot be read was passed over: {wrong}")

    # In January the folder of the year may not be there yet. Any other folder that is missing is a failure.
    network = FakeNetwork(OLD_PINS)
    network.missing = {"/contents/announce/2027"}
    said, _ = run(network, "2027-01-01T05:30:00Z")
    assert "NOT CHECKED" not in said and "- mozjs: CVE-2026-1," in said, said
    assert "advisories: HTTPError" in run(network, "2027-02-01T05:30:00Z")[0]
    network.missing = {"/contents/announce/2026"}
    assert "advisories: HTTPError" in run(network, "2027-01-01T05:30:00Z")[0]

    # A change to a Rust package that Firefox has a copy of.
    network = FakeNetwork(OLD_PINS)
    network.commits["third_party/rust"] = [("d" * 40, "2026-12-01T10:00:00Z", "Bug 2000003 - Update.")]
    said, _ = run(network, "2026-12-09T22:30:00Z")
    assert "- a Rust package that Firefox has a copy of: CVE-2026-3," in said, said

    # Commits on the second page.
    network = FakeNetwork(OLD_PINS)
    network.commits["servo"] = [(f"{n:040}", "2026-12-08T10:00:00Z", f"Change {n}.") for n in range(101)]
    assert "Change 100." in run(network, "2026-12-09T22:30:00Z")[0]

    # Several versions of one package: each is looked at.
    network = FakeNetwork({**OLD_PINS, "wasmtime": "52.0.0 48.0.11"})
    network.projects["bytecodealliance/wasmtime"] = [wasmtime("GHSA-in", ">= 37.0.0, < 48.0.12")]
    said, _ = run(network, "2026-12-23T22:30:00Z")
    assert "- wasmtime 48.0.12 of" in said and "we have 52.0.0, 48.0.11" in said, said
    assert "GHSA-in of 17 December 2026, high: Winch 7. It concerns the version" in said, said

    # What Servo has.
    network = FakeNetwork(OLD_PINS)
    network.servo = lock_of({"wasmtime": "52.0.0"})
    said, _ = run(network, "2026-12-23T22:30:00Z")
    assert "- wasmtime 52.0.0 of 21 December 2026 (WebAssembly for Boa): we have 48.0.11. Servo has it too." in said, (
        said
    )
    assert "- wasmtime 48.0.12 of 17 December 2026 (WebAssembly for Boa): we have 48.0.11. Servo has 52.0.0." in said, (
        said
    )

    # A watched package that is gone from Cargo.lock.
    network = FakeNetwork({**OLD_PINS, "gif": ""})
    assert "gif (ValueError: it is watched and is not in Cargo.lock" in run(network, "2026-12-09T22:30:00Z")[0]

    # Advisories that were taken back, and one of Servo's own packages, which are not from somewhere else.
    network = FakeNetwork(OLD_PINS)
    network.projects["bytecodealliance/wasmtime"] = [
        {**wasmtime("GHSA-back", "< 48.0.12"), "withdrawn_at": "2026-12-18T00:00:00Z"}
    ]
    network.projects["servo/servo"] = [wasmtime("GHSA-servo", "< 0.9.0", "servo-net")]
    network.faults = {
        "GHSA-gone": {**fault("GHSA-gone", []), "withdrawn": "2026-12-02T00:00:00Z"},
        "GHSA-stays": fault("GHSA-stays", []),
    }
    said, _ = run(network, "2026-12-18T12:00:00Z")
    assert "GHSA-back" not in said and "GHSA-gone" not in said and "GHSA-stays" in said, said
    assert "GHSA-servo" in said and "The versions do not say" in said, said

    # Answers of osv.dev that are not whole.
    network.altered = {"querybatch": lambda answer: {"results": answer["results"][:-1]}}
    assert "osv.dev did not answer for every package" in run(network, "2026-12-18T12:00:00Z")[0]
    network.altered = {
        "querybatch": lambda answer: {"results": [{**r, "next_page_token": "x"} for r in answer["results"]]}
    }
    assert "than one answer holds" in run(network, "2026-12-18T12:00:00Z")[0]

    # A published build with decoders of sound and video.
    network = FakeNetwork(OLD_PINS)
    network.workflow += "    ./mach build --release\n"
    assert "no longer made with" in run(network, "2026-12-09T22:30:00Z")[0]

    # Versions and ranges.
    assert in_range((48, 0, 12, 0), "< 48.0.12") is False and in_range((48, 0, 12, 0), "<= 48.0.12") is True
    assert in_range((51, 0, 0, 0), "51.0.0") is True and in_range((51, 0, 0, 0), "> 51") is False
    assert in_range((1, 0, 0, 0), "") is None and version_of("1.0.0-rc.1") is None
    assert line_of((0, 37, 1, 0)) != line_of((0, 38, 0, 0)) and line_of((48, 1, 0, 0)) == line_of((48, 0, 0, 0))
    fixes = "36.0.5, 40.0.3, 41.0.1"
    assert holds_a_fix((48, 0, 12, 0), fixes) and holds_a_fix((40, 0, 3, 0), fixes)
    assert not holds_a_fix((40, 0, 2, 0), fixes) and not holds_a_fix((37, 0, 9, 0), fixes)
    assert not holds_a_fix((48, 0, 12, 0), "") and not holds_a_fix((48, 0, 12, 0), "36.0.5, main")

    # The file of the state.
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "state.json")
        assert read_state(path) is None
        write_state(path, state)
        assert read_state(path) == state
        with open(path, "w", encoding="utf-8") as file:
            file.write("{}")
        try:
            read_state(path)
        except ValueError:
            pass
        else:
            raise AssertionError("a file without a state was taken for one")
        # The program itself, twice: the second run knows what the first one said.
        os.remove(path)
        outputs = []
        for _ in range(2):
            with contextlib.redirect_stdout(io.StringIO()) as output:
                assert main(["--state", path], FakeNetwork(OLD_PINS)) == 0
            outputs.append(output.getvalue())
        assert "mozjs_sys 153.9.0-1" in outputs[0] and outputs[1] == "", outputs

    print("OK: the self-test of security_releases.py passed.")
    return 0


def main(arguments: list[str], fetch: Fetch = fetch_from_network) -> int:
    parser = argparse.ArgumentParser(description="Says which security releases of the code that we pin are new.")
    parser.add_argument("--state", metavar="FILE", help="what has been reported; made by the first run")
    parser.add_argument("--lock", metavar="FILE", help="this Cargo.lock instead of the one on dev")
    parser.add_argument("--as-of", metavar="TIME", help="what a first run at this time would have said")
    parser.add_argument("--self-test", action="store_true", help="run the tests, without a network")
    options = parser.parse_args(arguments)
    if options.self_test:
        return self_test()
    if options.as_of and options.state:
        parser.error("--as-of remembers nothing: leave --state out")

    now = moment(options.as_of) if options.as_of else datetime.datetime.now(datetime.timezone.utc)
    lock = None
    if options.lock:
        with open(options.lock, encoding="utf-8") as file:
            lock = file.read()
    check = Check(fetch, now, read_state(options.state) if options.state else None, bool(options.as_of))
    check.run(lock)
    sys.stdout.write(check.report())
    sys.stdout.flush()
    if options.state:
        write_state(options.state, check.state())
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
