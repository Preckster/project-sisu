// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A model of the updater's rules (docs/design/updater.md). It is a throwaway, written so that the
// rules can be run against each other before anything is built. The signatures are real Ed25519
// signatures, made with keys that are worked out from their names: test keys, which everybody can
// make again, and which must never be in a release (rule VK9).

import { createHash, createPrivateKey, createPublicKey, sign as edSign, verify as edVerify } from "node:crypto";

// ---- The numbers of the rules ----------------------------------------------------------------

export const FIRST_LINE = "signed-index 1";
export const INDEX_MAX = 64000; // bytes: rule UC6 of own requests
export const STATEMENT_MAX = 16000; // bytes of one statement (VI2)
export const KEYS_PARTS_MAX = 32; // keys statements in one index (VI2)
export const SIGNATURES_MAX = 8; // signatures under one statement (VI2)
export const ROOT_KEYS = [3, 8]; // how many root keys a keys statement names (VK2)
export const ROOT_NEEDED_MIN = 2; // how many of them sign (VK2)
export const OTHER_KEYS = [1, 4]; // release keys, and daily keys (VK3, VK4)
export const BEFORE_MAX = 60; // fingerprints of earlier indexes in an index: these many, or all while there are fewer (VS2)
export const INDEX_DAYS = 14; // an index is good for this long when it is made (VI6)
export const INDEX_DAYS_MAX = 31; // and never used if it claims more (VC7)
export const RELEASE_DAYS = 45; // a release statement, when it is made (VI5)
export const RELEASE_DAYS_MAX = 62; // (VC10)
export const KEYS_DAYS = 400; // a keys statement, when it is made, and never more (VK6, VC3)
export const PACKAGE_MAX = 512 * 1024 * 1024; // bytes of a package (VC11)
export const UNPACKED_MAX = 2 * 1024 * 1024 * 1024; // bytes of a package, unpacked (VC11)
export const ENTRIES_MAX = 20000; // files and folders in a package (VP3)
export const SPACE_MARGIN = 64 * 1024 * 1024; // free space beyond the package and what it unpacks to (VD6)
export const STARTS_BEFORE_GOING_BACK = 2; // starts of a new version that does not come up (VA5)
export const EVIDENCE_MAX = 8; // answers that disagreed, kept as evidence (VS3)
export const FAILED_DAYS = 14; // days without a release statement that could be used, before About says so (UV4, VC8)
export const ISSUED_AHEAD = 1; // days by which the day a statement was made may be ahead of the computer's clock (VC7, VC10)
export const NOT_GOT_DAYS = 14; // days for which a newer version may be known and not arrive, before About says so (VD9)
export const NOT_GOT_DAYS_URGENT = 2; // the same, for a version that is marked as urgent (VD9)
export const HELD_BACK_DAYS = 14; // days before a package that failed on this computer is tried again by itself (VP7, VA5)
export const TAKEN_BACK_MAX = 8; // versions that one entry of a release statement may take back (VI5, VA1)

// ---- Days ------------------------------------------------------------------------------------

const DAY = /^[0-9]{4}-[0-9]{2}-[0-9]{2}$/;

export function isDay(text) {
  if (typeof text !== "string" || !DAY.test(text)) return false;
  const date = new Date(`${text}T00:00:00Z`);
  return !Number.isNaN(date.getTime()) && date.toISOString().slice(0, 10) === text;
}

export function daysBetween(from, to) {
  return Math.round((Date.parse(`${to}T00:00:00Z`) - Date.parse(`${from}T00:00:00Z`)) / 86400000);
}

export function addDays(day, count) {
  return new Date(Date.parse(`${day}T00:00:00Z`) + count * 86400000).toISOString().slice(0, 10);
}

// ---- Hashes, keys and signatures ----------------------------------------------------------------

export const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

const PRIVATE_PREFIX = Buffer.from("302e020100300506032b657004220420", "hex");
const PUBLIC_PREFIX = Buffer.from("302a300506032b6570032100", "hex");

// A test key, worked out from its name. Anybody can make it again, which is the point.
export function testKey(name) {
  const seed = createHash("sha256").update(`test key, never in a release: ${name}`).digest();
  const secret = createPrivateKey({ key: Buffer.concat([PRIVATE_PREFIX, seed]), format: "der", type: "pkcs8" });
  const open = createPublicKey(secret).export({ format: "der", type: "spki" }).subarray(-32);
  return { name, secret, open: open.toString("base64") };
}

// What is signed is the statement's bytes behind one line that says what kind of statement it is, so
// that a signature under one kind can never be taken for a signature under another (VI3).
export function signedBytes(kind, bytes) {
  return Buffer.concat([Buffer.from(`${FIRST_LINE} ${kind}\n`, "ascii"), bytes]);
}

export function sign(key, kind, bytes) {
  return edSign(null, signedBytes(kind, bytes), key.secret).toString("base64");
}

const KEY_TEXT = /^[A-Za-z0-9+/]{43}=$/;
const SIGNATURE_TEXT = /^[A-Za-z0-9+/]{86}==$/;

export function fits(open, kind, bytes, signature) {
  if (typeof open !== "string" || !KEY_TEXT.test(open) || !SIGNATURE_TEXT.test(signature)) return false;
  const key = createPublicKey({ key: Buffer.concat([PUBLIC_PREFIX, Buffer.from(open, "base64")]), format: "der", type: "spki" });
  return edVerify(null, signedBytes(kind, bytes), key, Buffer.from(signature, "base64"));
}

// ---- Writing statements and an index (the makers' side) -------------------------------------------

export const write = (statement) => Buffer.from(`${JSON.stringify(statement, null, 1)}\n`, "utf8");

export function part(kind, bytes, signers) {
  return { kind, bytes, signatures: signers.map((key) => [key.name, sign(key, kind, bytes)]) };
}

export function assemble(parts) {
  const pieces = [Buffer.from(`${FIRST_LINE}\n`, "ascii")];
  for (const one of parts) {
    pieces.push(Buffer.from(`${one.kind} ${one.bytes.length}\n`, "ascii"), one.bytes, Buffer.from("\n", "ascii"));
    for (const [name, signature] of one.signatures) pieces.push(Buffer.from(`sig ${name} ${signature}\n`, "ascii"));
  }
  return Buffer.concat(pieces);
}

export const fingerprintOf = (dailyBytes) => sha256(dailyBytes);

// The daily statement, as the publisher writes it (VI6). `earlier` holds the fingerprints of the
// indexes before this one, oldest first, with the serial number of the first.
export function dailyStatement({ serial, issued, goodUntil, keysPart, releasePart, lists, earlier }) {
  const keys = JSON.parse(keysPart.bytes.toString("utf8"));
  const release = JSON.parse(releasePart.bytes.toString("utf8"));
  const kept = earlier.slice(-BEFORE_MAX);
  return write({
    kind: "daily",
    serial,
    issued,
    good_until: goodUntil ?? addDays(issued, INDEX_DAYS),
    keys: { number: keys.number, sha256: sha256(keysPart.bytes) },
    release: { number: release.number, sha256: sha256(releasePart.bytes) },
    lists,
    before: { from: serial - kept.length, sha256: kept },
  });
}

