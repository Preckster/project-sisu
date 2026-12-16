// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A made-up history for the examples: the makers' keys (test keys), two releases, eight days of
// indexes (numbers 405 to 412; the fingerprints of the indexes before them are made up), and what
// an attacker makes with the keys they hold. Every value is made up.

import * as m from "./model.mjs";

export const TODAY = "2027-03-03";
export const KIND = "windows-x86_64";

export const KEY = Object.fromEntries(
  ["root-a", "root-b", "root-c", "root-d", "release-1", "release-2", "daily-1", "daily-2"].map((name) => [name, m.testKey(name)]),
);
// The attacker's own keys. They carry the makers' names, since a name costs nothing.
export const OWN = {
  "root-a": { ...m.testKey("attacker root 1"), name: "root-a" },
  "root-b": { ...m.testKey("attacker root 2"), name: "root-b" },
  "root-c": { ...m.testKey("attacker root 3"), name: "root-c" },
  "release-1": { ...m.testKey("attacker release"), name: "release-1" },
  "daily-1": { ...m.testKey("attacker daily"), name: "daily-1" },
};

const opens = (...names) => Object.fromEntries(names.map((name) => [name, KEY[name].open]));

// ---- Keys statements ------------------------------------------------------------------------------

export function keysStatement(number, issued, { root = ["root-a", "root-b", "root-c"], release = ["release-1"], daily = ["daily-1"], days = m.KEYS_DAYS, sets = null } = {}) {
  return m.write({
    kind: "keys",
    number,
    issued,
    good_until: m.addDays(issued, days),
    root: sets?.root ?? opens(...root),
    root_needed: 2,
    release: sets?.release ?? opens(...release),
    daily: sets?.daily ?? opens(...daily),
  });
}

// Statement 1 is the one inside the browser. 2 replaces the daily key, 3 a root key that was lost,
// and 4 the release key.
export const KEYS = {
  1: m.part("keys", keysStatement(1, "2026-12-01"), [KEY["root-a"], KEY["root-b"]]),
  2: m.part("keys", keysStatement(2, "2027-03-04", { daily: ["daily-2"] }), [KEY["root-a"], KEY["root-b"]]),
  3: m.part("keys", keysStatement(3, "2027-06-01", { root: ["root-a", "root-b", "root-d"], daily: ["daily-2"] }), [KEY["root-a"], KEY["root-b"]]),
  4: m.part("keys", keysStatement(4, "2027-09-01", { root: ["root-a", "root-b", "root-d"], daily: ["daily-2"], release: ["release-2"] }), [KEY["root-b"], KEY["root-d"]]),
};

// ---- Release statements -----------------------------------------------------------------------------

export const hexOf = (text) => m.sha256(Buffer.from(text, "utf8"));

export function entryFor(version, kind) {
  const windows = kind === "windows-x86_64";
  return {
    version,
    file: `browser-${version}-${kind}.${windows ? "zip" : "tar.gz"}`,
    length: windows ? 61234567 : 58765432,
    sha256: hexOf(`package ${version} ${kind}`),
    unpacked: windows ? 187654321 : 176543210,
    urgent: false,
  };
}

export function releaseStatement(number, issued, version, { days = m.RELEASE_DAYS, change = null } = {}) {
  const browser = { "windows-x86_64": entryFor(version, "windows-x86_64"), "linux-x86_64": entryFor(version, "linux-x86_64") };
  if (change) change(browser);
  return m.write({ kind: "release", number, issued, good_until: m.addDays(issued, days), browser });
}

export const RELEASE = {
  56: m.part("release", releaseStatement(56, "2027-02-10", "1.4.1"), [KEY["release-1"]]),
  57: m.part("release", releaseStatement(57, "2027-03-02", "1.4.2"), [KEY["release-1"]]),
};

// ---- Indexes ----------------------------------------------------------------------------------------

export const listsOf = (day) => ({ date: day, length: 4000000 + Number(day.slice(-2)) * 1000, sha256: hexOf(`lists of ${day}`) });

// One index. `earlier` is the list of fingerprints before it, oldest first, counted back from
// `serial`; left out, it is what the history gives. `change` changes what the daily statement says
// before it is written and signed, and `raw` changes its text, so that a statement can be signed
// that is not in the form in which the makers' programs write one.
export function index({ serial, issued, goodUntil = null, keysParts = [KEYS[1]], releasePart, lists = null, earlier = null, signer = KEY["daily-1"], change = null, raw = null }) {
  let statement = m.dailyStatement({ serial, issued, goodUntil, keysPart: keysParts[keysParts.length - 1], releasePart, lists: lists ?? listsOf(issued), earlier: earlier ?? fingerprintsBefore(serial) });
  if (change) statement = m.write(change(JSON.parse(statement.toString("utf8"))));
  if (raw) statement = Buffer.from(raw(statement.toString("utf8")), "utf8");
  const dailyPart = m.part("daily", statement, [signer]);
  return { file: m.assemble([...keysParts, releasePart, dailyPart]), fingerprint: m.fingerprintOf(statement), serial, dailyPart };
}