// ---- Reading an index (the browser's side) --------------------------------------------------------

const HEAD = /^(keys|release|daily) ([1-9][0-9]{0,4})$/;
const SIGNATURE_LINE = /^sig ([a-z0-9][a-z0-9-]{0,31}) ([A-Za-z0-9+/]{86}==)$/;

// The form of the file, and nothing of what it says (VC2). Returns { parts } or { error }.
export function takeApart(file) {
  let at = 0;
  const line = () => {
    const end = file.indexOf(0x0a, at);
    if (end < 0) return null;
    const text = file.subarray(at, end).toString("latin1");
    at = end + 1;
    return text;
  };
  if (line() !== FIRST_LINE) return { error: "its first line is not the one this version knows (VC2)" };
  const parts = [];
  while (at < file.length) {
    const head = HEAD.exec(line() ?? "");
    if (!head) return { error: "a part does not begin as a part begins (VC2)" };
    const length = Number(head[2]);
    if (length > STATEMENT_MAX) return { error: "a statement is longer than a statement may be (VC2)" };
    if (at + length + 1 > file.length || file[at + length] !== 0x0a) return { error: "a statement is not as long as its line says (VC2)" };
    const bytes = file.subarray(at, at + length);
    at += length + 1;
    const signatures = [];
    while (at < file.length && file.subarray(at, at + 4).toString("latin1") === "sig ") {
      const found = SIGNATURE_LINE.exec(line() ?? "");
      if (!found) return { error: "a signature line is not in the form of one (VC2)" };
      signatures.push([found[1], found[2]]);
    }
    if (signatures.length < 1 || signatures.length > SIGNATURES_MAX) return { error: "a statement has no signature, or more than eight (VC2)" };
    parts.push({ kind: head[1], bytes, signatures });
  }
  const kinds = parts.map((one) => one.kind);
  const keys = kinds.filter((kind) => kind === "keys").length;
  const inOrder = kinds.length === keys + 2 && kinds[keys] === "release" && kinds[keys + 1] === "daily" && kinds.slice(0, keys).every((kind) => kind === "keys");
  if (!inOrder || keys < 1 || keys > KEYS_PARTS_MAX) return { error: "its parts are not keys statements, one release statement and one daily statement, in that order (VC2)" };
  return { parts };
}

// A statement is read only if it is written in the one way the makers' programs write it (VI3):
// what was read, written out again, must be the same bytes. So no member stands twice, no number
// is written in another way than in plain digits, and what a person reads in it is what is read here.
export function read(bytes, kind) {
  let statement;
  try {
    statement = JSON.parse(bytes.toString("utf8"));
  } catch {
    return null;
  }
  if (statement === null || typeof statement !== "object" || Array.isArray(statement) || statement.kind !== kind) return null;
  if (!write(statement).equals(bytes)) return null;
  return statement;
}

const isCount = (value, least = 1) => Number.isSafeInteger(value) && value >= least;
const HEX = /^[0-9a-f]{64}$/;
const KEY_NAME = /^[a-z0-9][a-z0-9-]{0,31}$/;

function keySet(set, [least, most]) {
  if (set === null || typeof set !== "object" || Array.isArray(set)) return false;
  const names = Object.keys(set);
  if (names.length < least || names.length > most) return false;
  return names.every((name) => KEY_NAME.test(name) && typeof set[name] === "string" && KEY_TEXT.test(set[name]));
}

// What a keys statement must hold to be one (VK6). The built-in statement is held to it at build time.
export function keysWellFormed(statement) {
  if (!statement) return false;
  if (!isCount(statement.number) || !isDay(statement.issued) || !isDay(statement.good_until)) return false;
  const days = daysBetween(statement.issued, statement.good_until);
  if (days < 0 || days > KEYS_DAYS) return false;
  if (!keySet(statement.root, ROOT_KEYS) || !keySet(statement.release, OTHER_KEYS) || !keySet(statement.daily, OTHER_KEYS)) return false;
  // One key stands once: under one name, and in one set. A key that stood in two sets would let
  // the weaker keeping decide for both.
  const all = [...Object.values(statement.root), ...Object.values(statement.release), ...Object.values(statement.daily)];
  if (new Set(all).size !== all.length) return false;
  return isCount(statement.root_needed, ROOT_NEEDED_MIN) && statement.root_needed <= Object.keys(statement.root).length;
}

// How many different keys of a set have signed these bytes. A key counts once, however often its
// name stands under the statement.
export function signedBy(set, kind, bytes, signatures) {
  const counted = new Set();
  for (const [name, signature] of signatures) {
    if (Object.hasOwn(set, name) && fits(set[name], kind, bytes, signature)) counted.add(set[name]);
  }
  return counted.size;
}

// One step (VC3): does `one`, read as `statement`, follow on the keys statement `now`? The root
// keys before it are asked first, and nothing of what it says is used until they have signed.
function stepFails(now, one, statement) {
  if (signedBy(now.statement.root, "keys", one.bytes, one.signatures) < now.statement.root_needed) return "a keys statement is not signed by enough of the root keys before it (VC3)";
  if (!keysWellFormed(statement)) return "a keys statement does not hold what one must hold (VC3)";
  if (signedBy(statement.root, "keys", one.bytes, one.signatures) < statement.root_needed) return "a keys statement is not signed by enough of its own root keys (VC3)";
  return null;
}

// From the keys statement that is kept to the newest one that the index holds, one step at a time
// (VC3). Returns { bytes, statement, steps, gone } and, where the index cannot be used, { error }
// as well: the steps that held before the fault are kept all the same.
export function followKeys(keptBytes, parts, today) {
  const first = read(keptBytes, "keys");
  let now = { bytes: keptBytes, statement: first };
  const steps = [];
  const gone = { daily: [], release: [] };
  const fail = (error) => ({ error, ...now, steps, gone });
  if (!first) return fail("the keys statement that is kept cannot be read (VC12)");
  let newest = 0;
  for (const one of parts.filter((each) => each.kind === "keys")) {
    const statement = read(one.bytes, "keys");
    if (!statement || !isCount(statement.number)) return fail("a keys statement cannot be read (VC3)");
    if (newest && statement.number !== newest + 1) return fail("the keys statements in the index do not follow one another (VC3)");
    newest = statement.number;
    if (statement.number < now.statement.number) continue;
    if (statement.number === now.statement.number) {
      if (!one.bytes.equals(now.bytes)) return fail("it holds another keys statement under the number of the one that is kept (VC3)");
      continue;
    }
    if (statement.number !== now.statement.number + 1) return fail("a keys statement is missing between the one that is kept and the one in the index (VC3)");
    const fault = stepFails(now, one, statement);
    if (fault) return fail(fault);
    // The keys that the statement before named and this one does not: by the key, not by its name.
    // A key that goes at one step is gone, even if a later step names it again (VK8).
    for (const kind of ["daily", "release"]) {
      gone[kind].push(...Object.values(now.statement[kind]).filter((open) => !Object.values(statement[kind]).includes(open)));
    }
    now = { bytes: one.bytes, statement };
    steps.push({ kind: "keys", bytes: one.bytes, signatures: one.signatures.map((pair) => [...pair]) });
  }
  if (newest < now.statement.number) return fail("its newest keys statement is older than the one that is kept (VC3)");
  if (now.statement.good_until < today) return fail("the last day of the keys statement has passed (VC3)");
  return { ...now, steps, gone };
}

// ---- What the browser keeps (VC12) ------------------------------------------------------------------

export function newCopy(builtInKeys) {
  return {
    keys: builtInKeys, // the bytes of the keys statement in force
    keysSteps: [], // the keys statements it followed since the one inside the build, each with its signatures (VK7)
    serial: null, // of the last index that was used
    fingerprint: null, // of that index
    before: null, // the fingerprints that index names for those before it: { from, sha256 }
    lastIndex: null, // that index, whole, as it arrived (VS3)
    dailyKey: null, // the daily key it came under (VK8)
    indexDay: null, // the day it was used
    indexMade: null, // the day it says it was made: numbers and days go up together (VS3)
    releaseNumber: null, // of the last release statement that could be used
    releaseKey: null, // the release key it came under (VK8)
    releaseDay: null, // the day it was used
    noReleaseSince: null, // in a copy that has used none yet: the first day on which it used an index and could use no release statement (VC8)
    named: null, // the entry for this kind of computer of the last release statement used, if it names a newer version (VD9)
    newerSince: null, // the day since which a newer version is known and has not arrived (VD9)
    fetchedLists: null, // { sha256, date, daily } of a lists file in the profile: under which daily key it came
    staged: null, // { version, sha256, release } of a package that waits: under which release key it came
    unusable: [], // SHA-256 of packages that arrived as named and whose bytes are at fault (VP7)
    heldBack: [], // { sha256, until } of packages that failed on this computer and are tried again later (VP7, VA5)
    twoAnswers: null, // { serial, kept, seen, day } once two answers have disagreed
    evidence: [], // what is kept of such answers: the first pair that was found, and the newest seven beside it
  };
}

// What is kept, copied so that it can be changed. Bytes are never changed and are handed on as they are.
export function carry(copy) {
  const keep = structuredClone({ ...copy, keys: null, keysSteps: null, lastIndex: null, evidence: null });
  keep.keys = copy.keys;
  keep.keysSteps = [...copy.keysSteps];
  keep.lastIndex = copy.lastIndex;
  keep.evidence = [...copy.evidence];
  return keep;
}

// The person removes the note about two answers, and what was kept with it (VS3).
export function removeNote(copy) {
  const keep = carry(copy);
  keep.twoAnswers = null;
  keep.evidence = [];
  return keep;
}

// At a start (VK7): which keys statement is in force, the one inside the build or the one that is
// kept. The kept one counts only if it follows from the one inside the build, step by step, by the
// steps that are kept with their signatures. Where the one inside the build takes over, everything
// that was kept on the word of a key is let go of, whichever key it was (VK8). The steps that are
// kept are never dropped: a copy that is started with an older build again still follows from it.
export function atStart(copy, builtIn, carried = []) {
  const inside = read(builtIn, "keys");
  // `carried` is what the build holds beside its keys statement: every keys statement before it
  // from number 2 on, as it stood in the index, with its signatures. The steps that are kept
  // afterwards are those, and behind them the kept ones that the build does not carry.
  const numberOf = (one) => read(one.bytes, "keys")?.number ?? 0;
  const withCarried = (steps) => [...carried, ...steps.filter((one) => !carried.some((other) => numberOf(other) === numberOf(one)))];
  const kept = Buffer.isBuffer(copy.keys) ? read(copy.keys, "keys") : null;
  const takeOver = (why) => {
    const letGo = [];
    if (copy.serial !== null && copy.serial !== undefined) letGo.push("the number and the fingerprint of the index it kept");
    if (copy.fetchedLists) letGo.push("the lists file it had fetched");
    if (copy.releaseNumber !== null && copy.releaseNumber !== undefined) letGo.push("the number of the release statement it kept");
    if (copy.staged) letGo.push("the package that waited");
    if ((copy.unusable ?? []).length + (copy.heldBack ?? []).length > 0) letGo.push("what it remembered of packages that failed");
    const keep = { ...newCopy(builtIn), keysSteps: [...carried], twoAnswers: structuredClone(copy.twoAnswers ?? null), evidence: [...(copy.evidence ?? [])] };
    return { keep, inForce: inside.number, from: "the build", why, letGo };
  };
  if (!kept || !isCount(kept.number) || !Array.isArray(copy.keysSteps)) return takeOver("what is kept cannot be read, and the copy begins again like a new profile (VC12)");
  if (copy.keys.equals(builtIn)) return { keep: { ...carry(copy), keysSteps: withCarried(copy.keysSteps) }, inForce: inside.number, from: "both", why: "the keys statement that is kept is the one inside the build (VK7)", letGo: [] };
  if (kept.number < inside.number) return takeOver("the keys statement inside the build is newer than the one that is kept (VK7)");
  if (kept.number === inside.number) return takeOver("the keys statement that is kept has the number of the one inside the build and is another (VK7)");
  // The steps are taken in the order in which they are kept. The first that cannot be read, or
  // that does not hold, ends it: nothing behind it is looked at.
  let now = { bytes: builtIn, statement: inside };
  for (const one of copy.keysSteps) {
    const statement = read(one.bytes, "keys");
    if (!statement || !isCount(statement.number)) break;
    if (statement.number <= now.statement.number) continue;
    if (statement.number !== now.statement.number + 1 || stepFails(now, one, statement)) break;
    now = { bytes: one.bytes, statement };
  }
  if (!now.bytes.equals(copy.keys)) return takeOver("the keys statement that is kept does not follow from the one inside the build (VK7)");
  return { keep: { ...carry(copy), keysSteps: withCarried(copy.keysSteps) }, inForce: kept.number, from: "the profile", why: "the keys statement that is kept follows from the one inside the build, step by step (VK7)", letGo: [] };
}

// ---- Versions ------------------------------------------------------------------------------------------