// The honest history: index 405 on 23 February 2027, one a day, to index 412 on 2 March.
export const FIRST = 405;
export const LAST = 412;
export const HISTORY = [];
// The fingerprint of an index: of the history where it is in it, and made up elsewhere.
export const earlierOf = (serial) => HISTORY[serial]?.fingerprint ?? hexOf(`index ${serial}`);
// The fingerprints that index `serial` names: of the 60 before it, or of all while there are fewer.
export function fingerprintsBefore(serial) {
  const list = [];
  for (let at = Math.max(1, serial - m.BEFORE_MAX); at < serial; at += 1) list.push(earlierOf(at));
  return list;
}
for (let serial = FIRST; serial <= LAST; serial += 1) {
  const issued = m.addDays("2027-02-23", serial - FIRST);
  const made = index({ serial, issued, releasePart: serial === LAST ? RELEASE[57] : RELEASE[56] });
  HISTORY[serial] = { ...made, issued };
}

// ---- Copies ---------------------------------------------------------------------------------------------

export const where = (more = {}) => ({ running: "1.4.1", kind: KIND, today: TODAY, readsVersions: true, ...more });

// A copy that has used every honest index up to `serial`, each on the day after it was made.
export function copyAt(serial, more = {}) {
  let copy = m.newCopy(KEYS[1].bytes);
  for (let at = FIRST; at <= serial; at += 1) {
    const answer = m.offerIndex(copy, HISTORY[at].file, where({ today: m.addDays(HISTORY[at].issued, 1) }));
    if (!answer.index.used) throw new Error(`the honest index ${at} was not used: ${answer.index.why}`);
    copy = answer.keep;
  }
  return { ...copy, ...more };
}

export function freeze(value) {
  if (value && typeof value === "object" && !Buffer.isBuffer(value) && !Object.isFrozen(value)) {
    Object.freeze(value);
    Object.values(value).forEach(freeze);
  }
  return value;
}

// ---- Packages ---------------------------------------------------------------------------------------------

// What an unpacking of a good package for Windows finds. The names of the libraries are made up.
export function goodFiles(extra = []) {
  return [
    "browser.exe",
    "package-info.json",
    "LICENSE",
    "LICENCES.html",
    "TERMS.txt",
    "PRIVACY.txt",
    "SOURCE.txt",
    "README.txt",
    "lists/blocker-lists.gz",
    "licences/index.txt",
    "licences/runtime.txt",
    "angle.dll",
    "runtime.dll",
    ...extra,
  ];
}

export function goodPackage(entry, change = null) {
  const names = goodFiles();
  const arrived = {
    length: entry.length,
    sha256: entry.sha256,
    readable: true,
    entries: [{ name: "lists", kind: "folder", size: 0 }, { name: "licences", kind: "folder", size: 0 }, ...names.map((name) => ({ name, kind: "file", size: name === "browser.exe" ? 150000000 : 1000000 }))],
    info: { version: entry.version, kind: KIND, files: [...names] },
    answers: entry.version,
  };
  if (change) change(arrived);
  return arrived;
}

// ---- The attacker ----------------------------------------------------------------------------------------------

// What an attacker who can answer for the host makes, with the keys they hold. `holds` is a list of
// names of the makers' keys; for every other key the attacker uses one of their own under that name.
export function attacker(holds) {
  const key = (name) => (holds.includes(name) ? KEY[name] : OWN[name]);
  const roots = ["root-a", "root-b", "root-c"].filter((name) => holds.includes(name));
  const twoRoots = roots.length >= 2 ? roots.slice(0, 2).map((name) => KEY[name]) : [key("root-a"), key("root-b")];
  return {
    key,
    // An index that follows the honest history up to `after`, with a release statement and lists of
    // the attacker's choosing.
    next({ after = LAST, releasePart = RELEASE[57], lists = null, keysParts = [KEYS[1]], serial = after + 1, earlier = null, issued = TODAY, signer = null }) {
      return index({ serial, issued, keysParts, releasePart, lists: lists ?? { date: issued, length: 4321000, sha256: hexOf("lists of the attacker") }, earlier: earlier ?? fingerprintsBefore(serial), signer: signer ?? key("daily-1") });
    },
    // A release statement that names the attacker's program as version 1.4.3.
    release(number = 58) {
      const bytes = releaseStatement(number, TODAY, "1.4.3", { change: (browser) => Object.values(browser).forEach((entry) => (entry.sha256 = hexOf(`the attacker's program ${entry.file}`))) });
      return m.part("release", bytes, [key("release-1")]);
    },
    // A keys statement 2 that names keys of the attacker's for the daily and the release statements.
    keys() {
      const bytes = keysStatement(2, TODAY, { sets: { root: opens("root-a", "root-b", "root-c"), release: { "release-1": OWN["release-1"].open }, daily: { "daily-1": OWN["daily-1"].open } } });
      return m.part("keys", bytes, twoRoots);
    },
  };
}