const VERSION = /^(0|[1-9][0-9]{0,4})\.(0|[1-9][0-9]{0,4})\.(0|[1-9][0-9]{0,4})$/;
const RUNNING = /^(0|[1-9][0-9]{0,4})\.(0|[1-9][0-9]{0,4})\.(0|[1-9][0-9]{0,4})(-[0-9a-z.-]{1,32})?$/;

// Is the version that a release statement names newer than the one that is running? A version in a
// release statement is three numbers. A running version may have a tail, as a test build has
// ("0.2.0-rc.1"); with the same three numbers, the one without a tail is the newer (VC11).
export function isNewer(named, running) {
  const a = VERSION.exec(named);
  const b = RUNNING.exec(running);
  if (!a || !b) return false;
  for (let at = 1; at <= 3; at += 1) {
    if (Number(a[at]) !== Number(b[at])) return Number(a[at]) > Number(b[at]);
  }
  return b[4] !== undefined;
}

const FILE_NAME = /^[a-z0-9][a-z0-9._-]{0,99}$/;

export function entryWellFormed(entry) {
  if (entry === null || typeof entry !== "object") return false;
  if (typeof entry.version !== "string" || !VERSION.test(entry.version)) return false;
  if (typeof entry.file !== "string" || !FILE_NAME.test(entry.file) || entry.file.includes("..")) return false;
  if (!isCount(entry.length) || entry.length > PACKAGE_MAX) return false;
  if (!isCount(entry.unpacked) || entry.unpacked > UNPACKED_MAX) return false;
  // The versions that this entry takes back, if any: each a version before the one it names.
  const back = entry.takes_back;
  if (back !== undefined && !(Array.isArray(back) && back.length >= 1 && back.length <= TAKEN_BACK_MAX && back.every((one) => typeof one === "string" && VERSION.test(one) && isNewer(entry.version, one)))) return false;
  return typeof entry.sha256 === "string" && HEX.test(entry.sha256) && typeof entry.urgent === "boolean";
}

function listsWellFormed(lists) {
  return lists !== null && typeof lists === "object" && isDay(lists.date) && isCount(lists.length) && typeof lists.sha256 === "string" && HEX.test(lists.sha256);
}

export function dailyWellFormed(daily) {
  if (!isCount(daily.serial) || !isDay(daily.issued) || !isDay(daily.good_until)) return false;
  if (daysBetween(daily.issued, daily.good_until) < 0) return false;
  const pointsAt = (to) => to !== null && typeof to === "object" && isCount(to.number) && typeof to.sha256 === "string" && HEX.test(to.sha256);
  if (!pointsAt(daily.keys) || !pointsAt(daily.release) || !listsWellFormed(daily.lists)) return false;
  const before = daily.before;
  if (before === null || typeof before !== "object" || !Array.isArray(before.sha256) || !isCount(before.from)) return false;
  // The 60 before it, or all of them while there are fewer: no fewer and no more (VS2).
  if (before.sha256.length !== Math.min(BEFORE_MAX, daily.serial - 1) || before.from + before.sha256.length !== daily.serial) return false;
  return before.sha256.every((one) => typeof one === "string" && HEX.test(one));
}

// The fingerprints that an index gives: its own, under its number, and those it names for the
// indexes before it.
function namedBy(serial, fingerprint, before) {
  const named = new Map([[serial, fingerprint]]);
  if (before) before.sha256.forEach((one, at) => named.set(before.from + at, one));
  return named;
}

// ---- An index is offered to the browser (VC1 to VC12) ---------------------------------------------------

// `copy` is what the browser keeps; it is not changed, and what the browser keeps afterwards is in
// the answer. `where` says what the browser is: the version that runs, its kind of computer, the
// day, and whether it reads what the index says about versions (rule UO4 of own requests).
export function offerIndex(copy, file, where) {
  const keep = carry(copy);
  const letGo = [];
  const refuse = (why) => ({ index: { used: false, why }, lists: null, browser: { state: "not read", why: "the index was not used" }, keep, letGo });
  // A copy that reads versions and has never used a release statement counts the days from its
  // first check, whatever becomes of that check (VC8).
  if (where.readsVersions && keep.releaseDay === null) keep.noReleaseSince = keep.noReleaseSince ?? where.today;

  if (file.length > INDEX_MAX) return refuse("the answer is larger than an index may be (VC1)");
  const apart = takeApart(file);
  if (apart.error) return refuse(apart.error);
  const { parts } = apart;

  // The keys first. The steps that hold are kept, and what follows from a key that is gone is done
  // at once, whatever the rest of the index turns out to be (VC3, VK8).
  const keys = followKeys(copy.keys, parts, where.today);
  keep.keys = keys.bytes;
  keep.keysSteps = [...keep.keysSteps, ...keys.steps];
  if (keys.gone.daily.includes(keep.dailyKey)) {
    letGo.push("the number and the fingerprint of the index it kept");
    keep.serial = null;
    keep.fingerprint = null;
    keep.before = null;
    keep.lastIndex = null;
    keep.dailyKey = null;
    keep.indexDay = null;
    keep.indexMade = null;
  }
  if (keep.fetchedLists && keys.gone.daily.includes(keep.fetchedLists.daily)) {
    letGo.push("the lists file it had fetched");
    keep.fetchedLists = null;
  }
  if (keys.gone.release.includes(keep.releaseKey)) {
    letGo.push("the number of the release statement it kept");
    keep.releaseNumber = null;
    keep.releaseKey = null;
  }
  if (keep.staged && keys.gone.release.includes(keep.staged.release)) {
    letGo.push("the package that waited");
    keep.staged = null;
  }
  // What is remembered of packages that failed was remembered on a release key's word. It is not
  // kept by key, so it goes when any release key goes: the cost is one download more.
  if (keys.gone.release.length > 0 && keep.unusable.length + keep.heldBack.length > 0) {
    letGo.push("what it remembered of packages that failed");
    keep.unusable = [];
    keep.heldBack = [];
  }
  if (keys.error) return refuse(keys.error);
  const inForce = keys.statement;

  const dailyPart = parts[parts.length - 1];
  const releasePart = parts[parts.length - 2];
  const dailyKey = dailyPart.signatures.map(([name, signature]) => (Object.hasOwn(inForce.daily, name) && fits(inForce.daily[name], "daily", dailyPart.bytes, signature) ? inForce.daily[name] : null)).find(Boolean);
  if (!dailyKey) return refuse("the daily statement is not signed by a daily key that is in force (VC4)");
  const daily = read(dailyPart.bytes, "daily");
  if (!daily || !dailyWellFormed(daily)) return refuse("the daily statement does not hold what one must hold (VC5)");
  if (daily.keys.number !== inForce.number || daily.keys.sha256 !== sha256(keys.bytes)) return refuse("the daily statement was not made for the keys statement in force (VC5)");
  if (daily.release.sha256 !== sha256(releasePart.bytes)) return refuse("the daily statement was not made for the release statement beside it (VC5)");

  // Never backwards, and never two answers (VC6, VS3). Every number of which both the index that
  // is kept and the one that is offered give a fingerprint must have the same one in both.
  const fingerprint = fingerprintOf(dailyPart.bytes);
  // Two answers that cannot both be the makers' (VS3). The browser cannot tell which of the two was
  // the false one. It uses neither, keeps both whole as evidence, and says so. The first pair that
  // was found is never pushed out by later ones; beside it the newest are kept.
  const twoAnswers = (serial, keptPrint, seenPrint, why) => {
    keep.twoAnswers = { serial, kept: keptPrint, seen: seenPrint, day: where.today };
    const all = [...keep.evidence, { serial, kept: keptPrint, seen: seenPrint, day: where.today, first: keep.lastIndex, second: file }];
    keep.evidence = all.length > EVIDENCE_MAX ? [all[0], ...all.slice(1 - EVIDENCE_MAX)] : all;
    keep.fingerprint = null;
    keep.before = null;
    keep.lastIndex = null;
    return refuse(why);
  };
  if (keep.serial !== null) {
    if (keep.fingerprint !== null) {
      const kept = namedBy(keep.serial, keep.fingerprint, keep.before);
      const offered = namedBy(daily.serial, fingerprint, daily.before);
      const about = [...kept.keys()].filter((number) => offered.has(number) && offered.get(number) !== kept.get(number)).sort((a, b) => b - a)[0];
      if (about !== undefined) {
        // The number below which no index is taken stays.
        letGo.push("the fingerprint of the index it kept");
        return twoAnswers(about, kept.get(about), offered.get(about), "it disagrees with the index that is kept about what index number " + about + " was (VS3)");
      }
    }
    if (daily.serial < keep.serial) {
      // The makers' numbers and days go up together (VS1). An index with a lower number that says it
      // was made on a later day than the one that is kept did not come from the same hand. The number
      // that is kept is then the thing in doubt: the copy goes on from the number of the index that
      // says it is the later one, and uses neither now.
      const daysHold = daysBetween(daily.issued, daily.good_until) <= INDEX_DAYS_MAX && daysBetween(where.today, daily.issued) <= ISSUED_AHEAD && daily.good_until >= where.today;
      if (keep.indexMade !== null && daily.issued > keep.indexMade && daysHold) {
        const was = { serial: keep.serial, fingerprint: keep.fingerprint };
        letGo.push("the number and the fingerprint of the index it kept");
        keep.serial = daily.serial;
        keep.indexMade = daily.issued;
        keep.dailyKey = dailyKey;
        return twoAnswers(was.serial, was.fingerprint, fingerprint, "it has a lower number than index number " + was.serial + ", which is kept, and says that it was made on a later day (VS3)");
      }
      return refuse("it is older than the index already held (VC6)");
    }
  }
  if (daysBetween(daily.issued, daily.good_until) > INDEX_DAYS_MAX) return refuse("it claims to be good for longer than an index may be (VC7)");
  if (daysBetween(where.today, daily.issued) > ISSUED_AHEAD) return refuse("it says that it was made on a later day than today (VC7)");
  if (daily.good_until < where.today) return refuse("its last day has passed (VC7)");
  if (keep.serial !== null && keep.indexMade !== null && daily.issued < keep.indexMade) return refuse("it says that it was made on an earlier day than the index that is kept (VC7)");

  keep.serial = daily.serial;
  keep.fingerprint = fingerprint;
  keep.before = { from: daily.before.from, sha256: [...daily.before.sha256] };
  keep.lastIndex = file;
  keep.dailyKey = dailyKey;
  keep.indexDay = where.today;
  keep.indexMade = daily.issued;
  const answer = { index: { used: true, why: "signed, not older than the one held, and still good", serial: daily.serial, fingerprint }, lists: { ...daily.lists, daily: dailyKey }, keep, letGo };

  // The half about the browser is read only by a copy that looks for versions, and fails by itself (VC8).
  if (!where.readsVersions) {
    keep.named = null;
    keep.newerSince = null;
    return { ...answer, browser: { state: "not read", why: "this copy does not look for a newer version" } };
  }
  const unusable = (why) => ({ ...answer, browser: { state: "not usable", why } });
  const releaseKey = releasePart.signatures.map(([name, signature]) => (Object.hasOwn(inForce.release, name) && fits(inForce.release[name], "release", releasePart.bytes, signature) ? inForce.release[name] : null)).find(Boolean);
  if (!releaseKey) return unusable("the release statement is not signed by a release key that is in force (VC9)");
  const release = read(releasePart.bytes, "release");
  const formed = release && isCount(release.number) && isDay(release.issued) && isDay(release.good_until) && daysBetween(release.issued, release.good_until) >= 0 && release.browser !== null && typeof release.browser === "object" && !Array.isArray(release.browser);
  if (!formed || release.number !== daily.release.number) return unusable("the release statement does not hold what one must hold (VC9)");
  if (keep.releaseNumber !== null && release.number < keep.releaseNumber) return unusable("the release statement is older than one this copy has used (VC10)");
  if (daysBetween(release.issued, release.good_until) > RELEASE_DAYS_MAX) return unusable("the release statement claims to be good for longer than one may be (VC10)");
  if (daysBetween(where.today, release.issued) > ISSUED_AHEAD) return unusable("the release statement says that it was made on a later day than today (VC10)");
  if (release.good_until < where.today) return unusable("the last day of the release statement has passed (VC10)");
  const usable = (state, why, entry = null) => {
    keep.releaseNumber = release.number;
    keep.releaseKey = releaseKey;
    keep.releaseDay = where.today;
    keep.noReleaseSince = null;
    // What waits stays while the release statement names it, and while it names a still newer
    // version, which takes its place once it has been checked (VA1, VP7). Anything else lets go of
    // it: nothing newer than the version that runs, another package that is not newer than it, or
    // a newer version whose entry takes back the one that waits.
    const takenBack = entry && keep.staged && (entry.takes_back ?? []).includes(keep.staged.version);
    const stays = entry && keep.staged && (entry.sha256 === keep.staged.sha256 || (isNewer(entry.version, keep.staged.version) && !takenBack));
    if (keep.staged && !stays) {
      letGo.push("the package that waited, which the release statement no longer names");
      keep.staged = null;
    }
    // Which newer version is known, and since when it has been known and has not arrived (VD9).
    keep.named = entry ? structuredClone(entry) : null;
    if (!entry || (keep.staged && keep.staged.sha256 === entry.sha256)) keep.newerSince = null;
    else keep.newerSince = keep.newerSince ?? where.today;
    return { ...answer, browser: { state, why, release: release.number, releaseKey, ...(entry ? { entry } : {}) } };
  };
  if (!Object.hasOwn(release.browser, where.kind)) return usable("none newer", "the release statement names no package for this kind of computer");
  const entry = release.browser[where.kind];
  if (!entryWellFormed(entry)) return unusable("the entry for this kind of computer does not hold what one must hold (VC11)");
  if (!isNewer(entry.version, where.running)) return usable("none newer", "the version it names is not newer than the one that is running (VC11)");
  return usable("newer", "it names a newer version for this kind of computer", entry);
}

// What About says of checking, in a copy that reads versions (rule UV4 of own requests, VC8): that
// updates could not be checked, once 14 days have passed without a release statement it could use.
// A copy that has never used one counts from the first day on which it used an index and could use
// no release statement; one that has used no index at all is rule UV4's own case.
export function checksLine(copy, where) {
  if (!where.readsVersions) return null;
  const since = copy.releaseDay ?? copy.noReleaseSince ?? where.today;
  return daysBetween(since, where.today) >= FAILED_DAYS ? "about_failed" : null;
}

// ---- The log (VS5, VS6) ----------------------------------------------------------------------------------

// What a monitor finds when it holds an index from the host against the public log. `log` maps the
// number of each published index to its fingerprint. The monitor has first checked the index as a
// browser would. An index is its statements: a file with other signature lines under the same
// statements is the same index.
export function againstLog(file, log) {
  const apart = takeApart(file);
  if (apart.error) return "it is not an index";
  const dailyPart = apart.parts[apart.parts.length - 1];
  const daily = read(dailyPart.bytes, "daily");
  if (!daily || !dailyWellFormed(daily)) return "it is not an index";
  const logged = log.get(daily.serial);
  if (logged !== undefined && logged !== fingerprintOf(dailyPart.bytes)) return "another index than the one the log holds under this number";
  for (let at = 0; at < daily.before.sha256.length; at += 1) {
    const earlier = log.get(daily.before.from + at);
    if (earlier !== undefined && earlier !== daily.before.sha256[at]) return `it names another index number ${daily.before.from + at} than the log holds`;
  }
  return logged === undefined ? "not in the log" : "the same as the log";
}

// ---- Before a package is fetched (VD1 to VD9, VO1 to VO5) -------------------------------------------------

// `copy` is what the browser keeps, `entry` what the release statement names, and `at` the moment:
// { writable, metered, asked, freeSpace, brokeToday, today }.
export function beforePackage(copy, entry, at) {
  // A newer version that has been known for a while and has not arrived is said, whatever the reason (VD9).
  const waited = copy.newerSince ? daysBetween(copy.newerSince, at.today) : 0;
  const late = waited >= (entry.urgent ? NOT_GOT_DAYS_URGENT : NOT_GOT_DAYS) ? (entry.urgent ? "about_not_downloaded_urgent" : "about_not_downloaded") : null;
  if (!at.writable) return { fetched: false, why: "this account may not change the folder the browser is in (VO3)", says: "about_cannot_install" };
  if (copy.unusable.includes(entry.sha256)) return { fetched: false, why: "it arrived once as the release statement names it, and its bytes are at fault (VP7)", says: "about_not_usable" };
  if (copy.staged && copy.staged.sha256 === entry.sha256) return { fetched: false, why: "it is the package that waits to be put in place", says: "about_waiting" };
  const held = copy.heldBack.find((one) => one.sha256 === entry.sha256 && at.today < one.until);
  if (held && !at.asked) return { fetched: false, why: `it arrived as named and could not be used on this computer; it is tried again from ${held.until}, and nobody asked (VP7)`, says: "about_held_back" };
  if (at.freeSpace < entry.length + entry.unpacked + SPACE_MARGIN) return { fetched: false, why: "there is not room for the package and what it unpacks to (VD6)", says: "about_no_space" };
  if (at.metered && !at.asked) return { fetched: false, why: "the system says that this connection is paid for by volume, and nobody asked (VD1)", says: entry.urgent ? "about_metered_urgent" : "about_metered" };
  if (at.brokeToday && !at.asked) return { fetched: false, why: "a download of a package broke off within the last 24 hours, and nobody asked (VD4)", says: late };
  return { fetched: true, why: at.asked ? "the person asked for it" : "it is newer, and nothing holds it back", says: late };
}

// ---- A package that has arrived (VP1 to VP7) ----------------------------------------------------------------

const DEVICE = /^(con|prn|aux|nul|com[0-9]|lpt[0-9])(\..*)?$/i;

// May a name inside a package be written under the folder that the package is unpacked into? (VP3)
export function safeName(name) {
  if (typeof name !== "string" || name.length < 1 || name.length > 240) return false;
  // Letters, digits, and the few marks that every system writes as they stand. Everything else is
  // refused: a backslash, a colon, a tilde, a dollar sign, a control character, a letter with an accent.
  if (!/^[A-Za-z0-9._+@ /-]+$/.test(name)) return false;
  if (name.startsWith("/")) return false;
  // No piece is empty, ends with a dot or a space, or begins with a space. A piece that is one dot
  // or two ends with a dot, so the way up and out of the folder is refused by the same words.
  return name.split("/").every((piece) => piece !== "" && !/[. ]$/.test(piece) && !piece.startsWith(" ") && !DEVICE.test(piece));
}

// The files that every package holds, whatever its kind of computer, and what it never holds (VP5).
export const ALWAYS_IN = ["package-info.json", "LICENSE", "LICENCES.html", "TERMS.txt", "PRIVACY.txt", "lists/blocker-lists.gz"];
export const NEVER_IN = ["fixed-settings.json"];
export const PROGRAM = { "windows-x86_64": "browser.exe", "linux-x86_64": "browser" };
export const UPDATE_FOLDER = "update"; // beside the program: what waits, and what the updater keeps (VA2)

// Is this a name that is never a file of a version: the administrator's file, or the updater's own folder?
export function neverOfAVersion(name) {
  const folded = name.toLowerCase();
  return NEVER_IN.includes(folded) || folded === UPDATE_FOLDER || folded.startsWith(`${UPDATE_FOLDER}/`);
}

// `arrived` is what the door handed over: { length, sha256 } and, for the model, what an unpacking
// would find: { readable, entries: [{ name, kind, size }], info: { version, kind, files }, answers }.
// A name is given without a slash at its end, also where the archive writes a folder with one.
// `fault` says whose fault a refusal is: of the "arrival" (not the file that is named), of the
// "bytes" (the file that is named, which will be the same however often it is fetched), or perhaps
// of the "computer" (it may go otherwise another day).
export function checkPackage(entry, arrived, where) {
  if (arrived.length !== entry.length) return { used: false, asNamed: false, fault: "arrival", why: "its length is not the one the release statement names (VP1)" };
  if (arrived.sha256 !== entry.sha256) return { used: false, asNamed: false, fault: "arrival", why: "its SHA-256 is not the one the release statement names (VP2)" };
  const later = (why, fault = "bytes") => ({ used: false, asNamed: true, fault, why });
  if (!arrived.readable) return later("it cannot be unpacked (VP3)", "computer");
  if (arrived.entries.length > ENTRIES_MAX) return later("it holds more files and folders than a package may (VP3)");
  let total = 0;
  const seen = new Set();
  const files = new Set(arrived.entries.filter((one) => one.kind === "file").map((one) => String(one.name).toLowerCase()));
  for (const one of arrived.entries) {
    if (one.kind !== "file" && one.kind !== "folder") return later("it holds something that is neither a file nor a folder (VP3)");
    if (!safeName(one.name)) return later("a name in it would be written outside the folder it is unpacked into, or cannot be written everywhere (VP3)");
    const folded = one.name.toLowerCase();
    if (seen.has(folded)) return later("two names in it are the same, capitals apart (VP3)");
    seen.add(folded);
    const pieces = folded.split("/");
    for (let to = 1; to < pieces.length; to += 1) {
      if (files.has(pieces.slice(0, to).join("/"))) return later("a name in it lies under a name that is a file (VP3)");
    }
    if (!isCount(one.size, 0)) return later("a file in it has no size (VP3)");
    total += one.size;
    if (total > entry.unpacked) return later("it unpacks to more than the release statement names (VP3)");
  }
  if (!arrived.info || arrived.info.version !== entry.version || arrived.info.kind !== where.kind) return later("it does not say that it is this version for this kind of computer (VP4)");
  const names = new Set(arrived.entries.filter((one) => one.kind === "file").map((one) => one.name));
  const listed = Array.isArray(arrived.info.files) ? arrived.info.files : [];
  if (listed.length !== names.size || new Set(listed).size !== listed.length || !listed.every((name) => names.has(name))) return later("its list of files is not the files in it (VP4)");
  for (const needed of [...ALWAYS_IN, PROGRAM[where.kind]]) {
    if (!names.has(needed)) return later(`it lacks a file that every package holds: ${needed} (VP5)`);
  }
  for (const one of arrived.entries) {
    if (neverOfAVersion(one.name)) return later(`it holds what a package never holds: ${one.name} (VP5)`);
  }
  if (arrived.answers !== entry.version) return later("the program in it does not start and say its version (VP6)", "computer");
  return { used: true, asNamed: true, fault: null, why: "it is the file the release statement names, and it unpacks, says what it is and starts" };
}

// What the copy keeps after a package was checked (VP7): one that passes waits; one whose bytes are
// at fault is remembered and never fetched again; one that failed in a way that may be this
// computer's is held back for 14 days.
export function afterPackage(copy, entry, result, releaseKey, today) {
  const keep = carry(copy);
  if (result.used) {
    keep.staged = { version: entry.version, sha256: entry.sha256, release: releaseKey };
    keep.newerSince = null;
    keep.heldBack = keep.heldBack.filter((one) => one.sha256 !== entry.sha256);
  } else if (result.fault === "bytes") {
    if (!keep.unusable.includes(entry.sha256)) keep.unusable = [...keep.unusable, entry.sha256];
  } else if (result.fault === "computer") {
    keep.heldBack = [...keep.heldBack.filter((one) => one.sha256 !== entry.sha256), { sha256: entry.sha256, until: addDays(today, HELD_BACK_DAYS) }];
  }
  return keep;
}

// ---- Putting a version in place (VA1 to VA8) ----------------------------------------------------------------

// The folder after an update: the files of the old version go, the files of the new one come, and
// everything else stays where it is (VA3, VA4). `folder`, `oldFiles` and `newFiles` are lists of
// names. The old version's list is held to the rules for names again before anything is removed by
// it: a name that a package may not hold is never removed.
export function folderAfter(folder, oldFiles, newFiles) {
  const old = new Set(oldFiles.filter((name) => safeName(name) && !neverOfAVersion(name)));
  const stays = folder.filter((name) => !old.has(name));
  return [...new Set([...stays, ...newFiles])].sort();
}

// A copy's program folder, as the updater sees it: which version starts, which is kept beside it,
// what waits, and whether the version that starts has come up yet.
export function newInstall(version) {
  return { current: version, currentSha: null, previous: null, staged: null, cameUp: true, starts: 0, heldBack: [], said: null };
}

// One start (VA1, VA2, VA5). `at` is { otherOpen, writable, stagedIntact }. Returns the install
// afterwards and what was done.
export function start(install, at) {
  const next = structuredClone(install);
  next.said = null;
  if (!next.cameUp && next.previous !== null && next.starts >= STARTS_BEFORE_GOING_BACK && !at.otherOpen && at.writable) {
    next.heldBack = [...next.heldBack, next.currentSha];
    next.said = "about_went_back";
    const failed = next.current;
    next.current = next.previous;
    next.previous = null;
    next.currentSha = null;
    next.cameUp = true;
    next.starts = 0;
    return { install: next, did: `went back to ${next.current}: ${failed} did not come up in ${STARTS_BEFORE_GOING_BACK} starts (VA5)`, runs: next.current };
  }
  if (next.staged && !at.otherOpen && at.writable) {
    if (!at.stagedIntact) {
      next.staged = null;
      return { install: next, did: "what waited no longer was what had been checked, and was deleted (VA2)", runs: next.current };
    }
    if (!isNewer(next.staged.version, next.current)) {
      const waited = next.staged.version;
      next.staged = null;
      return { install: next, did: `what waited was version ${waited}, which is not newer than the one in place, and was deleted (VA1)`, runs: next.current };
    }
    next.previous = next.current;
    next.current = next.staged.version;
    next.currentSha = next.staged.sha256;
    next.staged = null;
    next.cameUp = false;
    next.starts = 1;
    return { install: next, did: `put ${next.current} in place, and kept ${next.previous} beside it (VA1, VA3)`, runs: next.current };
  }
  if (!next.cameUp) {
    next.starts += 1;
    return { install: next, did: `started ${next.current} again, which has not come up yet`, runs: next.current };
  }
  const why = !next.staged ? "nothing waits" : at.otherOpen ? "another window of this copy is open (VA1)" : "this account may not change the folder (VO3)";
  return { install: next, did: `started ${next.current}: ${why}`, runs: next.current };
}

// The version that was started has shown its first window (VA5): the one before it can go.
export function cameUp(install) {
  const next = structuredClone(install);
  next.cameUp = true;
  next.starts = 0;
  next.previous = null;
  return next;
}

// A package has been checked and waits (VP7). A second one takes the place of the first.
export function stage(install, version, sha) {
  // Only a version that has come up fetches anything, so nothing can come to wait beside one that has not.
  if (!install.cameUp) throw new Error("a package cannot come to wait beside a version that has not come up");
  const next = structuredClone(install);
  next.staged = { version, sha256: sha };
  return next;
}

// ---- Which copy does what (VO1 to VO6) ------------------------------------------------------------------------

// `copy` is { packaged, fixedOff, writable, updatesOn }; `asked` is whether "Check now" was pressed.
// Whether a check is made at all is own requests' and settings' to say (UO4, UO8, EA5); this says
// what follows for the version.
export function copyDoes(copy, asked) {
  if (copy.packaged) return { reads: false, fetches: false, installs: false, checkNow: false, says: "packaged_note" };
  if (copy.fixedOff) return { reads: false, fetches: false, installs: false, checkNow: false, says: "fixed_off_note" };
  if (!copy.updatesOn && !asked) return { reads: false, fetches: false, installs: false, checkNow: true, says: "updates_off" };
  if (!copy.writable) return { reads: true, fetches: false, installs: false, checkNow: true, says: "about_cannot_install" };
  return { reads: true, fetches: true, installs: true, checkNow: true, says: "about_waiting" };
}

// ---- The threats, with the rules that answer each and the tests that show it (sections 3 and 16) ----

export const THREATS = [
  ["VT1", "A host that has been taken over", "Whoever can answer in the host's place: an intruder on its machines, the company that runs them, or a network on the way that holds a wrongly issued certificate. No key of the makers", ["VK5", "VC4", "VC6", "VC7", "VP1", "VP2", "VD9"], ["VX1", "VX2", "VX3"]],
  ["VT2", "A stolen daily key", "The key that signs the daily statement, and the means to answer for the host", ["VK4", "VC8", "VC9", "VC10", "VK8", "VS3"], ["VX1", "VX4"]],
  ["VT3", "A stolen release key", "The key that signs release statements, the daily key, and the means to answer for the host", ["VK3", "VK8", "VS5"], ["VX4", "VX5"]],
  ["VT4", "A stolen root key", "One of the three root keys", ["VK2", "VC3", "VK10"], ["VX4"]],
  ["VT5", "A rollback", "Something old and properly signed, sent again: an index, a release statement, a package, a keys statement", ["VC3", "VC6", "VC10", "VC11", "VA1"], ["VX1", "VX3", "VX7"]],
  ["VT6", "A freeze", "Nothing new arrives: the same index for ever, no answer, a half that is never renewed, or a package that never arrives", ["VC7", "VC10", "VK6", "VC8", "VD9"], ["VX1", "VX3"]],
  ["VT7", "An index for one person", "Another index for one asker than for everybody else, properly signed", ["VS1", "VS2", "VS3", "VS4", "VS5", "VS6"], ["VX5", "VX10"]],
  ["VT8", "A broken download", "A file that is cut short, changed on the way, without end, very slow, or another file", ["VP1", "VP2", "VD4", "VD5", "VD9"], ["VX3", "VX6", "VX8"]],
  ["VT9", "A package that is signed and wrong", "A mistake of the makers, or an archive made to do harm when it is unpacked", ["VP3", "VP4", "VP5", "VP6", "VP7", "VA5"], ["VX6", "VX7"]],
  ["VT10", "Numbers pushed so high that nothing true is taken afterwards", "A stolen daily key, used once", ["VS3", "VK8", "VK7"], ["VX4", "VX5"]],
  ["VT11", "A key that is lost, or a renewal that is missed", "Nobody: the makers do it to themselves", ["VK2", "VK6", "VH7"], ["VX1", "VX9", "VX10", "VX11"]],
  ["VT12", "Somebody else on the same computer", "Another account, which may write where every account may write", ["VA2", "VO3", "VA8"], ["VX7"]],
  ["VT13", "A power cut while a version is put in place", "Nobody", ["VA3", "VA5"], ["VX7"]],
];

// ---- What About says about the version (section 13) -------------------------------------------------------------

// The strings that this document adds. Those that own requests and settings already fixed are
// named in the document and not repeated here.
export const STRINGS = [
  ["about_index", "Update information number {serial}, fingerprint {fingerprint}", "About, under the version, in small type: the index that was last used (VS4). The fingerprint is shown in groups of four characters"],
  ["about_metered", "Version {version} is available ({size}). It has not been downloaded, because this connection is paid for by volume.", "About, and the line in the menu, while a package waits to be fetched (VD1, VD2)"],
  ["about_metered_urgent", "Version {version} mends a security flaw that is being attacked ({size}). It has not been downloaded, because this connection is paid for by volume.", "The same, for a version that the release statement marks as urgent (VD2)"],
  ["download_now", "Download now", "About, and the line in the menu: the button beside the two lines above, the two lines below, and the lines `about_held_back` and `about_went_back` (VD3, VD9, VP7, VA5)"],
  ["about_not_downloaded", "Version {version} is available. It could not be downloaded since {date}.", "About, and the line in the menu, when a newer version has been known for 14 days and has not arrived (VD9)"],
  ["about_not_downloaded_urgent", "Version {version} mends a security flaw that is being attacked. It could not be downloaded since {date}.", "The same, for a version that is marked as urgent, after 2 days; the dot is shown at once (VD9)"],
  ["about_urgent", "Version {version} mends a security flaw that is being attacked. It is installed when you next start the browser.", "About, and the line in the menu, when a package that is marked as urgent waits to be put in place (VA7); the dot is shown at once"],
  ["restart_now", "Restart now", "The button beside the line above, and beside the line of own requests for a package that waits (VA7)"],
  ["about_cannot_install", "Version {version} is available. This copy cannot install it: your account may not change the folder the browser is in. Whoever installed the browser can install the newer version.", "About, and the line in the menu, in a copy whose folder the account may not change (VO3)"],
  ["about_no_space", "Version {version} is available ({size}). There is not enough room on this computer to download it.", "About, while there is not room (VD6)"],
  ["about_not_usable", "Version {version} could not be installed on this computer. The next version will be tried.", "About, after a package that arrived as named and whose bytes are at fault (VP7)"],
  ["about_held_back", "Version {version} could not be installed on this computer. It will be tried again on {date}.", "About, and the line in the menu, after a package that arrived as named and failed in a way that may be this computer's (VP7)"],
  ["about_went_back", "Version {version} did not start. This is version {previous} again. Version {version} will be tried again on {date}.", "About, and the line in the menu, after the browser has gone back (VA5)"],
  ["about_two_answers", "On {date} the update server gave this browser two answers that cannot both be true (update information number {serial}). It may have been a fault, or an attack. The browser has kept both answers.", "About, until the person removes it, and a line in the menu for 14 days, once two answers have disagreed (VS3)"],
  ["about_evidence", "Show the two answers", "About: a button under the line above. It opens the folder in which the browser has kept them, and sends nothing (VS3)"],
  ["about_remove_note", "Remove this note and the kept answers", "About: the second button under that line (VS3)"],
];

export function stringOf(name) {
  const found = STRINGS.find(([id]) => id === name);
  return found ? found[1] : null;
}
