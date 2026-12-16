// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Prints the tables of docs/design/updater.md and checks the model. Run it with: node examples.mjs
// What a row is expected to give is written down here, beside the row, and not taken from the model.

import * as m from "./model.mjs";
import * as w from "./world.mjs";
import { KEY, KEYS, RELEASE, HISTORY, TODAY, KIND, where, copyAt, freeze, attacker } from "./world.mjs";

// With --vectors, nothing of the tables is printed, and the worked indexes are printed as JSON:
// each with the file, what the copy kept, the day, and what the rules give. They are for the tests
// of the code that will be written (test VX1 of the document).
const VECTORS = process.argv.includes("--vectors");
const print = console.log;
if (VECTORS) console.log = () => {};
const vectors = [];
const vector = (section, row, what, answer) => {
  const { copy, file, at } = answer.given;
  vectors.push({
    section,
    row,
    what,
    file: file.toString("base64"),
    kept: {
      keys: copy.keys.toString("base64"),
      serial: copy.serial,
      fingerprint: copy.fingerprint,
      last_index: copy.lastIndex ? copy.lastIndex.toString("base64") : null,
      daily_key: copy.dailyKey,
      index_made: copy.indexMade,
      release_number: copy.releaseNumber,
      release_key: copy.releaseKey,
      package_waits: copy.staged ? { version: copy.staged.version, sha256: copy.staged.sha256, release_key: copy.staged.release } : null,
      fetched_lists: copy.fetchedLists ? { sha256: copy.fetchedLists.sha256, daily_key: copy.fetchedLists.daily } : null,
    },
    where: at,
    gives: {
      index: answer.index.used ? "used" : "not used",
      why: answer.index.why,
      browser: answer.browser.state,
      browser_why: answer.browser.why,
      version_offered: answer.browser.entry?.version ?? null,
      keys_statement_kept: JSON.parse(answer.keep.keys.toString("utf8")).number,
      serial_kept: answer.keep.serial,
      index_made_kept: answer.keep.indexMade,
      daily_key_kept: answer.keep.dailyKey,
      fingerprint_kept: answer.keep.fingerprint,
      release_number_kept: answer.keep.releaseNumber,
      package_waits_afterwards: answer.keep.staged !== null,
      lets_go: answer.letGo,
    },
  });
};

const problems = [];
const expect = (ok, what) => {
  if (!ok) problems.push(what);
};
const section = (name) => console.log(`\n== ${name} ==\n`);
const cell = (text) => String(text).replace(/\|/g, "\\|");
const table = (heads, rows) => {
  console.log(`| ${heads.join(" | ")} |`);
  console.log(`| ${heads.map(() => "---").join(" | ")} |`);
  rows.forEach((row) => console.log(`| ${row.map(cell).join(" | ")} |`));
};
const tagOf = (why) => (/\((V[A-Z][0-9]+)\)$/.exec(why) ?? [])[1] ?? null;
const upper = (text) => text[0].toUpperCase() + text.slice(1);
const short = (hex) => `${hex.slice(0, 8)}…`;
const day = (text) => {
  const [year, month, date] = text.split("-").map(Number);
  return `${date} ${["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][month - 1]} ${year}`;
};

// A later index of the makers, after the history: the fingerprints before it are those of the
// history where it has them, and made up elsewhere.
function later({ serial, issued, keysParts = [KEYS[1]], releasePart = RELEASE[57], signer = KEY["daily-1"], goodUntil = null, lists = null, change = null, known = null }) {
  const from = Math.max(1, serial - m.BEFORE_MAX);
  const earlier = [];
  for (let at = from; at < serial; at += 1) earlier.push(known?.get(at) ?? HISTORY[at]?.fingerprint ?? w.hexOf(`index ${at}`));
  return w.index({ serial, issued, goodUntil, keysParts, releasePart, lists, earlier, signer, change });
}

// The parts of a file, changed and put together again with the signatures that were there.
function changed(file, change) {
  const { parts } = m.takeApart(file);
  const loose = parts.map((one) => ({ ...one, bytes: Buffer.from(one.bytes), signatures: one.signatures.map((pair) => [...pair]) }));
  change(loose);
  return m.assemble(loose);
}

const offer = (copy, file, more = {}) => {
  const answer = m.offerIndex(freeze(copy), file, where(more));
  answer.given = { copy, file, at: where(more) };
  return answer;
};
// Is what is kept the same in two copies, but for the members named?
const sameKept = (a, b, but = []) => {
  const strip = (copy) => JSON.stringify(Object.fromEntries(Object.entries(copy).filter(([name]) => !but.includes(name))));
  return strip(a) === strip(b);
};
const numberOf = (copy) => JSON.parse(copy.keys.toString("utf8")).number;
const browserSays = (answer) => {
  const b = answer.browser;
  if (b.state === "newer") return `version ${b.entry.version} is offered`;
  if (b.state === "none newer") return "nothing newer";
  if (b.state === "not usable") return "not usable";
  return "not read";
};

const honest = HISTORY[w.LAST];
const RELEASE58 = m.part("release", w.releaseStatement(58, "2027-09-02", "1.5.0"), [KEY["release-2"]]);

// ---- Section 5.2: the keys statement inside the browser ----------------------------------------------

section("Section 5.2: the keys statement that the browser carries");
console.log(KEYS[1].bytes.toString("utf8").trimEnd());
{
  const statement = JSON.parse(KEYS[1].bytes.toString("utf8"));
  expect(m.keysWellFormed(statement), "the keys statement of the example is not well formed");
  expect(Object.keys(statement.root).length === 3 && statement.root_needed === 2, "the example does not have three root keys of which two sign");
  expect(m.daysBetween(statement.issued, statement.good_until) === 400, "the keys statement of the example is not good for 400 days");
  // What a keys statement must hold, tried one lack at a time, and in more than one way of lacking.
  const broken = [
    ["no number", (s) => delete s.number],
    ["number 0", (s) => (s.number = 0)],
    ["a number that is text", (s) => (s.number = "1")],
    ["no last day", (s) => delete s.good_until],
    ["a last day that is no day", (s) => (s.good_until = "2027-02-30")],
    ["a last day before the first", (s) => (s.good_until = "2026-11-30")],
    ["good for 401 days", (s) => (s.good_until = m.addDays(s.issued, 401))],
    ["two root keys", (s) => delete s.root["root-c"]],
    ["nine root keys", (s) => "defghi".split("").forEach((c) => (s.root[`root-${c}`] = m.testKey(`r${c}`).open))],
    ["no root keys", (s) => delete s.root],
    ["one root key needed", (s) => (s.root_needed = 1)],
    ["four root keys needed of three", (s) => (s.root_needed = 4)],
    ["no number of root keys needed", (s) => delete s.root_needed],
    ["no release key", (s) => (s.release = {})],
    ["five release keys", (s) => "abcd".split("").forEach((c) => (s.release[`r-${c}`] = m.testKey(`rel${c}`).open))],
    ["five daily keys", (s) => "abcd".split("").forEach((c) => (s.daily[`d-${c}`] = m.testKey(`day${c}`).open))],
    ["one daily key under two names", (s) => (s.daily["daily-b"] = s.daily["daily-1"])],
    ["one release key under two names", (s) => (s.release["release-b"] = s.release["release-1"])],
    ["a member that is a list where a set of keys belongs", (s) => (s.root = Object.values(s.root))],
    ["no daily key", (s) => (s.daily = {})],
    ["no daily keys at all", (s) => delete s.daily],
    ["a key that is too short", (s) => (s.daily["daily-1"] = "AAAA")],
    ["a key that is a number", (s) => (s.daily["daily-1"] = 7)],
    ["a key name with a capital", (s) => { s.daily["Daily"] = s.daily["daily-1"]; delete s.daily["daily-1"]; }],
    ["one key under two root names", (s) => (s.root["root-c"] = s.root["root-a"])],
    ["a root key that is also the daily key", (s) => (s.daily["daily-1"] = s.root["root-a"])],
    ["a root key that is also the release key", (s) => (s.release["release-1"] = s.root["root-b"])],
    ["the release key as the daily key", (s) => (s.daily["daily-1"] = s.release["release-1"])],
    ["no day on which it was made", (s) => delete s.issued],
    ["a first day that is no day", (s) => (s.issued = "2026-11-31")],
    ["a first day that is a number", (s) => (s.issued = 20261201)],
    ["a key name that begins with a hyphen", (s) => { s.daily["-daily"] = s.daily["daily-1"]; delete s.daily["daily-1"]; }],
    ["a key name of 33 characters", (s) => { s.daily["d".repeat(33)] = s.daily["daily-1"]; delete s.daily["daily-1"]; }],
    ["an empty key name", (s) => { s.daily[""] = s.daily["daily-1"]; delete s.daily["daily-1"]; }],
    ["a key with its padding in the middle", (s) => (s.daily["daily-1"] = `${s.daily["daily-1"].slice(0, 20)}=${s.daily["daily-1"].slice(20, 43)}`)],
    ["a key with no padding", (s) => (s.daily["daily-1"] = s.daily["daily-1"].slice(0, 43))],
    ["a third root key that is too short", (s) => (s.root["root-c"] = "AAAA")],
    ["a third root key under a name with a capital", (s) => { s.root["Root-c"] = s.root["root-c"]; delete s.root["root-c"]; }],
    ["a second release key that is no key", (s) => (s.release["release-2"] = "none")],
    ["a second daily key under a name with a space", (s) => (s.daily["daily 2"] = m.testKey("second daily").open)],
    ["a set of keys that is nothing", (s) => (s.release = null)],
  ];
  for (const [what, change] of broken) {
    const copy = JSON.parse(KEYS[1].bytes.toString("utf8"));
    change(copy);
    expect(!m.keysWellFormed(copy), `a keys statement with ${what} counts as well formed`);
  }
  // And the most that is allowed, which must pass.
  const most = [
    ["eight root keys", (s) => "defgh".split("").forEach((c) => (s.root[`root-${c}`] = m.testKey(`r${c}`).open))],
    ["four release keys", (s) => "abc".split("").forEach((c) => (s.release[`r-${c}`] = m.testKey(`rel${c}`).open))],
    ["four daily keys", (s) => "abc".split("").forEach((c) => (s.daily[`d-${c}`] = m.testKey(`day${c}`).open))],
    ["three root keys needed of three", (s) => (s.root_needed = 3)],
    ["good for one day", (s) => (s.good_until = m.addDays(s.issued, 1))],
    ["good for the day it was made on and no longer", (s) => (s.good_until = s.issued)],
    ["good for exactly 400 days", (s) => (s.good_until = m.addDays(s.issued, 400))],
    ["a key name of 32 characters", (s) => { s.daily["d".repeat(32)] = s.daily["daily-1"]; delete s.daily["daily-1"]; }],
    ["a key name that is one digit", (s) => { s.daily["7"] = s.daily["daily-1"]; delete s.daily["daily-1"]; }],
    ["two root keys needed of eight", (s) => "defgh".split("").forEach((c) => (s.root[`root-${c}`] = m.testKey(`r${c}`).open))],
  ];
  for (const [what, change] of most) {
    const copy = JSON.parse(KEYS[1].bytes.toString("utf8"));
    change(copy);
    expect(m.keysWellFormed(copy), `a keys statement with ${what} does not count as well formed`);
  }
  // A signature fits only the key, the kind and the bytes it was made for (VI3, VK11).
  const bytes = RELEASE[57].bytes;
  const good = m.sign(KEY["release-1"], "release", bytes);
  expect(m.fits(KEY["release-1"].open, "release", bytes, good), "a true signature does not fit");
  expect(!m.fits(KEY["release-1"].open, "daily", bytes, good), "a signature under a release statement fits a daily statement");
  expect(!m.fits(KEY["release-1"].open, "keys", bytes, good), "a signature under a release statement fits a keys statement");
  expect(!m.fits(KEY["daily-1"].open, "release", bytes, good), "a signature fits another key");
  expect(!m.fits(KEY["release-1"].open, "release", Buffer.concat([bytes, Buffer.from(" ")]), good), "a signature fits other bytes");
  for (const no of ["", "AAAA", good.slice(0, -2), `${good}A`, good.replace(/=/g, ""), ` ${good}`]) {
    expect(!m.fits(KEY["release-1"].open, "release", bytes, no), `a signature that is not in the form of one fits: "${no.slice(0, 12)}"`);
  }
  for (const no of ["", "AAAA", 7, null, KEY["release-1"].open.slice(1)]) {
    expect(!m.fits(no, "release", bytes, good), "a key that is not in the form of one checks a signature");
  }
  // A key counts once towards the number that must sign, under however many names it stands (VC3).
  const twoNames = { one: KEY["release-1"].open, two: KEY["release-1"].open, three: KEY["daily-1"].open };
  expect(m.signedBy(twoNames, "release", bytes, [["one", good], ["two", good], ["one", good]]) === 1, "a key that stands under two names counts twice");
  expect(m.signedBy(twoNames, "release", bytes, [["one", good], ["three", m.sign(KEY["daily-1"], "release", bytes)]]) === 2 && m.signedBy(twoNames, "release", bytes, [["three", good], ["four", good]]) === 0, "signatures are not counted by the key that made them");
}

// ---- Section 6.2: an index, byte for byte ---------------------------------------------------------------

section("Section 6.2: an index");
{
  // The index is printed whole, but for 56 of the 60 fingerprints of earlier indexes.
  const lines = honest.file.toString("utf8").trimEnd().split("\n");
  const isOne = (line) => /^   "[0-9a-f]{64}",?$/.test(line);
  const first = lines.findIndex(isOne);
  const count = lines.filter(isOne).length;
  expect(count === 60 && lines.slice(first, first + count).every(isOne), "the index of the example does not hold 60 fingerprints in one run");
  console.log([...lines.slice(0, first + 2), `   ... (${count - 4} more lines like these, left out of this page) ...`, ...lines.slice(first + count - 2)].join("\n"));
  const again = m.takeApart(honest.file);
  expect(!again.error && again.parts.length === 3, "the index of the example does not come apart into three parts");
  expect(m.assemble(again.parts).equals(honest.file), "an index taken apart and put together is not the same bytes");
  expect(honest.file.length < m.INDEX_MAX / 8, "the index of the example is not small");
  expect(honest.file.toString("latin1").startsWith("signed-index 1\nkeys "), "the index does not begin with its first line and a keys statement");
  const daily = JSON.parse(honest.dailyPart.bytes.toString("utf8"));
  expect(daily.before.sha256.length === 60 && daily.before.from === w.LAST - 60, "the index of the example does not name the 60 before it");
  expect(daily.before.sha256.slice(-7).join() === HISTORY.slice(w.FIRST, w.LAST).map((one) => one.fingerprint).join(), "the index of the example does not name the indexes of the history");
  expect(m.daysBetween(daily.issued, daily.good_until) === 14, "the index of the example is not good for 14 days");
  expect(!/https?:|:\/\/|www\./.test(honest.file.toString("latin1")), "an index holds an address");
  for (const one of again.parts) expect(m.read(one.bytes, one.kind) !== null && m.write(JSON.parse(one.bytes.toString("utf8"))).equals(one.bytes), `the ${one.kind} statement of the example is not in the one written form`);
}

// ---- Section 7.2: answers, worked ------------------------------------------------------------------------

const at411 = copyAt(411);
const at412 = copyAt(412);
const badName = m.part("release", w.releaseStatement(57, "2027-03-02", "1.4.2", { change: (b) => (b[KIND].file = "../browser.exe") }), [KEY["release-1"]]);
const unknownMembers = m.part("release", m.write({ ...JSON.parse(RELEASE[57].bytes.toString("utf8")), notes: "a member that this version does not know" }), [KEY["release-1"]]);

const ANSWERS = [
  ["The index of section 6.2", at411, honest.file, {}, [true, null, "newer", null]],
  ["The same, with the number in its daily statement changed to 413 and the signature left as it was", at411, changed(honest.file, (p) => (p[2].bytes = Buffer.from(p[2].bytes.toString("latin1").replace('"serial": 412', '"serial": 413'), "latin1"))), {}, [false, "VC4", "not read", null]],
  ["Index number 409, properly signed: an old one, sent again", at411, HISTORY[409].file, {}, [false, "VC6", "not read", null]],
  ["A properly signed index number 412 whose last day was 1 March 2027", at411, w.index({ serial: 412, issued: "2027-02-15", goodUntil: "2027-03-01", releasePart: RELEASE[56], earlier: w.fingerprintsBefore(412) }).file, {}, [false, "VC7", "not read", null]],
  ["A properly signed index that says it is good for 90 days", at411, w.index({ serial: 412, issued: "2027-03-02", goodUntil: m.addDays("2027-03-02", 90), releasePart: RELEASE[57], earlier: w.fingerprintsBefore(412) }).file, {}, [false, "VC7", "not read", null]],
  ["The index of section 6.2 with two million spaces after it", at411, Buffer.concat([honest.file, Buffer.alloc(2000000, 0x20)]), {}, [false, "VC1", "not read", null]],
  ["The same index under the first line `signed-index 2`", at411, Buffer.from(honest.file.toString("latin1").replace("signed-index 1\n", "signed-index 2\n"), "latin1"), {}, [false, "VC2", "not read", null]],
  ["The index of section 6.2, cut off 200 bytes before its end", at411, honest.file.subarray(0, honest.file.length - 200), {}, [false, "VC2", "not read", null]],
  ["The index of section 6.2 with its release statement and its daily statement in each other's place", at411, changed(honest.file, (p) => p.splice(1, 2, p[2], p[1])), {}, [false, "VC2", "not read", null]],
  ["An index number 412 signed with a key of the sender's own, under the name `daily-1`", at411, attacker([]).next({ after: 411, releasePart: RELEASE[57] }).file, {}, [false, "VC4", "not read", null]],
  ["The daily statement of section 6.2 beside release statement 56, which it was not made for", at411, m.assemble([KEYS[1], RELEASE[56], honest.dailyPart]), {}, [false, "VC5", "not read", null]],
  ["An index with a properly signed daily statement that lacks its lists", at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: RELEASE[57], earlier: w.fingerprintsBefore(412), change: (d) => { delete d.lists; return d; } }).file, {}, [false, "VC5", "not read", null]],
  ["A properly signed index whose release statement is signed with the daily key", at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: m.part("release", RELEASE[57].bytes, [KEY["daily-1"]]), earlier: w.fingerprintsBefore(412) }).file, {}, [true, null, "not usable", "VC9"]],
  ["A properly signed index number 413 that holds release statement 56 again, for a copy that has used 57", at412, later({ serial: 413, issued: TODAY, releasePart: RELEASE[56] }).file, {}, [true, null, "not usable", "VC10"]],
  ["A properly signed index of 20 April 2027 that still holds release statement 57, whose last day was 16 April", at412, later({ serial: 461, issued: "2027-04-20" }).file, { today: "2027-04-20" }, [true, null, "not usable", "VC10"]],
  ["A properly signed index whose release statement says it is good for 90 days", at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: m.part("release", w.releaseStatement(57, "2027-03-02", "1.4.2", { days: 90 }), [KEY["release-1"]]), earlier: w.fingerprintsBefore(412) }).file, {}, [true, null, "not usable", "VC10"]],
  ["A properly signed index whose release statement names the file `../browser.exe` for this kind of computer", at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: badName, earlier: w.fingerprintsBefore(412) }).file, {}, [true, null, "not usable", "VC11"]],
  ["The index of section 6.2, in a copy whose switch for updates is off", at411, honest.file, { readsVersions: false }, [true, null, "not read", null]],
  ["The index of section 6.2, in a copy for linux-x86_64 that runs 1.4.2", at411, honest.file, { kind: "linux-x86_64", running: "1.4.2" }, [true, null, "none newer", "VC11"]],
  ["The index of section 6.2, in a copy for a kind of computer that it does not name", at411, honest.file, { kind: "windows-arm64" }, [true, null, "none newer", null]],
  ["A properly signed index with a member that this version does not know in its release statement and in its daily statement", at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: unknownMembers, earlier: w.fingerprintsBefore(412), change: (d) => ({ ...d, notes: "a member that this version does not know" }) }).file, {}, [true, null, "newer", null]],
  ["The index of section 6.2, in a new copy that has kept no index yet", m.newCopy(KEYS[1].bytes), honest.file, {}, [true, null, "newer", null]],
  ["A properly signed index that says it was made on 10 March 2027, a week after today", at411, w.index({ serial: 412, issued: "2027-03-10", releasePart: RELEASE[57] }).file, {}, [false, "VC7", "not read", null]],
  ["A properly signed index whose release statement says it was made on 10 March 2027", at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: m.part("release", w.releaseStatement(57, "2027-03-10", "1.4.2"), [KEY["release-1"]]) }).file, {}, [true, null, "not usable", "VC10"]],
  ["A properly signed index whose daily statement gives its number twice, as 412 and then as 9999", at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: RELEASE[57], raw: (text) => text.replace('"serial": 412,', '"serial": 412,\n "serial": 9999,') }).file, {}, [false, "VC5", "not read", null]],
];

section("Section 7.2: answers, worked");
table(
  ["#", "The host answers", "The index", "What it says about the browser", "Why"],
  ANSWERS.map(([what, copy, file, more, [used, tag, browser, browserTag]], at) => {
    const answer = offer(copy, file, more);
    expect(answer.index.used === used, `section 7.2 row ${at + 1}: the index is ${answer.index.used ? "used" : "not used"}`);
    expect(used || tagOf(answer.index.why) === tag, `section 7.2 row ${at + 1}: refused by ${tagOf(answer.index.why)}, and the row expects ${tag}`);
    expect(answer.browser.state === browser, `section 7.2 row ${at + 1}: the browser's half is "${answer.browser.state}"`);
    expect(browser !== "not usable" || tagOf(answer.browser.why) === browserTag, `section 7.2 row ${at + 1}: the browser's half fails by ${tagOf(answer.browser.why)}, and the row expects ${browserTag}`);
    expect(used === (answer.lists !== null), `section 7.2 row ${at + 1}: lists are named by an index that is not used, or not named by one that is`);
    expect(used || (sameKept(answer.keep, copy) && answer.letGo.length === 0), `section 7.2 row ${at + 1}: a refused index changed what is kept`);
    expect(!used || (answer.keep.serial === answer.index.serial && answer.keep.fingerprint === answer.index.fingerprint && answer.keep.lastIndex.equals(file) && answer.keep.dailyKey === KEY["daily-1"].open && answer.keep.indexDay === where(more).today && answer.keep.indexMade === JSON.parse(m.takeApart(file).parts.at(-1).bytes.toString("utf8")).issued), `section 7.2 row ${at + 1}: an index that is used is not what is kept afterwards`);
    expect(browser === "newer" || browser === "none newer" || sameKept(answer.keep, copy, ["serial", "fingerprint", "before", "lastIndex", "dailyKey", "indexDay", "indexMade"]), `section 7.2 row ${at + 1}: a half about the browser that is not used changed what is kept of releases`);
    expect((browser !== "newer" && browser !== "none newer") || (answer.keep.releaseNumber === 57 && answer.keep.releaseKey === KEY["release-1"].open && answer.keep.releaseDay === where(more).today && (answer.keep.newerSince === where(more).today) === (browser === "newer")), `section 7.2 row ${at + 1}: a release statement that is used is not what is kept afterwards`);
    expect(!used || (answer.lists.daily === KEY["daily-1"].open && answer.lists.sha256 === JSON.parse(m.takeApart(file).parts.at(-1).bytes.toString("utf8")).lists.sha256), `section 7.2 row ${at + 1}: the lists are not handed on as the daily statement names them, with the daily key they came under`);
    expect((browser !== "newer" && browser !== "none newer") || (answer.browser.releaseKey === KEY["release-1"].open && answer.browser.release === 57), `section 7.2 row ${at + 1}: the answer does not name the release statement and the release key it came under`);
    vector("7.2", at + 1, what, answer);
    const why = !answer.index.used ? answer.index.why : answer.browser.state === "not read" || answer.browser.state === "newer" ? (answer.browser.state === "newer" ? answer.index.why : answer.browser.why) : answer.browser.why;
    return [at + 1, what, answer.index.used ? "used" : "not used", browserSays(answer), upper(why)];
  }),
);

{
  // The form (VC2): a statement that is too long, and too few or too many signatures.
  const long = w.index({ serial: 412, issued: "2027-03-02", releasePart: RELEASE[57], earlier: w.fingerprintsBefore(412), change: (d) => ({ ...d, notes: "x".repeat(m.STATEMENT_MAX) }) }).file;
  const tooLong = offer(at411, long);
  expect(!tooLong.index.used && tagOf(tooLong.index.why) === "VC2" && long.length < m.INDEX_MAX, `a statement of more than 16,000 bytes: ${tooLong.index.why}`);
  for (const [which, name] of [[0, "keys"], [1, "release"], [2, "daily"]]) {
    const none = offer(at411, changed(honest.file, (p) => (p[which].signatures = [])));
    expect(!none.index.used && tagOf(none.index.why) === "VC2", `a ${name} statement with no signature: ${none.index.why}`);
    const nine = offer(at411, changed(honest.file, (p) => (p[which].signatures = [...Array(9 - p[which].signatures.length).fill(["other", m.sign(KEY["root-d"], name, p[which].bytes)]), ...p[which].signatures])));
    expect(!nine.index.used && tagOf(nine.index.why) === "VC2", `a ${name} statement with nine signatures: ${nine.index.why}`);
    const eight = offer(at411, changed(honest.file, (p) => (p[which].signatures = [...Array(8 - p[which].signatures.length).fill(["other", m.sign(KEY["root-d"], name, p[which].bytes)]), ...p[which].signatures])));
    expect(eight.index.used && eight.browser.state === "newer", `a ${name} statement with eight signatures, the last of them true: ${eight.index.why}`);
  }
  // The daily statement is signed with a daily key, and with no other (VC4).
  for (const signer of [{ ...KEY["release-1"], name: "daily-1" }, KEY["release-1"], KEY["root-a"], { ...KEY["root-a"], name: "daily-1" }]) {
    const answer = offer(at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: RELEASE[57], earlier: w.fingerprintsBefore(412), signer }).file);
    expect(!answer.index.used && tagOf(answer.index.why) === "VC4", `a daily statement signed with ${signer.name}: ${answer.index.why}`);
  }
  // It names the keys statement in force (VC5).
  const forOne = later({ serial: 414, issued: "2027-03-04", signer: KEY["daily-2"] });
  const beside = offer(at412, m.assemble([KEYS[1], KEYS[2], RELEASE[57], forOne.dailyPart]), { today: "2027-03-04" });
  expect(!beside.index.used && tagOf(beside.index.why) === "VC5", `a daily statement made for keys statement 1 beside keys statement 2: ${beside.index.why}`);
  // Every member of the daily statement, lacking or wrong, in more than one way (VC5).
  const wrongs = [
    (d) => delete d.serial, (d) => (d.serial = 0), (d) => (d.serial = "412"), (d) => (d.serial = 412.5),
    (d) => delete d.issued, (d) => (d.issued = "2 March 2027"), (d) => delete d.good_until, (d) => (d.good_until = "2027-13-01"), (d) => (d.good_until = "2027-03-01"),
    (d) => delete d.keys, (d) => (d.keys.sha256 = "x"), (d) => delete d.keys.number,
    (d) => delete d.release, (d) => (d.release.sha256 = d.release.sha256.toUpperCase()), (d) => (d.release.number = "57"),
    (d) => delete d.lists, (d) => delete d.lists.date, (d) => (d.lists.length = 0), (d) => (d.lists.length = "4002000"), (d) => (d.lists.sha256 = d.lists.sha256.slice(1)),
    (d) => delete d.before, (d) => (d.before.from -= 1), (d) => (d.before.from += 1), (d) => d.before.sha256.pop(), (d) => d.before.sha256.push(w.hexOf("one more")), (d) => (d.before.sha256[0] = "x"), (d) => (d.before.sha256 = "none"),
    (d) => { d.before.from = d.serial - 61; d.before.sha256 = Array.from({ length: 61 }, (_, at) => w.hexOf(`index ${at}`)); },
    (d) => (d.lists.date = "yesterday"), (d) => (d.lists.date = "2027-02-30"), (d) => (d.lists.date = 20270302),
    (d) => (d.lists.sha256 = d.lists.sha256.toUpperCase()), (d) => (d.lists.sha256 = `${d.lists.sha256}0`), (d) => (d.lists.sha256 = `${d.lists.sha256} `), (d) => (d.lists = [d.lists]),
    (d) => (d.before.sha256[59] = "x"), (d) => (d.before.sha256[30] = d.before.sha256[30].toUpperCase()), (d) => (d.before.sha256[59] = `${d.before.sha256[59]}0`), (d) => (d.before.sha256[1] = 7),
    (d) => (d.before.from = "352"), (d) => (d.before.from = null), (d) => delete d.before.from, (d) => delete d.before.sha256, (d) => (d.before = [d.before]),
    (d) => (d.keys = [d.keys]), (d) => (d.keys.number = 0), (d) => (d.release.number = 0), (d) => (d.release.sha256 = 7), (d) => (d.keys.sha256 = `${d.keys.sha256}0`),
    (d) => (d.issued = 20270302), (d) => (d.good_until = null), (d) => (d.serial = -412), (d) => (d.serial = null), (d) => (d.kind = "release"), (d) => delete d.kind,
  ];
  wrongs.forEach((change, at) => {
    const answer = offer(m.newCopy(KEYS[1].bytes), w.index({ serial: 412, issued: "2027-03-02", releasePart: RELEASE[57], earlier: w.fingerprintsBefore(412), change: (d) => { change(d); return d; } }).file);
    expect(!answer.index.used && tagOf(answer.index.why) === "VC5", `a daily statement that is wrong in way ${at + 1} is used, or refused by ${tagOf(answer.index.why)}`);
  });
  // The list of earlier indexes is as long as it must be (VS2): with fingerprints left out at its
  // beginning, and the number of the first moved to fit, it is refused; so is an empty one.
  for (const cut of [1, 2, 59, 60]) {
    const short = offer(m.newCopy(KEYS[1].bytes), w.index({ serial: 412, issued: "2027-03-02", releasePart: RELEASE[57], change: (d) => { d.before.sha256 = d.before.sha256.slice(cut); d.before.from += cut; return d; } }).file);
    expect(!short.index.used && tagOf(short.index.why) === "VC5", `a list of earlier indexes that is ${cut} short is taken: ${short.index.why}`);
  }
  // While there are fewer than 60 before it, an index names all of them.
  for (const serial of [1, 2, 3, 60, 61, 62]) {
    const young = w.index({ serial, issued: "2027-03-02", releasePart: RELEASE[57] });
    const names = JSON.parse(young.dailyPart.bytes.toString("utf8")).before;
    expect(names.sha256.length === Math.min(60, serial - 1) && names.from === serial - names.sha256.length, `index number ${serial} names ${names.sha256.length} before it, from ${names.from}`);
    expect(offer(m.newCopy(KEYS[1].bytes), young.file).index.used, `index number ${serial} is not used by a new copy`);
  }
  // The number of the first is a number: `true` would add up like 1 in the language of this model.
  const truly = offer(m.newCopy(KEYS[1].bytes), w.index({ serial: 61, issued: "2027-03-02", releasePart: RELEASE[57], change: (d) => { d.before.from = true; return d; } }).file);
  expect(!truly.index.used && tagOf(truly.index.why) === "VC5", `a list of earlier indexes that begins at "true": ${truly.index.why}`);
  // A number is at most 9,007,199,254,740,991 (VI3): the one after it is no number of an index.
  const beyond = offer(m.newCopy(KEYS[1].bytes), w.index({ serial: 412, issued: "2027-03-02", releasePart: RELEASE[57], raw: (t) => t.replace('"serial": 412,', '"serial": 9007199254740992,').replace('"from": 352,', '"from": 9007199254740932,') }).file);
  expect(!beyond.index.used && tagOf(beyond.index.why) === "VC5", `an index with the number 9,007,199,254,740,992: ${beyond.index.why}`);
  const highest = offer(m.newCopy(KEYS[1].bytes), attacker(["daily-1"]).next({ serial: Number.MAX_SAFE_INTEGER }).file);
  expect(highest.index.used && highest.keep.serial === 9007199254740991, "an index with the highest number there is, is not used by a new copy");
  // Every member of the entry for this kind of computer, lacking or wrong (VC11, VI8).
  const entryWrongs = [
    (e) => delete e.version, (e) => (e.version = "1.4"), (e) => (e.version = "1.4.2-rc.1"), (e) => (e.version = 142),
    (e) => delete e.file, (e) => (e.file = "Browser.zip"), (e) => (e.file = "a/b.zip"), (e) => (e.file = "a..zip"), (e) => (e.file = "b.zip?x=1"), (e) => (e.file = ".zip"), (e) => (e.file = "x".repeat(101)), (e) => (e.file = "https://example.org/b.zip"),
    (e) => delete e.length, (e) => (e.length = 0), (e) => (e.length = m.PACKAGE_MAX + 1), (e) => (e.length = "61234567"),
    (e) => delete e.sha256, (e) => (e.sha256 = "x"), (e) => (e.sha256 = e.sha256.slice(2)),
    (e) => delete e.unpacked, (e) => (e.unpacked = m.UNPACKED_MAX + 1), (e) => (e.unpacked = 0),
    (e) => delete e.urgent, (e) => (e.urgent = "no"), (e) => (e.urgent = 0),
    (e) => (e.file = "-x.zip"), (e) => (e.file = "_x.zip"), (e) => (e.file = ".x.zip"), (e) => (e.file = "x.zip "), (e) => (e.file = ""), (e) => (e.file = 7),
    (e) => (e.sha256 = e.sha256.toUpperCase()), (e) => (e.sha256 = `${e.sha256}0`), (e) => (e.sha256 = ` ${e.sha256}`), (e) => (e.sha256 = 7),
    (e) => (e.length = 1.5), (e) => (e.length = -1), (e) => (e.unpacked = "187654321"), (e) => (e.version = "1.4.2 "), (e) => (e.version = "v1.4.2"), (e) => (e.urgent = null),
  ];
  entryWrongs.forEach((change, at) => {
    const releasePart = m.part("release", w.releaseStatement(57, "2027-03-02", "1.4.2", { change: (b) => change(b[KIND]) }), [KEY["release-1"]]);
    const answer = offer(at411, w.index({ serial: 412, issued: "2027-03-02", releasePart, earlier: w.fingerprintsBefore(412) }).file);
    expect(answer.index.used && answer.browser.state === "not usable" && tagOf(answer.browser.why) === "VC11", `an entry that is wrong in way ${at + 1}: ${answer.browser.state}, ${answer.browser.why}`);
    // The same fault in the entry for another kind of computer is not this copy's business.
    const other = m.part("release", w.releaseStatement(57, "2027-03-02", "1.4.2", { change: (b) => change(b["linux-x86_64"]) }), [KEY["release-1"]]);
    expect(offer(at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: other, earlier: w.fingerprintsBefore(412) }).file).browser.state === "newer", `an entry for another kind of computer that is wrong in way ${at + 1} stops this copy`);
  });
  const edge = m.part("release", w.releaseStatement(57, "2027-03-02", "1.4.2", { change: (b) => { b[KIND].length = m.PACKAGE_MAX; b[KIND].unpacked = m.UNPACKED_MAX; b[KIND].file = `${"x".repeat(96)}.zip`; } }), [KEY["release-1"]]);
  expect(offer(at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: edge, earlier: w.fingerprintsBefore(412) }).file).browser.state === "newer", "an entry at the very limits is not taken");
}

{
  // The form of the file, at its edges (VI2, VC2): each way in which a file is not as VI2 says.
  const text = honest.file.toString("latin1");
  const head = /\ndaily ([0-9]+)\n/.exec(text);
  const forms = [
    ["a byte after the last signature", `${text}x`],
    ["a line feed after the last signature", `${text}\n`],
    ["no line feed after the last signature", text.slice(0, -1)],
    ["lines that end with a carriage return and a line feed", text.replace(/\n/g, "\r\n")],
    ["a length with a zero in front", text.replace(head[0], `\ndaily 0${head[1]}\n`)],
    ["a length with a plus sign", text.replace(head[0], `\ndaily +${head[1]}\n`)],
    ["a length with a space after it", text.replace(head[0], `\ndaily ${head[1]} \n`)],
    ["a length that is one too small", text.replace(head[0], `\ndaily ${Number(head[1]) - 1}\n`)],
    ["a length that is one too large", text.replace(head[0], `\ndaily ${Number(head[1]) + 1}\n`)],
    ["a kind in capitals", text.replace(head[0], `\nDAILY ${head[1]}\n`)],
    ["a kind that is not known", text.replace(head[0], `\nnotes ${head[1]}\n`)],
    ["a signature under a name of 33 characters", text.replace("\nsig daily-1 ", `\nsig ${"d".repeat(33)} `)],
    ["a signature under a name with a capital", text.replace("\nsig daily-1 ", "\nsig Daily-1 ")],
    ["two spaces after the word sig", text.replace("\nsig daily-1 ", "\nsig  daily-1 ")],
    ["a signature with a space after it", text.replace(/==\n$/, "== \n")],
    ["a signature that is two characters short", text.replace(/[A-Za-z0-9+/]{2}==\n$/, "==\n")],
    ["a first line with a space after it", text.replace("signed-index 1\n", "signed-index 1 \n")],
    ["an empty line after the first", text.replace("signed-index 1\n", "signed-index 1\n\n")],
    ["no first line", text.replace("signed-index 1\n", "")],
    ["a carriage return at the end of the first line", text.replace("signed-index 1\n", "signed-index 1\r\n")],
    ["a carriage return at the end of the line before a statement", text.replace(head[0], `\ndaily ${head[1]}\r\n`)],
    ["a carriage return at the end of a signature line", text.replace(/==\n$/, "==\r\n")],
  ];
  for (const [what, to] of forms) {
    const answer = offer(at411, Buffer.from(to, "latin1"));
    expect(to !== text && !answer.index.used && tagOf(answer.index.why) === "VC2" && sameKept(answer.keep, at411), `the form: ${what}: ${answer.index.used ? "used" : answer.index.why}`);
  }
  // A name of 32 characters is in the form of one; no key stands under it, so the next check refuses.
  const longName = offer(at411, Buffer.from(text.replace("\nsig daily-1 ", `\nsig ${"d".repeat(32)} `), "latin1"));
  expect(tagOf(longName.index.why) === "VC4", `a signature under a name of 32 characters: ${longName.index.why}`);
  // The true signature counts wherever it stands among the eight (VC4, VC9), and so does a second key's.
  for (const which of [1, 2]) {
    for (const place of [0, 3, 7]) {
      const moved = offer(at411, changed(honest.file, (p) => {
        const others = Array.from({ length: 7 }, (_, n) => [`other-${n}`, m.sign(KEY["root-d"], p[which].kind, p[which].bytes)]);
        p[which].signatures = [...others.slice(0, place), ...p[which].signatures, ...others.slice(place)];
      }));
      expect(moved.index.used && moved.browser.state === "newer", `a true signature at place ${place + 1} of eight under the ${which === 1 ? "release" : "daily"} statement: ${moved.index.why}; ${moved.browser.why}`);
    }
  }
  // The parts, in every wrong number and order.
  const [k, r, d] = m.takeApart(honest.file).parts;
  const orders = [
    ["two release statements", [k, r, r, d]],
    ["two daily statements", [k, r, d, d]],
    ["no keys statement", [r, d]],
    ["no release statement", [k, d]],
    ["no daily statement", [k, r]],
    ["a keys statement after the release statement", [k, r, k, d]],
    ["a keys statement at the end", [k, r, d, k]],
    ["the daily statement first", [d, k, r]],
    ["nothing after the first line", []],
  ];
  for (const [what, list] of orders) {
    const answer = offer(at411, m.assemble(list));
    expect(!answer.index.used && tagOf(answer.index.why) === "VC2", `the parts: ${what}: ${answer.index.used ? "used" : answer.index.why}`);
  }
  // The same keys statement twice is no run of keys statements (VC3).
  const twice = offer(at411, m.assemble([k, k, r, d]));
  expect(!twice.index.used && tagOf(twice.index.why) === "VC3", `keys statement 1 twice: ${twice.index.why}`);
  // 32 keys statements are the most (VI2), and a copy follows all of them; 33 are too many.
  const chain = [KEYS[1]];
  for (let number = 2; number <= 33; number += 1) chain.push(m.part("keys", w.keysStatement(number, "2027-03-02"), [KEY["root-a"], KEY["root-b"]]));
  const with32 = offer(at411, w.index({ serial: 412, issued: "2027-03-02", keysParts: chain.slice(0, 32), releasePart: RELEASE[57] }).file);
  expect(with32.index.used && numberOf(with32.keep) === 32 && with32.keep.keysSteps.length === 31, `an index with 32 keys statements: ${with32.index.why}`);
  const with33 = offer(at411, w.index({ serial: 412, issued: "2027-03-02", keysParts: chain, releasePart: RELEASE[57] }).file);
  expect(!with33.index.used && tagOf(with33.index.why) === "VC2" && numberOf(with33.keep) === 1, `an index with 33 keys statements: ${with33.index.why}`);

  // Sizes, at the very number (VI1, VI2): a statement of 16,000 bytes is read and one of 16,001 is
  // not, for each kind of statement; an index of 64,000 bytes is used and one of 64,001 is not.
  const padded = (bytes, pad) => m.write({ ...JSON.parse(bytes.toString("utf8")), notes: "x".repeat(pad) });
  const sized = (bytes, target) => {
    let pad = 0;
    let made = bytes;
    for (let round = 0; round < 3; round += 1) {
      made = padded(bytes, pad);
      pad += target - made.length;
    }
    return made;
  };
  for (const [size, fits] of [[16000, true], [16001, false]]) {
    const daily = offer(at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: RELEASE[57], raw: (t) => sized(Buffer.from(t, "utf8"), size).toString("utf8") }).file);
    expect(daily.index.used === fits && (fits || tagOf(daily.index.why) === "VC2"), `a daily statement of ${size} bytes: ${daily.index.why}`);
    const releasePart = m.part("release", sized(RELEASE[57].bytes, size), [KEY["release-1"]]);
    expect(releasePart.bytes.length === size, "the release statement was not made as long as it should be");
    const release = offer(at411, w.index({ serial: 412, issued: "2027-03-02", releasePart }).file);
    expect(release.index.used === fits && (fits ? release.browser.state === "newer" : tagOf(release.index.why) === "VC2"), `a release statement of ${size} bytes: ${release.index.why}`);
    const keysPart = m.part("keys", sized(KEYS[2].bytes, size), [KEY["root-a"], KEY["root-b"]]);
    const keys = offer(at412, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], keysPart], signer: KEY["daily-2"] }).file, { today: "2027-03-04" });
    expect(keys.index.used === fits && numberOf(keys.keep) === (fits ? 2 : 1) && (fits || tagOf(keys.index.why) === "VC2"), `a keys statement of ${size} bytes: ${keys.index.why}`);
  }
  const bigKeys = [KEYS[1], m.part("keys", padded(KEYS[2].bytes, 15300), [KEY["root-a"], KEY["root-b"]]), m.part("keys", padded(KEYS[3].bytes, 15300), [KEY["root-a"], KEY["root-b"]])];
  const bigRelease = m.part("release", padded(w.releaseStatement(57, "2027-05-20", "1.4.2"), 15300), [KEY["release-1"]]);
  for (const [size, fits] of [[64000, true], [64001, false]]) {
    let pad = 0;
    let made = null;
    for (let round = 0; round < 4; round += 1) {
      made = later({ serial: 503, issued: "2027-06-01", keysParts: bigKeys, signer: KEY["daily-2"], releasePart: bigRelease, change: (dd) => ({ ...dd, notes: "x".repeat(pad) }) });
      pad += size - made.file.length;
    }
    const answer = offer(at412, made.file, { today: "2027-06-01" });
    expect(made.file.length === size && made.dailyPart.bytes.length <= m.STATEMENT_MAX, `the index of ${size} bytes was not made: ${made.file.length} bytes, with a daily statement of ${made.dailyPart.bytes.length}`);
    expect(answer.index.used === fits && (fits ? answer.browser.state === "newer" && numberOf(answer.keep) === 3 : tagOf(answer.index.why) === "VC1" && sameKept(answer.keep, at412)), `an index of ${size} bytes: ${answer.index.why}`);
  }

  // A statement is read only in the one form in which it is written (VI3), whichever kind it is,
  // however properly it is signed.
  const otherForms = [
    ["a member twice", (t) => t.replace(/\n "issued": "[0-9-]+",/, (all) => all + all)],
    ["a member twice, with two values", (t) => t.replace(/\n "issued": "[0-9-]+",/, (all) => `${all}\n "issued": "2027-01-01",`)],
    ["a number with a fraction of nothing", (t) => t.replace(/\n "(serial|number)": ([0-9]+),/, (all, name, n) => `\n "${name}": ${n}.0,`)],
    ["a number with an exponent", (t) => t.replace(/\n "(serial|number)": ([0-9]+),/, (all, name, n) => `\n "${name}": ${n}e0,`)],
    ["an escaped letter in the name of a member", (t) => t.replace('"issued"', '"issu\\u0065d"')],
    ["no line feed at its end", (t) => t.trimEnd()],
    ["two spaces where one belongs", (t) => t.replace('\n "issued"', '\n  "issued"')],
    ["a carriage return before a line feed", (t) => t.replace("\n", "\r\n")],
    ["everything on one line", (t) => `${JSON.stringify(JSON.parse(t))}\n`],
    ["a space before its first brace", (t) => ` ${t}`],
  ];
  for (const [what, raw] of otherForms) {
    const daily = offer(at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: RELEASE[57], raw }).file);
    expect(!daily.index.used && tagOf(daily.index.why) === "VC5" && sameKept(daily.keep, at411), `a daily statement with ${what}: ${daily.index.used ? "used" : daily.index.why}`);
    const releaseBytes = Buffer.from(raw(RELEASE[57].bytes.toString("utf8")), "utf8");
    const release = offer(at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: m.part("release", releaseBytes, [KEY["release-1"]]) }).file);
    expect(!releaseBytes.equals(RELEASE[57].bytes) && release.index.used && release.browser.state === "not usable" && tagOf(release.browser.why) === "VC9", `a release statement with ${what}: ${release.browser.state}, ${release.browser.why}`);
    const keysBytes = Buffer.from(raw(KEYS[2].bytes.toString("utf8")), "utf8");
    const keys = offer(at412, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], m.part("keys", keysBytes, [KEY["root-a"], KEY["root-b"]])], signer: KEY["daily-2"] }).file, { today: "2027-03-04" });
    expect(!keys.index.used && tagOf(keys.index.why) === "VC3" && numberOf(keys.keep) === 1 && sameKept(keys.keep, at412), `a keys statement with ${what}: ${keys.index.used ? "used" : keys.index.why}`);
  }
  // A member that this version does not know is passed over in a keys statement too (VI7).
  const keysWithMore = m.part("keys", padded(KEYS[2].bytes, 10), [KEY["root-a"], KEY["root-b"]]);
  const more = offer(at412, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], keysWithMore], signer: KEY["daily-2"] }).file, { today: "2027-03-04" });
  expect(more.index.used && numberOf(more.keep) === 2, `a keys statement with a member that this version does not know: ${more.index.why}`);
  // What the daily statement names of the two other statements is compared in every member (VC5, VC9).
  const named = [
    ["another number for the keys statement", (dd) => (dd.keys.number = 2), "VC5", null],
    ["another SHA-256 for the keys statement", (dd) => (dd.keys.sha256 = w.hexOf("another keys statement")), "VC5", null],
    ["another SHA-256 for the release statement", (dd) => (dd.release.sha256 = w.hexOf("another release statement")), "VC5", null],
    ["another number for the release statement", (dd) => (dd.release.number = 58), null, "VC9"],
  ];
  for (const [what, change, tag, browserTag] of named) {
    const answer = offer(at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: RELEASE[57], change: (dd) => { change(dd); return dd; } }).file);
    expect(tag ? !answer.index.used && tagOf(answer.index.why) === tag : answer.index.used && answer.browser.state === "not usable" && tagOf(answer.browser.why) === browserTag && answer.keep.releaseNumber === at411.releaseNumber, `a daily statement that names ${what}: ${answer.index.why}; ${answer.browser.why}`);
  }
  // What a release statement must hold (VC9), each member lacking or wrong.
  const releaseWrongs = [
    (s) => delete s.number, (s) => (s.number = 0), (s) => (s.number = "57"),
    (s) => delete s.issued, (s) => (s.issued = "2 March"), (s) => delete s.good_until, (s) => (s.good_until = "2027-02-30"), (s) => (s.good_until = "2027-03-01"),
    (s) => delete s.browser, (s) => (s.browser = null), (s) => (s.browser = [s.browser[KIND]]), (s) => (s.browser = "none"), (s) => (s.kind = "daily"),
  ];
  releaseWrongs.forEach((change, at) => {
    const statement = JSON.parse(RELEASE[57].bytes.toString("utf8"));
    change(statement);
    const answer = offer(at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: m.part("release", m.write(statement), [KEY["release-1"]]) }).file);
    // Where the release statement has no number that a daily statement could name, the daily statement is at fault first.
    const numbered = Number.isSafeInteger(statement.number) && statement.number >= 1;
    expect(numbered ? answer.index.used && answer.browser.state === "not usable" && tagOf(answer.browser.why) === "VC9" && answer.keep.releaseNumber === at411.releaseNumber && answer.keep.releaseDay === at411.releaseDay : !answer.index.used && tagOf(answer.index.why) === "VC5", `a release statement that is wrong in way ${at + 1}: ${answer.index.why}; ${answer.browser.state}, ${answer.browser.why}`);
  });
  // A release statement that is not usable changes nothing that is kept of releases (VC10), whatever number it claims.
  const claims = offer(at412, later({ serial: 413, issued: TODAY, releasePart: m.part("release", w.releaseStatement(90, "2027-03-02", "1.5.0", { days: 90 }), [KEY["release-1"]]) }).file);
  expect(claims.browser.state === "not usable" && claims.keep.releaseNumber === 57 && claims.keep.releaseDay === at412.releaseDay && claims.keep.newerSince === at412.newerSince, "a release statement that is not usable changes the number that is kept");
  const unsigned = offer(at412, later({ serial: 413, issued: TODAY, releasePart: m.part("release", w.releaseStatement(90, "2027-03-02", "1.5.0"), [w.OWN["release-1"]]) }).file);
  expect(unsigned.browser.state === "not usable" && tagOf(unsigned.browser.why) === "VC9" && unsigned.keep.releaseNumber === 57 && unsigned.keep.releaseKey === KEY["release-1"].open, "a release statement signed with another key changes what is kept");
  // The same number again is taken, one lower is not, and each limit of days at the very day (VC7, VC10).
  for (const [number, state] of [[56, "not usable"], [57, "newer"], [58, "newer"]]) {
    const answer = offer(at412, later({ serial: 413, issued: TODAY, releasePart: m.part("release", w.releaseStatement(number, "2027-03-02", "1.4.2"), [KEY["release-1"]]) }).file);
    expect(answer.browser.state === state && answer.keep.releaseNumber === Math.max(57, number), `release statement ${number}, to a copy that has used 57: ${answer.browser.state}`);
  }
  for (const [days, fits] of [[31, true], [32, false]]) {
    const answer = offer(at411, w.index({ serial: 412, issued: "2027-03-02", goodUntil: m.addDays("2027-03-02", days), releasePart: RELEASE[57] }).file);
    expect(answer.index.used === fits && (fits || tagOf(answer.index.why) === "VC7"), `an index good for ${days} days: ${answer.index.why}`);
  }
  for (const [days, fits] of [[62, true], [63, false]]) {
    const answer = offer(at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: m.part("release", w.releaseStatement(57, "2027-03-02", "1.4.2", { days }), [KEY["release-1"]]) }).file);
    expect(answer.index.used && (answer.browser.state === "newer") === fits && (fits || tagOf(answer.browser.why) === "VC10"), `a release statement good for ${days} days: ${answer.browser.state}`);
  }
  // The day a statement was made may be one day ahead of the computer's clock, and no more (VC7, VC10).
  for (let ahead = -2; ahead <= 3; ahead += 1) {
    const issued = m.addDays(TODAY, ahead);
    const index = offer(at411, w.index({ serial: 412, issued, releasePart: RELEASE[57] }).file);
    expect(index.index.used === ahead <= 1 && (ahead <= 1 || tagOf(index.index.why) === "VC7"), `an index made ${ahead} days from today: ${index.index.why}`);
    const release = offer(at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: m.part("release", w.releaseStatement(57, issued, "1.4.2"), [KEY["release-1"]]) }).file);
    expect(release.index.used && (release.browser.state === "newer") === ahead <= 1 && (ahead <= 1 || tagOf(release.browser.why) === "VC10"), `a release statement made ${ahead} days from today: ${release.browser.state}`);
  }
}

section("Section 7.3: versions, compared");
const VERSIONS = [
  ["1.4.2", "1.4.1", true],
  ["1.4.2", "1.4.2", false],
  ["1.4.1", "1.4.2", false],
  ["1.10.0", "1.9.9", true],
  ["2.0.0", "1.99.99", true],
  ["0.2.0", "0.2.0-rc.1", true],
  ["0.2.0", "0.3.0-rc.1", false],
  ["1.4", "1.3.0", false],
  ["1.4.2-rc.1", "1.4.1", false],
  ["01.4.2", "1.4.1", false],
  ["1.4.2", "one", false],
  ["99999.0.0", "1.4.1", true],
  ["100000.0.0", "1.4.1", false],
  ["1.4.2", "1.4.1+build5", false],
];
table(
  ["The release statement names", "The version that is running", "Offered?"],
  VERSIONS.map(([named, running, newer]) => {
    expect(m.isNewer(named, running) === newer, `versions: ${named} against ${running}`);
    return [`\`${named}\``, `\`${running}\``, m.isNewer(named, running) ? "yes" : "no"];
  }),
);
for (let a = 0; a < 3; a += 1) {
  for (const [low, high] of [[9, 10], [0, 1], [99, 100], [2, 11]]) {
    const one = [1, 1, 1];
    const two = [1, 1, 1];
    one[a] = low;
    two[a] = high;
    expect(m.isNewer(two.join("."), one.join(".")) && !m.isNewer(one.join("."), two.join(".")), `versions: place ${a + 1}, ${low} against ${high}`);
  }
}

{
  // A number of a version has at most five digits and no zero in front, in each of the three
  // places; a running version may have a tail of at most 32 small letters, digits, dots and hyphens.
  for (let place = 0; place < 3; place += 1) {
    const at = (value) => { const v = ["1", "1", "1"]; v[place] = value; return v.join("."); };
    expect(m.isNewer(at("99999"), "0.0.0") && !m.isNewer(at("100000"), "0.0.0") && !m.isNewer(at("01"), "0.0.0") && !m.isNewer(at("00"), "0.0.0") && !m.isNewer(at(""), "0.0.0"), `versions: the limits of place ${place + 1} of a named version`);
    expect(m.isNewer("99999.99999.99999", at("99998")) && !m.isNewer("99999.99999.99999", at("100000")) && !m.isNewer("99999.99999.99999", at("01")), `versions: the limits of place ${place + 1} of the running version`);
    expect(m.entryWellFormed({ ...w.entryFor("1.4.2", KIND), version: at("99999") }) && !m.entryWellFormed({ ...w.entryFor("1.4.2", KIND), version: at("100000") }) && !m.entryWellFormed({ ...w.entryFor("1.4.2", KIND), version: at("01") }), `versions: the limits of place ${place + 1} of the version in an entry`);
  }
  expect(m.isNewer("1.0.0", `1.0.0-${"a".repeat(32)}`) && !m.isNewer("1.0.0", `1.0.0-${"a".repeat(33)}`) && !m.isNewer("1.0.0", "1.0.0-RC1") && !m.isNewer("1.0.0", "1.0.0-") && !m.isNewer("1.0.1", "1.0.0 "), "versions: the tail of a running version");
}

// ---- Section 5.3: replacing a key, worked ----------------------------------------------------------------

section("Section 5.3: replacing a key, worked");
const with2 = offer(at412, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], KEYS[2]], signer: KEY["daily-2"] }).file, { today: "2027-03-04" });
const with3 = offer(with2.keep, later({ serial: 503, issued: "2027-06-01", keysParts: [KEYS[1], KEYS[2], KEYS[3]], signer: KEY["daily-2"], releasePart: m.part("release", w.releaseStatement(57, "2027-05-20", "1.4.2"), [KEY["release-1"]]) }).file, { today: "2027-06-01" });
const waiting = { ...with3.keep, staged: { version: "1.4.3", sha256: w.hexOf("package 1.4.3"), release: KEY["release-1"].open } };
const allKeys = [KEYS[1], KEYS[2], KEYS[3], KEYS[4]];
const sept = (keysParts, more = {}) => later({ serial: 595, issued: "2027-09-02", keysParts, signer: KEY["daily-2"], releasePart: RELEASE58, ...more }).file;
const newRoots = m.part("keys", w.keysStatement(2, "2027-03-04", { sets: { root: { "root-x": m.testKey("x").open, "root-y": m.testKey("y").open, "root-z": m.testKey("z").open }, release: { "release-1": KEY["release-1"].open }, daily: { "daily-1": KEY["daily-1"].open } } }), [KEY["root-a"], KEY["root-b"]]);
const pushed = offer(at412, attacker(["daily-1"]).next({ serial: Number.MAX_SAFE_INTEGER }).file);
const twoGood = [KEYS[1], KEYS[2], m.part("keys", KEYS[3].bytes, [KEY["root-a"]])];
const backAgain = m.part("keys", w.keysStatement(3, "2027-06-01", { daily: ["daily-1"] }), [KEY["root-a"], KEY["root-b"]]);
const afterPush = offer(pushed.keep, later({ serial: 413, issued: TODAY }).file);
const mended = offer({ ...pushed.keep, fetchedLists: { sha256: w.hexOf("lists of the attacker"), date: TODAY, daily: KEY["daily-1"].open } }, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], KEYS[2]], signer: KEY["daily-2"] }).file, { today: "2027-03-04" });

const KEYROWS = [
  ["The daily key is replaced: keys statement 2 names `daily-2` in the place of `daily-1`, and index 414 is signed with `daily-2`", "1, and index 412", with2, [true, null, 2]],
  ["After that, somebody who holds the old daily key sends index 412 again, which holds keys statement 1 alone", "2", offer(with2.keep, honest.file, { today: "2027-03-04" }), [false, "VC3", 2]],
  ["After that, the same sender makes a new index, signs it with `daily-1` and puts keys statements 1 and 2 in it", "2", offer(with2.keep, attacker(["daily-1"]).next({ after: 412, serial: 415, keysParts: [KEYS[1], KEYS[2]], issued: "2027-03-04" }).file, { today: "2027-03-04" }), [false, "VC4", 2]],
  ["Keys statement 2 is signed by one root key", "1", offer(at412, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], m.part("keys", KEYS[2].bytes, [KEY["root-a"]])], signer: KEY["daily-2"] }).file, { today: "2027-03-04" }), [false, "VC3", 1]],
  ["Keys statement 2 carries the signature of one root key twice", "1", offer(at412, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], m.part("keys", KEYS[2].bytes, [KEY["root-a"], KEY["root-a"]])], signer: KEY["daily-2"] }).file, { today: "2027-03-04" }), [false, "VC3", 1]],
  ["A keys statement 2 that names keys of the sender's own, signed by one true root key and one key of the sender's under a root key's name", "1", offer(at412, attacker(["root-a", "daily-1"]).next({ after: 412, keysParts: [KEYS[1], attacker(["root-a"]).keys()] }).file), [false, "VC3", 1]],
  ["A keys statement 2 that names three new root keys, signed by two of the old ones and by none of the new", "1", offer(at412, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], newRoots] }).file, { today: "2027-03-04" }), [false, "VC3", 1]],
  ["A root key was lost: keys statement 3 names `root-d` in the place of `root-c`, signed by `root-a` and `root-b`", "2", with3, [true, null, 3]],
  ["The release key is replaced: keys statement 4 names `release-2`, signed by `root-b` and `root-d`. The copy holds a package that came under `release-1`", "3, and a package that waits", offer(waiting, sept(allKeys), { today: "2027-09-02" }), [true, null, 4]],
  ["A copy that was not used for nine months gets the index of 2 September, which holds keys statements 1 to 4", "1, and index 412", offer(at412, sept(allKeys), { today: "2027-09-02" }), [true, null, 4]],
  ["The same copy gets an index that holds keys statements 2 to 4", "1, and index 412", offer(at412, sept(allKeys.slice(1)), { today: "2027-09-02" }), [true, null, 4]],
  ["The same copy gets an index that holds keys statements 3 and 4 alone", "1, and index 412", offer(at412, sept(allKeys.slice(2)), { today: "2027-09-02" }), [false, "VC3", 1]],
  ["The keys statement was not renewed: on 1 February 2028 the index still holds keys statement 1, whose last day was 5 January", "1, and index 412", offer(at412, later({ serial: 747, issued: "2028-02-01", releasePart: m.part("release", w.releaseStatement(60, "2028-01-20", "1.6.0"), [KEY["release-1"]]) }).file, { today: "2028-02-01" }), [false, "VC3", 1]],
  ["Somebody who holds the daily key sends an index with the highest number there is", "1, and index 412", pushed, [true, null, 1]],
  ["After that, the makers' index 413", "1, and the highest number", afterPush, [false, "VC6", 1]],
  ["After that, keys statement 2 replaces the daily key, and index 414 is signed with `daily-2`. The copy holds lists that came under `daily-1`", "1, the highest number, and fetched lists", mended, [true, null, 2]],
  ["A copy gets an index that holds keys statement 2, properly signed, and a daily statement that is signed with the old daily key", "1, and index 412", offer(at412, attacker(["daily-1"]).next({ after: 412, keysParts: [KEYS[1], KEYS[2]], issued: "2027-03-04" }).file, { today: "2027-03-04" }), [false, "VC4", 2]],
  ["An index holds keys statement 2, properly signed, and a keys statement 3 that one root key has signed", "1, and index 412", offer(at412, later({ serial: 503, issued: "2027-06-01", keysParts: twoGood, signer: KEY["daily-2"] }).file, { today: "2027-06-01" }), [false, "VC3", 2]],
  ["Keys statement 2 takes `daily-1` out, and a keys statement 3 in the same index names it again. The index is signed with `daily-1`", "1, and index 412", offer(at412, later({ serial: 503, issued: "2027-06-01", keysParts: [KEYS[1], KEYS[2], backAgain], signer: KEY["daily-1"], releasePart: m.part("release", w.releaseStatement(57, "2027-05-20", "1.4.2"), [KEY["release-1"]]) }).file, { today: "2027-06-01" }), [true, null, 3]],
];
table(
  ["#", "What happens", "The copy has kept keys statement", "The index", "Keys statement kept afterwards", "What the copy lets go", "Why"],
  KEYROWS.map(([what, kept, answer, [used, tag, number]], at) => {
    const now = JSON.parse(answer.keep.keys.toString("utf8")).number;
    expect(answer.index.used === used, `section 5.3 row ${at + 1}: the index is ${answer.index.used ? "used" : "not used"}`);
    expect(used || tagOf(answer.index.why) === tag, `section 5.3 row ${at + 1}: refused by ${tagOf(answer.index.why)}`);
    expect(now === number, `section 5.3 row ${at + 1}: keys statement ${now} is kept`);
    const given = answer.given.copy;
    expect(answer.keep.keysSteps.length - given.keysSteps.length === number - numberOf(given), `section 5.3 row ${at + 1}: the steps that are kept are not the steps that were followed`);
    expect(used || answer.letGo.length > 0 || sameKept(answer.keep, given, ["keys", "keysSteps"]), `section 5.3 row ${at + 1}: a refused index that lets go of nothing changed what is kept`);
    expect(answer.letGo.includes("the number and the fingerprint of the index it kept") === (given.serial !== null && given.dailyKey !== null && !Object.values(JSON.parse(answer.keep.keys.toString("utf8")).daily).includes(given.dailyKey)) || (at + 1 === 19), `section 5.3 row ${at + 1}: the kept number is let go of, or kept, against the key it came under`);
    vector("5.3", at + 1, what, answer);
    return [at + 1, what, kept, answer.index.used ? "used" : "not used", now, answer.letGo.length ? answer.letGo.join("; ") : "nothing", upper(answer.index.why)];
  }),
);
expect(with2.letGo.length === 1 && with2.keep.serial === 414, "replacing the daily key does not let go of the kept index number");
{
  // Row 19: a key that goes at one step is gone, though a later step of the same index names it again (VK8).
  const back = KEYROWS[18][2];
  expect(back.index.used && back.letGo.length === 1 && back.letGo[0] === "the number and the fingerprint of the index it kept" && back.keep.serial === 503 && back.keep.dailyKey === KEY["daily-1"].open, "a key that went and was named again: the kept number was not let go of");
  // Nothing of what a keys statement says is used before the root keys before it have signed (VC3):
  // one that nobody has signed and that does not hold what one must hold is refused for its signatures.
  const junk = JSON.parse(KEYS[2].bytes.toString("utf8"));
  junk.root_needed = 1;
  const unsignedJunk = offer(at412, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], m.part("keys", m.write(junk), [w.OWN["root-a"], w.OWN["root-b"]])] }).file, { today: "2027-03-04" });
  expect(!unsignedJunk.index.used && unsignedJunk.index.why.includes("root keys before it"), `a keys statement that nobody has signed and that is not well formed: ${unsignedJunk.index.why}`);
}
{
  // What a key that is gone takes with it is let go of even where the rest of the index is refused (VC3, VK8).
  const half = offer({ ...at412, fetchedLists: { sha256: "x", date: TODAY, daily: KEY["daily-1"].open } }, attacker(["daily-1"]).next({ after: 412, keysParts: [KEYS[1], KEYS[2]], issued: "2027-03-04" }).file, { today: "2027-03-04" });
  expect(!half.index.used && half.keep.serial === null && half.keep.fingerprint === null && half.keep.fetchedLists === null && half.letGo.length === 2, "a refused index with a new keys statement leaves what the old daily key brought");
  // A newer keys statement that is past its last day is still the next step: it is kept, what the
  // keys that are gone brought is let go of, and no index is used under it.
  const late = offer(at412, later({ serial: 900, issued: "2028-05-01", keysParts: [KEYS[1], KEYS[2]], signer: KEY["daily-2"], releasePart: m.part("release", w.releaseStatement(70, "2028-04-20", "1.9.0"), [KEY["release-1"]]) }).file, { today: "2028-05-01" });
  expect(!late.index.used && tagOf(late.index.why) === "VC3" && JSON.parse(late.keep.keys.toString("utf8")).number === 2 && late.keep.serial === null && late.letGo.length === 1, "a newer keys statement past its last day is not kept, or an index is used under it");
  // A key is the key, and not its name: another key under the old name is a key that is gone, and
  // the old key under a new name is not.
  const sameName = m.part("keys", w.keysStatement(2, "2027-03-04", { sets: { root: JSON.parse(KEYS[1].bytes).root, release: JSON.parse(KEYS[1].bytes).release, daily: { "daily-1": KEY["daily-2"].open } } }), [KEY["root-a"], KEY["root-b"]]);
  const renamed = offer(at412, later({ serial: 300, issued: "2027-03-04", keysParts: [KEYS[1], sameName], signer: { ...KEY["daily-2"], name: "daily-1" } }).file, { today: "2027-03-04" });
  expect(renamed.index.used && renamed.keep.serial === 300 && renamed.letGo.length === 1, "another key under the old name is not taken as a key that is gone");
  const newName = m.part("keys", w.keysStatement(2, "2027-03-04", { sets: { root: JSON.parse(KEYS[1].bytes).root, release: { "release-one": KEY["release-1"].open }, daily: { "daily-one": KEY["daily-1"].open } } }), [KEY["root-a"], KEY["root-b"]]);
  const same = offer({ ...at412, staged: { version: "1.4.2", sha256: w.entryFor("1.4.2", KIND).sha256, release: KEY["release-1"].open } }, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], newName], signer: { ...KEY["daily-1"], name: "daily-one" }, releasePart: m.part("release", RELEASE[57].bytes, [{ ...KEY["release-1"], name: "release-one" }]) }).file, { today: "2027-03-04" });
  expect(same.index.used && same.letGo.length === 0 && same.keep.staged !== null && same.keep.releaseNumber === 57 && same.browser.state === "newer", "the old keys under new names are taken as keys that are gone");
  // A release key that is gone takes the kept number with it: a number that was pushed high no
  // longer stands in the way of the makers' next release statement.
  const high = offer({ ...with3.keep, releaseNumber: 9000 }, sept(allKeys), { today: "2027-09-02" });
  expect(high.browser.state === "newer" && high.keep.releaseNumber === 58, "a release number that was pushed high outlives the key that pushed it");
  const stillHigh = offer({ ...with3.keep, releaseNumber: 9000 }, later({ serial: 595, issued: "2027-09-02", keysParts: allKeys.slice(0, 3), signer: KEY["daily-2"], releasePart: m.part("release", w.releaseStatement(58, "2027-09-02", "1.5.0"), [KEY["release-1"]]) }).file, { today: "2027-09-02" });
  expect(stillHigh.browser.state === "not usable" && stillHigh.keep.releaseNumber === 9000, "a kept release number is let go of although no release key is gone");
  // New root keys need the old root keys' word, and their own (VC3).
  const x = { ...m.testKey("x"), name: "root-x" };
  const y = { ...m.testKey("y"), name: "root-y" };
  const rootsBy = (signers) => offer(at412, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], m.part("keys", newRoots.bytes, signers)] }).file, { today: "2027-03-04" });
  const rootTries = [
    [[x, y], false],
    [[KEY["root-a"], x, y], false],
    [[KEY["root-a"], KEY["root-b"], x], false],
    [[KEY["root-a"], KEY["root-b"]], false],
    [[KEY["root-a"], KEY["root-b"], x, y], true],
    [[KEY["root-c"], KEY["root-b"], y, x], true],
  ];
  for (const [signers, follows] of rootTries) {
    const answer = rootsBy(signers);
    const number = JSON.parse(answer.keep.keys.toString("utf8")).number;
    expect(number === (follows ? 2 : 1) && answer.index.used === follows, `new root keys signed by ${signers.map((key) => key.name).join(", ")}: keys statement ${number} is kept`);
  }
  // A keys statement with the next number and two root keys' signatures, which does not hold what
  // one must hold, is not followed (VC3, VK6).
  const illFormed = [
    ["one root key needed", (s) => (s.root_needed = 1)],
    ["good for 500 days", (s) => (s.good_until = m.addDays(s.issued, 500))],
    ["two root keys", (s) => delete s.root["root-c"]],
    ["no daily key", (s) => (s.daily = {})],
    ["the daily key as release key", (s) => (s.release = { ...s.daily })],
    ["a root key as daily key", (s) => (s.daily = { "daily-2": s.root["root-a"] })],
  ];
  for (const [what, change] of illFormed) {
    const statement = JSON.parse(KEYS[2].bytes.toString("utf8"));
    change(statement);
    const answer = offer(at412, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], m.part("keys", m.write(statement), [KEY["root-a"], KEY["root-b"], KEY["root-c"]])], signer: KEY["daily-2"] }).file, { today: "2027-03-04" });
    expect(!answer.index.used && tagOf(answer.index.why) === "VC3" && JSON.parse(answer.keep.keys.toString("utf8")).number === 1, `a keys statement with ${what} is followed`);
  }
}
{
  const nine = offer(waiting, sept(allKeys), { today: "2027-09-02" });
  expect(nine.keep.staged === null && nine.letGo.includes("the package that waited") && nine.letGo.includes("the number of the release statement it kept"), "a replaced release key leaves its package waiting");
  expect(nine.browser.state === "newer" && nine.browser.entry.version === "1.5.0", "after the release key was replaced, the new release statement is not usable");
  expect(mended.keep.fetchedLists === null && mended.keep.serial === 414, "a replaced daily key leaves the lists that came under it, or the pushed number");
  const kept = offer({ ...at412, fetchedLists: { sha256: "x", date: TODAY, daily: KEY["daily-1"].open }, staged: { version: "1.4.2", sha256: w.entryFor("1.4.2", KIND).sha256, release: KEY["release-1"].open } }, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], KEYS[2]], signer: KEY["daily-2"] }).file, { today: "2027-03-04" });
  expect(kept.keep.staged !== null && kept.keep.releaseNumber === 57 && kept.keep.releaseKey === KEY["release-1"].open && kept.keep.fetchedLists === null && kept.letGo.length === 2, "a replaced daily key lets go of what came under the release key, or keeps the lists");
  // Each thing is let go of with the key it came under, and with no other (VK8). A copy that keeps
  // one thing under each of two daily keys and two release keys follows a statement that takes
  // out one key of each kind.
  const twoEach = m.part("keys", w.keysStatement(2, "2027-03-04", { daily: ["daily-1", "daily-2"], release: ["release-1", "release-2"] }), [KEY["root-a"], KEY["root-b"]]);
  for (const goneDaily of ["daily-1", "daily-2"]) {
    for (const goneRelease of ["release-1", "release-2"]) {
      const stays = { daily: goneDaily === "daily-1" ? "daily-2" : "daily-1", release: goneRelease === "release-1" ? "release-2" : "release-1" };
      const three = m.part("keys", w.keysStatement(3, "2027-03-05", { daily: [stays.daily], release: [stays.release] }), [KEY["root-a"], KEY["root-b"]]);
      for (let bits = 0; bits < 16; bits += 1) {
        const under = { index: bits & 1 ? "daily-1" : "daily-2", lists: bits & 2 ? "daily-1" : "daily-2", number: bits & 4 ? "release-1" : "release-2", waits: bits & 8 ? "release-1" : "release-2" };
        const copy = { ...at412, keys: twoEach.bytes, dailyKey: KEY[under.index].open, fetchedLists: { sha256: "x", date: TODAY, daily: KEY[under.lists].open }, releaseKey: KEY[under.number].open, staged: { version: "1.4.2", sha256: w.entryFor("1.4.2", KIND).sha256, release: KEY[under.waits].open } };
        // The index is signed with a key of the sender's own, so that nothing but the keys is taken from it.
        const answer = offer(copy, later({ serial: 414, issued: "2027-03-05", keysParts: [KEYS[1], twoEach, three], signer: w.OWN["daily-1"] }).file, { today: "2027-03-05" });
        const what = `keys: ${goneDaily} and ${goneRelease} go, and the copy keeps ${JSON.stringify(under)}`;
        expect(!answer.index.used && numberOf(answer.keep) === 3, `${what}: keys statement ${numberOf(answer.keep)} is kept`);
        expect((answer.keep.serial === null && answer.keep.fingerprint === null && answer.keep.before === null && answer.keep.lastIndex === null && answer.keep.dailyKey === null) === (under.index === goneDaily) && (answer.keep.serial === 412) === (under.index !== goneDaily), `${what}: the kept index`);
        expect((answer.keep.fetchedLists === null) === (under.lists === goneDaily), `${what}: the fetched lists`);
        expect((answer.keep.releaseNumber === null && answer.keep.releaseKey === null) === (under.number === goneRelease) && (answer.keep.releaseNumber === 57) === (under.number !== goneRelease), `${what}: the kept release number`);
        expect((answer.keep.staged === null) === (under.waits === goneRelease), `${what}: the package that waits`);
        expect(answer.letGo.length === [under.index === goneDaily, under.lists === goneDaily, under.number === goneRelease, under.waits === goneRelease].filter(Boolean).length, `${what}: the list of what was let go has ${answer.letGo.length} entries`);
      }
    }
  }
  // The steps that held are kept, with their signatures, and each is the statement as it stood in the index.
  const steps = offer(at412, sept(allKeys), { today: "2027-09-02" }).keep.keysSteps;
  expect(steps.length === 3 && steps.every((one, at) => one.bytes.equals(allKeys[at + 1].bytes) && JSON.stringify(one.signatures) === JSON.stringify(allKeys[at + 1].signatures)), "the steps that are kept are not the keys statements that were followed");
  // The number of root keys that must sign is the old statement's for the old keys and the new one's for the new (VC3).
  const threeOfThree = m.part("keys", m.write({ ...JSON.parse(w.keysStatement(2, "2027-03-04").toString("utf8")), root_needed: 3 }), [KEY["root-a"], KEY["root-b"]]);
  const needsThree = offer(at412, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], threeOfThree] }).file, { today: "2027-03-04" });
  expect(!needsThree.index.used && tagOf(needsThree.index.why) === "VC3" && numberOf(needsThree.keep) === 1, "a keys statement that asks for three of its own root keys is followed with two");
  const allThree = offer(at412, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], m.part("keys", threeOfThree.bytes, [KEY["root-a"], KEY["root-b"], KEY["root-c"]])] }).file, { today: "2027-03-04" });
  expect(allThree.index.used && numberOf(allThree.keep) === 2, "a keys statement that asks for three of its own root keys, signed by three, is not followed");
  const afterThree = offer(allThree.keep, later({ serial: 415, issued: "2027-03-05", keysParts: [KEYS[1], m.part("keys", threeOfThree.bytes, [KEY["root-a"], KEY["root-b"], KEY["root-c"]]), m.part("keys", w.keysStatement(3, "2027-03-05"), [KEY["root-a"], KEY["root-b"]])] }).file, { today: "2027-03-05" });
  expect(!afterThree.index.used && tagOf(afterThree.index.why) === "VC3" && numberOf(afterThree.keep) === 2, "a keys statement is followed with two signatures where the statement before it asks for three");
  // A keys statement is good on its last day and not on the day after (VC3).
  for (const [today, fits] of [["2028-01-05", true], ["2028-01-06", false]]) {
    const answer = offer(at412, later({ serial: 720, issued: today, releasePart: m.part("release", w.releaseStatement(60, today, "1.6.0"), [KEY["release-1"]]) }).file, { today });
    expect(answer.index.used === fits && (fits || tagOf(answer.index.why) === "VC3"), `keys statement 1 on ${today}: ${answer.index.why}`);
  }
  const old = offer(at412, later({ serial: 747, issued: "2028-02-01" }).file, { today: "2028-02-01" });
  expect(!old.index.used && old.lists === null, "an index is used under a keys statement that is past its last day");
}

// Every copy, every range of keys statements in an index (VC3).
{
  const fresh = (number) => {
    let copy = m.newCopy(KEYS[1].bytes);
    if (number > 1) copy = { ...copy, keys: KEYS[number].bytes };
    return copy;
  };
  let tried = 0;
  for (let kept = 1; kept <= 4; kept += 1) {
    for (let from = 1; from <= 4; from += 1) {
      for (let to = from; to <= 4; to += 1) {
        const signer = to >= 2 ? KEY["daily-2"] : KEY["daily-1"];
        const releasePart = to >= 4 ? RELEASE58 : m.part("release", w.releaseStatement(57, "2027-08-30", "1.4.2"), [KEY["release-1"]]);
        const answer = offer(fresh(kept), later({ serial: 595, issued: "2027-09-02", keysParts: allKeys.slice(from - 1, to), signer, releasePart }).file, { today: "2027-09-02" });
        const follows = from <= kept + 1 && to >= kept;
        tried += 1;
        expect(answer.index.used === follows, `keys: a copy with statement ${kept} and an index with ${from} to ${to}: ${answer.index.used ? "used" : "not used"}`);
        expect(follows || (tagOf(answer.index.why) === "VC3" && sameKept(answer.keep, fresh(kept), ["noReleaseSince"]) && answer.keep.noReleaseSince === "2027-09-02"), `keys: a copy with statement ${kept} and an index with ${from} to ${to}: a run that cannot be followed changes what is kept`);
        expect(!follows || answer.keep.keysSteps.length === to - kept, `keys: a copy with statement ${kept} and an index with ${from} to ${to} keeps ${answer.keep.keysSteps.length} steps`);
        expect(JSON.parse(answer.keep.keys.toString("utf8")).number === (follows ? to : kept), `keys: a copy with statement ${kept} and an index with ${from} to ${to} keeps the wrong statement`);
      }
    }
  }
  expect(tried === 40, "the sweep of keys statements did not try 40 cases");
}

// ---- Section 5.5: a build and a profile ------------------------------------------------------------------

section("Section 5.5: a build and a profile, worked");
const thieves2 = attacker(["root-a", "root-b"]).keys();
const thievesSets = (({ root, release, daily }) => ({ root, release, daily }))(JSON.parse(thieves2.bytes.toString("utf8")));
const thieves3 = m.part("keys", w.keysStatement(3, TODAY, { sets: thievesSets }), [KEY["root-a"], KEY["root-b"]]);
const thieves4 = m.part("keys", w.keysStatement(4, TODAY, { sets: thievesSets }), [KEY["root-a"], KEY["root-b"]]);
const xyz = ["x", "y", "z"].map((name) => ({ ...m.testKey(name), name: `root-${name}` }));
const mendedBuild = m.part("keys", w.keysStatement(3, "2027-03-10", { sets: { root: Object.fromEntries(xyz.map((key) => [key.name, key.open])), release: { "release-2": KEY["release-2"].open }, daily: { "daily-2": KEY["daily-2"].open } } }), [xyz[0], xyz[1]]);
const full = { ...at412, fetchedLists: { sha256: w.hexOf("lists"), date: TODAY, daily: KEY["daily-1"].open }, staged: { version: "1.4.2", sha256: w.entryFor("1.4.2", KIND).sha256, release: KEY["release-1"].open } };
const forgedStep = attacker(["root-a"]).keys();
const at4 = offer(at412, sept(allKeys), { today: "2027-09-02" }).keep;
const STARTKEYS = [
  ["A new profile", "nothing yet", m.newCopy(KEYS[1].bytes), KEYS[1], [1, "both", 0]],
  ["The copy followed keys statement 2 from an index. The build still carries 1", "2, and the step from 1 to it", with2.keep, KEYS[1], [2, "the profile", 0]],
  ["The browser was updated, and the new build carries keys statement 2, which the copy had followed already", "2, and the step from 1 to it", with2.keep, KEYS[2], [2, "both", 0]],
  ["The copy followed keys statements 2 to 4. The build carries 2", "4, and the steps from 1 to it", at4, KEYS[2], [4, "the profile", 0]],
  ["A newer version was installed by hand over a copy that had been away. The profile keeps index 412, fetched lists and a package that waits", "1", full, KEYS[2], [2, "the build", 4]],
  ["The copy of rows 14 and 15 of section 5.3, which holds the highest number there is, gets a build by hand that carries keys statement 2", "1, and the highest number", pushed.keep, KEYS[2], [2, "the build", 2]],
  ["The profile holds a keys statement 2 that names somebody else's keys and that one root key has signed, with that step", "a false 2", { ...full, keys: forgedStep.bytes, keysSteps: [forgedStep] }, KEYS[1], [1, "the build", 4]],
  ["The profile holds the true keys statement 3 and no step that leads to it", "3, and no steps", { ...with3.keep, keysSteps: [] }, KEYS[1], [1, "the build", 2]],
  ["The profile holds the true keys statement 3 and only the step from 2 to it", "3, and one step", { ...with3.keep, keysSteps: with3.keep.keysSteps.slice(1) }, KEYS[1], [1, "the build", 2]],
  ["Two root keys were stolen. The profile holds keys statements 2 to 4 of the thieves, each properly signed with those two keys. The makers' new build carries a keys statement 3 with three new root keys", "the thieves' 4, and the steps to it", { ...full, keys: thieves4.bytes, keysSteps: [thieves2, thieves3, thieves4] }, mendedBuild, [3, "the build", 4]],
  ["The same profile, and a build that still carries keys statement 1", "the thieves' 4, and the steps to it", { ...full, keys: thieves4.bytes, keysSteps: [thieves2, thieves3, thieves4] }, KEYS[1], [4, "the profile", 0]],
  ["What the profile keeps of the keys cannot be read", "bytes that are no statement", { ...full, keys: Buffer.from("not a statement\n", "utf8") }, KEYS[1], [1, "the build", 4]],
  ["The profile holds the thieves' keys statement 2, with its step. The build carries the makers' keys statement 2", "the thieves' 2", { ...full, keys: thieves2.bytes, keysSteps: [thieves2] }, KEYS[2], [2, "the build", 4]],
  ["The copy followed keys statements 2 to 4 and was then updated to a build that carries 4. A build that carries 1 is started again: the browser went back (VA5), or somebody put the old version there", "4, and the steps from 1 to it", m.atStart(at4, allKeys[3].bytes).keep, KEYS[1], [4, "the profile", 0]],
  ["A copy on a build that carries 1 followed keys statements 2 and 3. A build that carries 4 was installed by hand and took over. Then the build that carries 1 was put back", "4, and the steps that the newer build carries", m.atStart(with3.keep, allKeys[3].bytes, allKeys.slice(1)).keep, KEYS[1], [4, "the profile", 0]],
];
const WHY55 = ["is the one inside", "follows from", "is the one inside", "follows from", "inside the build is newer", "inside the build is newer", "does not follow", "does not follow", "does not follow", "does not follow", "follows from", "cannot be read", "has the number of the one inside the build and is another", "follows from", "follows from"];
table(
  ["#", "What happens", "The profile keeps keys statement", "The build carries", "In force afterwards", "taken from", "What the copy lets go", "Why"],
  STARTKEYS.map(([what, keeps, copy, build, [number, from, gone]], at) => {
    const result = m.atStart(freeze(copy), build.bytes);
    expect(result.inForce === number && numberOf(result.keep) === number && result.from === from, `section 5.5 row ${at + 1}: keys statement ${result.inForce} is in force, from ${result.from}`);
    expect(result.letGo.length === gone, `section 5.5 row ${at + 1}: ${result.letGo.length} things are let go of`);
    expect(result.why.includes(WHY55[at]), `section 5.5 row ${at + 1}: the reason given is: ${result.why}`);
    if (from === "the build") {
      const k = result.keep;
      expect(k.keys.equals(build.bytes) && k.keysSteps.length === 0 && k.serial === null && k.fingerprint === null && k.before === null && k.lastIndex === null && k.dailyKey === null && k.releaseNumber === null && k.releaseKey === null && k.fetchedLists === null && k.staged === null && k.newerSince === null, `section 5.5 row ${at + 1}: something that a key vouched for is still kept`);
      expect(JSON.stringify(k.evidence) === JSON.stringify(copy.evidence) && JSON.stringify(k.twoAnswers) === JSON.stringify(copy.twoAnswers) && k.unusable.length === 0 && k.heldBack.length === 0 && k.releaseDay === null && k.noReleaseSince === null && k.indexMade === null && k.named === null, `section 5.5 row ${at + 1}: the note is lost, or something else is still kept`);
    } else {
      expect(sameKept(result.keep, copy) && result.keep.keysSteps.length === copy.keysSteps.length, `section 5.5 row ${at + 1}: a start changed what is kept, or dropped a step`);
    }
    return [at + 1, what, keeps, JSON.parse(build.bytes.toString("utf8")).number, result.inForce, from === "both" ? "either: they are the same" : from, result.letGo.length ? result.letGo.join("; ") : "nothing", upper(result.why)];
  }),
);
{
  // After the build's statement has taken over, the makers' next index is used (threat VT10).
  const after = m.atStart(pushed.keep, KEYS[2].bytes).keep;
  const next = offer(after, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], KEYS[2]], signer: KEY["daily-2"] }).file, { today: "2027-03-04" });
  expect(next.index.used && next.keep.serial === 414, "after a build by hand, the makers' index is still refused");
  // A note about two answers outlives a build that takes over. What is remembered of packages that
  // failed does not: it was remembered on the word of a release key.
  const marked = { ...full, twoAnswers: { serial: 412, kept: "a", seen: "b", day: TODAY }, evidence: [{ serial: 412 }], unusable: ["u"], heldBack: [{ sha256: "h", until: "2027-03-20" }] };
  const kept = m.atStart(marked, KEYS[2].bytes).keep;
  expect(kept.twoAnswers?.serial === 412 && kept.evidence.length === 1 && kept.unusable.length === 0 && kept.heldBack.length === 0, "a build that takes over removes the note, or keeps what is remembered of packages");
  expect(m.atStart(marked, KEYS[2].bytes).letGo.length === 5 && m.atStart(marked, KEYS[2].bytes).letGo.includes("what it remembered of packages that failed") && m.atStart({ ...marked, heldBack: [] }, KEYS[2].bytes).letGo.length === 5 && m.atStart({ ...marked, unusable: [] }, KEYS[2].bytes).letGo.length === 5, "a build that takes over does not say that it lets go of what is remembered of packages");
  // A copy that followed the keys statements and then ran a build that carries the newest keeps
  // its steps, so that an older build, started again, does not put its own statement in force.
  const updated = m.atStart(at4, allKeys[3].bytes);
  const again = m.atStart(updated.keep, KEYS[1].bytes);
  expect(updated.from === "both" && updated.keep.keysSteps.length === 3 && again.from === "the profile" && again.inForce === 4 && again.letGo.length === 0 && again.keep.serial === at4.serial, "a copy that goes back to an older build forgets the keys statements it followed");
  const stolenOld = offer(again.keep, w.index({ serial: 700, issued: "2027-09-03", releasePart: attacker(["daily-1"]).release(59), signer: KEY["daily-1"] }).file, { today: "2027-09-03" });
  expect(!stolenOld.index.used && tagOf(stolenOld.index.why) === "VC3", `after going back to an older build, an index under keys statement 1 alone: ${stolenOld.index.why}`);
  // Every kept statement against every build, with the true steps (16 cases), and with one step taken out.
  for (let has = 1; has <= 4; has += 1) {
    for (let build = 1; build <= 4; build += 1) {
      const copy = has === 1 ? at412 : offer(at412, sept(allKeys.slice(0, has), has < 4 ? { releasePart: m.part("release", w.releaseStatement(57, "2027-08-30", "1.4.2"), [KEY["release-1"]]) } : {}), { today: "2027-09-02" }).keep;
      expect(numberOf(copy) === has, `a copy that should keep keys statement ${has} keeps ${numberOf(copy)}`);
      const result = m.atStart(copy, allKeys[build - 1].bytes);
      expect(result.inForce === Math.max(has, build) && result.from === (has === build ? "both" : has > build ? "the profile" : "the build"), `a profile with keys statement ${has} and a build with ${build}: ${result.inForce} from ${result.from}`);
      expect((result.keep.serial === null) === (build > has), `a profile with keys statement ${has} and a build with ${build}: the kept index`);
      for (let out = 0; out < copy.keysSteps.length; out += 1) {
        const lame = m.atStart({ ...copy, keysSteps: copy.keysSteps.filter((_, at) => at !== out) }, allKeys[build - 1].bytes);
        const needed = out + 2 > build;
        expect(lame.from === (has === build ? "both" : has > build && !needed ? "the profile" : "the build"), `a profile with keys statement ${has}, without its step to ${out + 2}, and a build with ${build}: from ${lame.from}`);
      }
    }
  }
}

// ---- Section 4.2: who can do what -------------------------------------------------------------------------

function attempts(holds) {
  const a = attacker(holds);
  const roots = ["root-a", "root-b", "root-c"].filter((name) => holds.includes(name)).length;
  const tries = [];
  // Without new keys: the attacker's index, signed with whatever stands for the daily key.
  tries.push(offer(at412, a.next({ after: 412, releasePart: a.release() }).file));
  // With a keys statement of the attacker's, which names their own keys for both.
  const own = attacker([]);
  tries.push(offer(at412, w.index({ serial: 413, issued: TODAY, keysParts: [KEYS[1], a.keys()], releasePart: own.release(), lists: { date: TODAY, length: 4321000, sha256: w.hexOf("lists of the attacker") }, earlier: w.fingerprintsBefore(413), signer: w.OWN["daily-1"] }).file));
  const lists = tries.some((answer) => answer.index.used && answer.lists.sha256 === w.hexOf("lists of the attacker"));
  const program = tries.some((answer) => answer.browser.state === "newer" && answer.browser.entry.sha256 === w.hexOf(`the attacker's program ${answer.browser.entry.file}`));
  const keys = tries.some((answer) => JSON.parse(answer.keep.keys.toString("utf8")).daily["daily-1"] === w.OWN["daily-1"].open);
  return { lists, program, keys, roots };
}

section("Section 4.2: who can do what");
const HOLDINGS = [
  ["The host alone", []],
  ["The host and the daily key", ["daily-1"]],
  ["The host and the release key", ["release-1"]],
  ["The host, the daily key and the release key", ["daily-1", "release-1"]],
  ["The host, the daily key and one root key", ["daily-1", "root-a"]],
  ["The host and two root keys", ["root-a", "root-c"]],
  ["The host and every key but the root keys", ["daily-1", "release-1"]],
  ["The host and all three root keys", ["root-a", "root-b", "root-c"]],
].filter(([name]) => name !== "The host and every key but the root keys");
table(
  ["Whoever holds", "can make the browser use lists of their own", "can make the browser install a program of their own", "can put keys of their own in the place of the makers'"],
  HOLDINGS.map(([name, holds]) => {
    const got = attempts(holds);
    return [name, got.lists ? "yes" : "no", got.program ? "yes" : "no", got.keys ? "yes" : "no"];
  }),
);
{
  const names = ["daily-1", "release-1", "root-a", "root-b", "root-c"];
  for (let bits = 0; bits < 32; bits += 1) {
    const holds = names.filter((_, at) => bits & (1 << at));
    const got = attempts(holds);
    const daily = holds.includes("daily-1");
    const release = holds.includes("release-1");
    // Written out a second time: what each holding should be able to do.
    expect(got.lists === (daily || got.roots >= 2), `holding ${holds.join(", ") || "nothing"}: lists ${got.lists}`);
    expect(got.program === ((daily && release) || got.roots >= 2), `holding ${holds.join(", ") || "nothing"}: program ${got.program}`);
    expect(got.keys === got.roots >= 2, `holding ${holds.join(", ") || "nothing"}: keys ${got.keys}`);
  }
}

// ---- Section 8.2: the same index for everybody, worked ----------------------------------------------------------

section("Section 8.2: two answers, worked");
const thief = attacker(["daily-1"]);
const forOne = thief.next({ after: 411, serial: 412, issued: "2027-03-02" }); // another index 412, for one person
const quietly = offer(at411, forOne.file);
const waits142 = { version: "1.4.2", sha256: w.entryFor("1.4.2", KIND).sha256, release: KEY["release-1"].open };
const true413 = later({ serial: 413, issued: TODAY });
const noticed = offer({ ...quietly.keep, staged: waits142 }, true413.file);
const afresh = offer(noticed.keep, true413.file);
const replayed = offer(noticed.keep, HISTORY[406].file);
const rewritten = thief.next({ after: 412, earlier: [...w.fingerprintsBefore(411), w.hexOf("another index 411"), HISTORY[412].fingerprint] });
const other410 = thief.next({ after: 409, serial: 410, issued: "2027-02-28" });
const farAhead = offer(at411, thief.next({ after: 411, serial: 480, earlier: Array.from({ length: 60 }, (_, n) => w.hexOf(`the sender's index ${420 + n}`)) }).file);
const true414 = later({ serial: 414, issued: "2027-03-04", known: new Map([[413, true413.fingerprint]]) });
const outOfOrder = offer(offer(farAhead.keep, true413.file).keep, true414.file, { today: "2027-03-04" });
const onward = offer(outOfOrder.keep, true414.file, { today: "2027-03-04" });
const FORKS = [
  ["A copy that kept index 411 gets the makers' index 412, which names the fingerprint of 411 as the copy has it", offer(at411, honest.file), [true, false]],
  ["A copy that kept index 411 gets an index 413 that names another fingerprint for 411", offer(at411, rewritten.file), [false, true]],
  ["A copy that kept index 412 gets another index 412", offer(at412, forOne.file), [false, true]],
  ["A copy that kept index 411 gets an index 412 that was made for it alone, by somebody who holds the daily key. It follows on 411 as the true one does", quietly, [true, false]],
  ["A day later that copy reaches the makers' host and gets index 413, which names the true 412. A package is waiting in the copy", noticed, [false, true]],
  ["At its next check the copy gets index 413 again", afresh, [true, false]],
  ["A copy that kept index 340 and was not used for ten weeks gets index 412, which names the 60 before it", offer({ ...at411, serial: 340, fingerprint: w.hexOf("index 340"), before: null, lastIndex: null }, honest.file), [true, false]],
  ["After row 5, the host sends index 406 again: true, and old", replayed, [false, false]],
  ["A copy that kept index 412 is sent an index 410 that is properly signed and is not the 410 that index 412 names", offer(at412, other410.file), [false, true]],
  ["A copy that kept index 411 gets an index 480 from somebody who holds the daily key. It names 420 to 479 and none of the numbers that the copy knows", farAhead, [true, false]],
  ["After that, the makers' index 413 reaches that copy. It was made on the same day as the index 480", offer(farAhead.keep, true413.file), [false, false]],
  ["A day later the makers' index 414 reaches it: a lower number than 480, and made on a later day", outOfOrder, [false, true]],
  ["At its next check the copy gets index 414 again", onward, [true, false]],
];
table(
  ["#", "What happens", "The index", "Noticed?", "What the copy lets go", "Why"],
  FORKS.map(([what, answer, [used, seen]], at) => {
    const now = tagOf(answer.index.why) === "VS3";
    const given = answer.given.copy;
    expect(answer.index.used === used, `section 8.2 row ${at + 1}: the index is ${answer.index.used ? "used" : "not used"}`);
    expect(now === seen, `section 8.2 row ${at + 1}: noticed is ${now}`);
    expect(now === (answer.keep.evidence.length === given.evidence.length + 1) && (!now || (answer.keep.twoAnswers !== null && answer.keep.fingerprint === null && (answer.keep.serial === given.serial) === !/made on a later day/.test(answer.index.why) && answer.letGo.length === 1)), `section 8.2 row ${at + 1}: what is kept does not fit what was noticed`);
    expect(used || now || sameKept(answer.keep, given), `section 8.2 row ${at + 1}: an index that is refused and not noticed changed what is kept`);
    vector("8.2", at + 1, what, answer);
    return [at + 1, what, answer.index.used ? "used" : "not used", now ? "yes: the line of section 13 is shown, and both answers are kept" : "no", answer.letGo.length ? answer.letGo.join("; ") : "nothing", upper(answer.index.why)];
  }),
);
expect(noticed.keep.twoAnswers?.serial === 412 && noticed.keep.twoAnswers.kept === forOne.fingerprint && noticed.keep.twoAnswers.seen === HISTORY[412].fingerprint && noticed.keep.twoAnswers.day === TODAY, "two answers: the note does not say which number, which two fingerprints and which day");
expect(noticed.keep.evidence.length === 1 && noticed.keep.evidence[0].first.equals(forOne.file) && noticed.keep.evidence[0].second.equals(true413.file) && noticed.keep.evidence[0].serial === 412, "two answers: the two files are not both kept, whole");
expect(noticed.keep.staged !== null && noticed.keep.serial === 412 && noticed.keep.fingerprint === null && noticed.keep.lastIndex === null && noticed.keep.before === null && noticed.keep.dailyKey === KEY["daily-1"].open, "two answers: the copy lets go of the package or the number, or keeps the fingerprint");
expect(sameKept(noticed.keep, noticed.given.copy, ["twoAnswers", "evidence", "fingerprint", "before", "lastIndex"]), "two answers: something else that is kept has changed");
expect(noticed.keep.evidence[0].kept === forOne.fingerprint && noticed.keep.evidence[0].seen === HISTORY[412].fingerprint && noticed.keep.evidence[0].day === TODAY, "two answers: the evidence does not say which two fingerprints and which day");
// Numbers and days go up together (VS1, VS3): a lower number that says it was made on a later day
// than the index that is kept is another answer, and the copy goes on from it.
expect(tagOf(outOfOrder.index.why) === "VS3" && outOfOrder.keep.serial === 414 && outOfOrder.keep.indexMade === "2027-03-04" && outOfOrder.keep.fingerprint === null && outOfOrder.keep.before === null && outOfOrder.keep.lastIndex === null && outOfOrder.keep.dailyKey === KEY["daily-1"].open, `a lower number made on a later day: ${outOfOrder.index.why}`);
expect(outOfOrder.keep.twoAnswers.serial === 480 && outOfOrder.keep.twoAnswers.kept === farAhead.index.fingerprint && outOfOrder.keep.twoAnswers.seen === true414.fingerprint && outOfOrder.keep.twoAnswers.day === "2027-03-04" && outOfOrder.keep.evidence.length === 1 && outOfOrder.keep.evidence[0].first.equals(farAhead.given.file) && outOfOrder.keep.evidence[0].second.equals(true414.file) && outOfOrder.keep.evidence[0].serial === 480, "a lower number made on a later day: the note or the evidence does not say which two indexes");
expect(sameKept(outOfOrder.keep, farAhead.keep, ["twoAnswers", "evidence", "serial", "indexMade", "fingerprint", "before", "lastIndex"]), "a lower number made on a later day: something else that is kept has changed");
expect(onward.index.used && onward.keep.serial === 414 && onward.keep.fingerprint === true414.fingerprint && onward.keep.twoAnswers !== null, "after a lower number made on a later day, the makers' next index is not used");
for (const [issued, two] of [["2027-03-01", false], ["2027-03-03", false], ["2027-03-04", true], ["2027-03-05", true], ["2027-03-06", false]]) {
  const answer = offer(farAhead.keep, later({ serial: 419, issued }).file, { today: "2027-03-04" });
  expect(tagOf(answer.index.why) === (two ? "VS3" : "VC6") && (answer.keep.serial === 419) === two && (answer.keep.twoAnswers !== null) === two, `a lower number made on ${issued}, to a copy whose index was made on 2027-03-03: ${answer.index.why}`);
}
{
  // The same for the highest number there is (threat VT10), and for a copy that has let go of its fingerprint.
  const high = offer(pushed.keep, later({ serial: 414, issued: "2027-03-04" }).file, { today: "2027-03-04" });
  expect(tagOf(high.index.why) === "VS3" && high.keep.serial === 414 && offer(high.keep, later({ serial: 415, issued: "2027-03-05" }).file, { today: "2027-03-05" }).index.used, `the highest number, and a later index of the makers: ${high.index.why}`);
  const twice = offer(noticed.keep, later({ serial: 409, issued: "2027-03-04" }).file, { today: "2027-03-04" });
  expect(tagOf(twice.index.why) === "VS3" && twice.keep.serial === 409 && twice.keep.twoAnswers.kept === null && twice.keep.evidence.length === 2 && twice.keep.evidence[1].first === null, `a lower number made on a later day, to a copy that keeps a number and no fingerprint: ${twice.index.why}`);
}
expect(afresh.keep.twoAnswers !== null && afresh.keep.evidence.length === 1 && afresh.keep.staged !== null && afresh.keep.serial === 413 && afresh.keep.fingerprint === true413.fingerprint, "the note about two answers goes away by itself, or the next index is not kept");
expect(m.removeNote(afresh.keep).twoAnswers === null && m.removeNote(afresh.keep).evidence.length === 0 && sameKept(m.removeNote(afresh.keep), afresh.keep, ["twoAnswers", "evidence"]), "removing the note does not remove it, or removes more");
{
  // Two answers are noticed before the days are looked at (VC6, VS3 and then VC7): another index 412
  // whose last day has passed is evidence all the same.
  const stale = offer(at412, thief.next({ after: 411, serial: 412, issued: "2027-02-10" }).file);
  expect(tagOf(stale.index.why) === "VS3" && stale.keep.evidence.length === 1, `another index 412 that is past its last day: ${stale.index.why}`);
  // Where two indexes disagree about more than one number, the note names the highest of them.
  const two = [...w.fingerprintsBefore(413)];
  two[two.length - 4] = w.hexOf("another index 409");
  two[two.length - 2] = w.hexOf("another index 411");
  const both = offer(at411, thief.next({ after: 412, earlier: two }).file);
  expect(both.keep.twoAnswers?.serial === 411 && both.keep.twoAnswers.seen === w.hexOf("another index 411") && both.keep.evidence[0].serial === 411, `two false fingerprints: the note names number ${both.keep.twoAnswers?.serial}`);
  // Removing the note removes the note and the answers, and nothing else that is kept.
  const marked = { ...afresh.keep, unusable: ["u"], heldBack: [{ sha256: "h", until: "2027-03-20" }], fetchedLists: { sha256: "l", date: TODAY, daily: KEY["daily-1"].open } };
  expect(sameKept(m.removeNote(marked), marked, ["twoAnswers", "evidence"]) && m.removeNote(marked).unusable.length === 1 && m.removeNote(marked).heldBack.length === 1, "removing the note removes more than the note and the answers");
  // Every kept index, and a false fingerprint at every place of the list (VS2, VS3): it is noticed
  // exactly when the false place is a number of which the copy's own index gives a fingerprint.
  let tried = 0;
  for (let kept = w.FIRST; kept <= 411; kept += 1) {
    const copy = copyAt(kept);
    for (let wrong = 413 - 60; wrong <= 412; wrong += 1) {
      const earlier = [...w.fingerprintsBefore(413)];
      earlier[earlier.length - (413 - wrong)] = w.hexOf(`another index ${wrong}`);
      const answer = offer(copy, thief.next({ after: 412, earlier }).file);
      const seen = wrong <= kept;
      tried += 1;
      expect((tagOf(answer.index.why) === "VS3") === seen, `two answers: a copy with ${kept} and a false ${wrong}: ${answer.index.why}`);
      expect(answer.index.used === !seen, `two answers: a copy with ${kept} and a false ${wrong} is ${answer.index.used ? "used" : "not used"}`);
      expect(!seen || (answer.keep.twoAnswers.serial === wrong && answer.keep.twoAnswers.seen === w.hexOf(`another index ${wrong}`) && answer.keep.twoAnswers.kept === w.earlierOf(wrong) && answer.keep.serial === kept), `two answers: a copy with ${kept} and a false ${wrong}: the note names another number or fingerprint`);
    }
  }
  expect(tried === 7 * 60, `the sweep of false fingerprints tried ${tried} cases`);
  globalThis.forksTried = tried;
  // An older index, properly signed, that is not the one the copy's index names: each of the
  // seven numbers, to each copy that kept a later one. The true older index is refused without a word.
  for (let kept = w.FIRST + 1; kept <= w.LAST; kept += 1) {
    for (let sent = w.FIRST; sent < kept; sent += 1) {
      const other = offer(copyAt(kept), thief.next({ after: sent - 1, serial: sent, issued: HISTORY[sent].issued }).file);
      expect(tagOf(other.index.why) === "VS3" && other.keep.twoAnswers.serial === sent && other.keep.serial === kept, `two answers: a copy with ${kept} is sent another ${sent}: ${other.index.why}`);
      const same = offer(copyAt(kept), HISTORY[sent].file);
      expect(tagOf(same.index.why) === "VC6" && same.keep.twoAnswers === null, `two answers: a copy with ${kept} is sent the true ${sent}: ${same.index.why}`);
    }
  }
  // After two answers were found, no index below the kept number is used, whichever it is.
  for (let sent = w.FIRST; sent <= w.LAST; sent += 1) {
    const answer = offer(noticed.keep, HISTORY[sent].file);
    expect(answer.index.used === sent >= 412, `after two answers, index ${sent} is ${answer.index.used ? "used" : "not used"}`);
  }
  // Eight are kept, and no more; the newest are the ones that stay.
  let copy = at411;
  for (let round = 0; round < 10; round += 1) {
    copy = { ...offer(copy, rewritten.file, { today: m.addDays(TODAY, round) }).keep, fingerprint: at411.fingerprint, before: at411.before, lastIndex: at411.lastIndex };
  }
  expect(copy.evidence.length === 8 && copy.evidence[0].day === TODAY && copy.evidence[1].day === m.addDays(TODAY, 3) && copy.evidence[7].day === m.addDays(TODAY, 9), "of ten pairs of answers, the first and the newest seven are not the ones that are kept");
}

section("Section 8.3: what a monitor finds");
const LOG = new Map(HISTORY.slice(w.FIRST).map((one) => [one.serial, one.fingerprint]));
const secondLine = changed(honest.file, (p) => p[2].signatures.push(["other", m.sign(KEY["root-d"], "daily", p[2].bytes)]));
const MONITOR = [
  ["The index of section 6.2", honest.file, "the same as the log"],
  ["The index of section 6.2 with a second signature line under its daily statement, made with a key that is no key of the makers", secondLine, "the same as the log"],
  ["The other index 412 of row 3 above", forOne.file, "another index than the one the log holds under this number"],
  ["The index 413 of row 2 above, which names another 411", rewritten.file, "it names another index number 411 than the log holds"],
  ["The makers' index 413, before it has reached the log", true413.file, "not in the log"],
  ["An index 413 of somebody who holds the daily key, which follows on the true 412", thief.next({ after: 412 }).file, "not in the log"],
  ["A page that says the host is being looked after", Buffer.from("<html><title>Back soon</title></html>\n", "utf8"), "it is not an index"],
];
table(
  ["The host answers the monitor with", "The monitor finds"],
  MONITOR.map(([what, file, found]) => {
    expect(m.againstLog(file, LOG) === found, `the monitor: ${what}: ${m.againstLog(file, LOG)}`);
    return [what, upper(m.againstLog(file, LOG))];
  }),
);
for (let wrong = w.FIRST; wrong <= w.LAST; wrong += 1) {
  // A false fingerprint for each number that the log holds, in the list of an index 413.
  const earlier = [...w.fingerprintsBefore(413)];
  earlier[earlier.length - (413 - wrong)] = w.hexOf(`another index ${wrong}`);
  const found = m.againstLog(thief.next({ after: 412, earlier }).file, LOG);
  expect(found === `it names another index number ${wrong} than the log holds`, `the monitor: a false ${wrong} in the list: ${found}`);
  // And another index under each number that the log holds.
  const other = m.againstLog(thief.next({ after: wrong - 1, serial: wrong, issued: HISTORY[wrong].issued }).file, LOG);
  expect(other === "another index than the one the log holds under this number", `the monitor: another index ${wrong}: ${other}`);
  expect(m.againstLog(HISTORY[wrong].file, LOG) === "the same as the log", `the monitor: the true index ${wrong}`);
}
expect(m.againstLog(w.index({ serial: 412, issued: "2027-03-02", releasePart: RELEASE[57], raw: (t) => t.replace('"serial": 412,', '"serial": 412,\n "serial": 412,') }).file, LOG) === "it is not an index", "the monitor takes a daily statement that is not in the one written form");
expect(m.againstLog(w.index({ serial: 412, issued: "2027-03-02", releasePart: RELEASE[57], change: (d) => { delete d.lists; return d; } }).file, LOG) === "it is not an index", "the monitor takes a daily statement that lacks its lists");
{
  // A log that reaches back as far as an index names: a false fingerprint at each of the 60 places is found.
  const whole = new Map(Array.from({ length: 60 }, (_, n) => [353 + n, w.earlierOf(353 + n)]));
  for (let wrong = 353; wrong <= 412; wrong += 1) {
    const earlier = [...w.fingerprintsBefore(413)];
    earlier[wrong - 353] = w.hexOf(`another index ${wrong}`);
    const found = m.againstLog(thief.next({ after: 412, earlier }).file, whole);
    expect(found === `it names another index number ${wrong} than the log holds`, `the monitor, with a log of 60 indexes: a false ${wrong}: ${found}`);
  }
  expect(m.againstLog(true413.file, whole) === "not in the log", "the monitor, with a log of 60 indexes, and the true index 413");
}

// ---- Section 9.2: packages, worked -------------------------------------------------------------------------------

section("Section 9.2: packages, worked");
const entry = w.entryFor("1.4.2", KIND);
const room = { writable: true, metered: false, asked: false, freeSpace: 10 * 1024 ** 3, brokeToday: false, today: TODAY };
const add = (name, kind = "file", size = 10) => (p) => {
  p.entries.push({ name, kind, size });
  if (kind === "file") p.info.files.push(name);
};
const drop = (name) => (p) => {
  p.entries = p.entries.filter((one) => one.name !== name);
  p.info.files = p.info.files.filter((one) => one !== name);
};
const PACKAGES = [
  ["The package that release statement 57 names", null, [true, null, null]],
  ["The same file, cut off after 40 MB", (p) => (p.length = 40000000), [false, "VP1", "arrival"]],
  ["A file of the right length with another SHA-256", (p) => (p.sha256 = w.hexOf("another file")), [false, "VP2", "arrival"]],
  ["The file that is named, and it cannot be unpacked", (p) => (p.readable = false), [false, "VP3", "computer"]],
  ["A file in it is named `../outside.dll`", add("../outside.dll"), [false, "VP3", "bytes"]],
  ["A file in it is named `licences/../../outside.dll`", add("licences/../../outside.dll"), [false, "VP3", "bytes"]],
  ["A file in it is named `/etc/outside`", add("/etc/outside"), [false, "VP3", "bytes"]],
  ["A file in it is named `C:/outside.dll`", add("C:/outside.dll"), [false, "VP3", "bytes"]],
  ["A file in it is named `licences\\outside.dll`, with a backslash", add("licences\\outside.dll"), [false, "VP3", "bytes"]],
  ["A file in it is named `nul.txt`, a name that Windows keeps for itself", add("nul.txt"), [false, "VP3", "bytes"]],
  ["It holds a link to another file", add("shortcut", "link", 0), [false, "VP3", "bytes"]],
  ["It holds `Readme.TXT` beside `README.txt`", add("Readme.TXT"), [false, "VP3", "bytes"]],
  ["Its files add up to more than the 187,654,321 bytes that the release statement names", add("filler.bin", "file", 40000000), [false, "VP3", "bytes"]],
  ["It holds 20,001 files and folders", (p) => { for (let at = p.entries.length; at < 20001; at += 1) add(`filler/${at}`, "file", 0)(p); }, [false, "VP3", "bytes"]],
  ["Its `package-info.json` says version 1.4.1", (p) => (p.info.version = "1.4.1"), [false, "VP4", "bytes"]],
  ["Its `package-info.json` says linux-x86_64", (p) => (p.info.kind = "linux-x86_64"), [false, "VP4", "bytes"]],
  ["It holds a file that its `package-info.json` does not list", (p) => p.entries.push({ name: "extra.dll", kind: "file", size: 10 }), [false, "VP4", "bytes"]],
  ["It lacks `LICENCES.html`", drop("LICENCES.html"), [false, "VP5", "bytes"]],
  ["It lacks the lists file", drop("lists/blocker-lists.gz"), [false, "VP5", "bytes"]],
  ["It lacks the program", drop("browser.exe"), [false, "VP5", "bytes"]],
  ["It holds a `fixed-settings.json`", add("fixed-settings.json"), [false, "VP5", "bytes"]],
  ["It holds a file in a folder `update`", add("update/waiting.json"), [false, "VP5", "bytes"]],
  ["The program in it does not start", (p) => (p.answers = null), [false, "VP6", "computer"]],
  ["The program in it starts and says 1.4.1", (p) => (p.answers = "1.4.1"), [false, "VP6", "computer"]],
  ["A file in it is named `LICENC~1.HTM`, as Windows shortens a long name", add("LICENC~1.HTM"), [false, "VP3", "bytes"]],
  ["It holds a file `licences/index.txt/more.txt`, under a name that is a file", add("licences/index.txt/more.txt"), [false, "VP3", "bytes"]],
];
const AGAIN = { null: "no: it waits", arrival: "yes, by the timing of own requests, and not by itself within 24 hours (VD4)", bytes: "no: it is the file the makers published, and its bytes are at fault", computer: "yes: by itself after 14 days, and at once when the person asks" };
table(
  ["#", "What arrives", "Used", "Fetched again later?", "Why"],
  PACKAGES.map(([what, change, [used, tag, fault]], at) => {
    const result = m.checkPackage(entry, w.goodPackage(entry, change), where());
    const kept = m.afterPackage(freeze({ ...at412 }), entry, result, KEY["release-1"].open, TODAY);
    const row = `section 9.2 row ${at + 1}`;
    expect(result.used === used, `${row}: ${result.used ? "used" : "not used"}`);
    expect(used || tagOf(result.why) === tag, `${row}: refused by ${tagOf(result.why)}, and the row expects ${tag}`);
    expect(result.fault === fault && result.asNamed === (fault !== "arrival"), `${row}: the fault is called ${result.fault}, and arrived as named is ${result.asNamed}`);
    expect((kept.staged !== null) === used && kept.unusable.includes(entry.sha256) === (fault === "bytes") && kept.heldBack.some((one) => one.sha256 === entry.sha256 && one.until === m.addDays(TODAY, 14)) === (fault === "computer") && kept.unusable.length + kept.heldBack.length === (fault === "bytes" || fault === "computer" ? 1 : 0), `${row}: what is kept afterwards is wrong`);
    expect(used ? kept.newerSince === null && kept.staged.version === "1.4.2" && kept.staged.sha256 === entry.sha256 && kept.staged.release === KEY["release-1"].open : kept.newerSince === at412.newerSince, `${row}: what is kept of the package that waits, or of the day since which a newer version is known, is wrong`);
    expect(sameKept(kept, at412, ["staged", "unusable", "heldBack", "newerSince"]), `${row}: something else that is kept has changed`);
    // When it is fetched again, day by day, by itself and when the person asks.
    for (let days = 0; days <= 20; days += 1) {
      const moment = { ...room, today: m.addDays(TODAY, days), brokeToday: fault === "arrival" && days === 0 };
      const alone = m.beforePackage(kept, entry, moment).fetched;
      const asked = m.beforePackage(kept, entry, { ...moment, asked: true }).fetched;
      expect(alone === (fault === "arrival" ? days >= 1 : fault === "computer" ? days >= 14 : false), `${row}: ${days} days later the package is ${alone ? "fetched" : "not fetched"} by itself`);
      expect(asked === (fault === "arrival" || fault === "computer"), `${row}: ${days} days later the package is ${asked ? "fetched" : "not fetched"} when the person asks`);
    }
    return [at + 1, what, result.used ? "yes" : "no", AGAIN[fault], upper(result.why)];
  }),
);
{
  // Names, put together from their pieces (VP3). A name is safe only if it stays inside the folder
  // and can be written on every system.
  const fronts = ["", "/", "//", "../", "./", "a/../", "a/./", "C:", "C:/", "\\", "a\\", "a//", " ", "a /", "a./", "con/", "NUL/", "aux.txt/", "com1/", "a:b/", "a*/", "a?/", 'a"/', "a</", "a>/", "a|/", "\u0001", "é", "a\n", "a~1/", "a$/", "a%/", "a;/", "a,/", "a=/", "a(/", "a[/", "a{/", "a'/", "a&/", "a#/", "a!/", "a^/", "a`/", "\u007f", "\u00a0", "a\t"];
  const tails = ["browser.exe", "lists/blocker-lists.gz", "licences/index.txt", "x"];
  let tried = 0;
  for (const front of fronts) {
    for (const tail of tails) {
      tried += 1;
      expect(m.safeName(front + tail) === (front === ""), `names: "${front}${tail}" counts as ${m.safeName(front + tail) ? "safe" : "unsafe"}`);
    }
  }
  const bad = ["", ".", "..", "a/", "a.", "a ", "lpt9", "lpt0", "com9", "prn.log", "a/..", "a/con", "a/Aux.tar.gz/b", "x".repeat(241), `${"x/".repeat(120)}x`, "LICENC~1.HTM", "conin$", "a/ b", 7, null];
  for (const tail of bad) {
    tried += 1;
    expect(!m.safeName(tail), `names: "${String(tail).slice(0, 20)}" counts as safe`);
  }
  const good = ["a", "a.b", "a-b_c.d", "console.txt", "com.txt", "com10", "lpt", "nulls/x", "a/b/c/d.e", "x".repeat(240), `${"x/".repeat(119)}xx`, "A b.txt", "..a", "a..b", "a+b@2x.png", "Z9"];
  for (const name of good) {
    tried += 1;
    expect(m.safeName(name), `names: "${name.slice(0, 20)}" counts as unsafe`);
  }
  expect(tried === fronts.length * tails.length + bad.length + good.length, "the sweep of names did not try every name");
  globalThis.namesTried = tried;
  // Every file that every package holds, lacking one at a time; and each thing it never holds, and
  // each name that is not safe, at the first place, in the middle and at the last place.
  for (const needed of [...m.ALWAYS_IN, m.PROGRAM[KIND]]) {
    const result = m.checkPackage(entry, w.goodPackage(entry, drop(needed)), where());
    expect(!result.used && tagOf(result.why) === "VP5" && result.why.includes(needed), `a package without ${needed} is used, or refused by ${tagOf(result.why)}`);
  }
  const put = (name, kind, place) => (p) => {
    const at = place === "first" ? 0 : place === "middle" ? 6 : p.entries.length;
    p.entries.splice(at, 0, { name, kind, size: 10 });
    if (kind === "file") p.info.files.splice(Math.min(at, p.info.files.length), 0, name);
  };
  for (const place of ["first", "middle", "last"]) {
    for (const never of ["fixed-settings.json", "Fixed-Settings.JSON", "update/x", "UPDATE/x", "Update/a/b", "update"]) {
      const result = m.checkPackage(entry, w.goodPackage(entry, put(never, never === "update" ? "folder" : "file", place)), where());
      expect(!result.used && tagOf(result.why) === "VP5", `a package with ${never} at the ${place} place is used, or refused by ${tagOf(result.why)}`);
    }
    for (const [what, change, tag] of [
      ["a name that leaves the folder", put("../outside.dll", "file", place), "VP3"],
      ["a link", put("shortcut", "link", place), "VP3"],
      ["a file without a size", (p) => { put("sizeless.bin", "file", place)(p); delete p.entries.find((one) => one.name === "sizeless.bin").size; }, "VP3"],
      ["a file with a size below nothing", (p) => { put("less.bin", "file", place)(p); p.entries.find((one) => one.name === "less.bin").size = -1; }, "VP3"],
      ["a second name that differs in capitals alone", put("Browser.EXE", "file", place), "VP3"],
      ["a file under a name that is a file", put("LICENSE/more.txt", "file", place), "VP3"],
      ["a file that the list does not name", (p) => { put("extra.dll", "file", place)(p); p.info.files = p.info.files.filter((name) => name !== "extra.dll"); }, "VP4"],
    ]) {
      const result = m.checkPackage(entry, w.goodPackage(entry, change), where());
      expect(!result.used && tagOf(result.why) === tag && result.fault === "bytes", `a package with ${what} at the ${place} place is used, or refused by ${tagOf(result.why)}`);
    }
  }
  // The list of files is the files, in each direction (VP4).
  const lists = [
    ["names a file that is not there, in the place of one that is", (p) => (p.info.files[3] = "ghost.txt")],
    ["names one file twice, in the place of another", (p) => (p.info.files[3] = p.info.files[2])],
    ["names a folder as well", (p) => p.info.files.push("licences")],
    ["is one name short", (p) => p.info.files.pop()],
    ["is no list", (p) => (p.info.files = "all of them")],
    ["is missing", (p) => delete p.info.files],
  ];
  for (const [what, change] of lists) {
    const result = m.checkPackage(entry, w.goodPackage(entry, change), where());
    expect(!result.used && tagOf(result.why) === "VP4", `a package whose list ${what} is used, or refused by ${tagOf(result.why)}`);
  }
  expect(tagOf(m.checkPackage(entry, w.goodPackage(entry, (p) => (p.info = null)), where()).why) === "VP4", "a package with no package-info.json is not refused by VP4");
  // The limits, at the very number (VP3).
  const sum = w.goodPackage(entry).entries.reduce((n, one) => n + one.size, 0);
  expect(m.checkPackage(entry, w.goodPackage(entry, add("filler.bin", "file", entry.unpacked - sum)), where()).used, "a package that unpacks to exactly the size named is not used");
  expect(tagOf(m.checkPackage(entry, w.goodPackage(entry, add("filler.bin", "file", entry.unpacked - sum + 1)), where()).why) === "VP3", "a package that unpacks to one byte more than is named is used");
  expect(tagOf(m.checkPackage(entry, w.goodPackage(entry, (p) => { add("big.bin", "file", 1e12)(p); delete p.entries.find((one) => one.name === "README.txt").size; }), where()).why) === "VP3", "a package with a file of a million megabytes is used");
  expect(m.checkPackage(entry, w.goodPackage(entry, (p) => { for (let at = p.entries.length; at < 20000; at += 1) add(`filler/${at}`, "file", 0)(p); }), where()).used, "a package with exactly 20,000 files and folders is not used");
  for (const length of [entry.length - 1, entry.length + 1, 0]) {
    const result = m.checkPackage(entry, w.goodPackage(entry, (p) => (p.length = length)), where());
    expect(!result.used && tagOf(result.why) === "VP1" && result.fault === "arrival", `a package of ${length} bytes is used`);
  }
  const linux = w.entryFor("1.4.2", "linux-x86_64");
  const forLinux = w.goodPackage(linux, (p) => { drop("browser.exe")(p); add("browser", "file", 150000000)(p); p.info.kind = "linux-x86_64"; });
  expect(m.checkPackage(linux, forLinux, where({ kind: "linux-x86_64" })).used, "a good package for Linux is not used");
  expect(!m.checkPackage(linux, forLinux, where()).used, "a package for Linux is used on Windows");
  expect(tagOf(m.checkPackage(linux, w.goodPackage(linux, (p) => (p.info.kind = "linux-x86_64")), where({ kind: "linux-x86_64" })).why) === "VP5", "a package for Linux that holds the program for Windows alone is used");
  // The length is looked at before the SHA-256 (VP1, then VP2); a folder that claims a size counts like a file.
  const bothWrong = m.checkPackage(entry, w.goodPackage(entry, (p) => { p.length = 5; p.sha256 = w.hexOf("another file"); }), where());
  expect(tagOf(bothWrong.why) === "VP1", `a package with another length and another SHA-256 is refused by ${tagOf(bothWrong.why)}`);
  expect(tagOf(m.checkPackage(entry, w.goodPackage(entry, add("deep", "folder", 1e12)), where()).why) === "VP3", "a folder that claims a million megabytes is not counted");
  // A package that passes after it was held back is held back no longer; one held back twice is held once.
  const once = m.afterPackage(at412, entry, { used: false, asNamed: true, fault: "computer", why: "" }, KEY["release-1"].open, TODAY);
  const twice = m.afterPackage(once, entry, { used: false, asNamed: true, fault: "computer", why: "" }, KEY["release-1"].open, m.addDays(TODAY, 3));
  expect(twice.heldBack.length === 1 && twice.heldBack[0].until === m.addDays(TODAY, 17), "a package that failed twice on this computer is held back twice, or not from the second day");
  const then = m.afterPackage(twice, entry, { used: true, asNamed: true, fault: null, why: "" }, KEY["release-1"].open, m.addDays(TODAY, 17));
  expect(then.heldBack.length === 0 && then.staged !== null, "a package that passes is still held back");
  const badTwice = m.afterPackage(m.afterPackage(at412, entry, { used: false, asNamed: true, fault: "bytes", why: "" }, "k", TODAY), entry, { used: false, asNamed: true, fault: "bytes", why: "" }, "k", TODAY);
  expect(badTwice.unusable.length === 1, "a package whose bytes are at fault is remembered twice");
}

// ---- Section 10.2: starts, worked ----------------------------------------------------------------------------------

section("Section 10.2: starts, worked");
const usual = { otherOpen: false, writable: true, stagedIntact: true };
const SHA = w.hexOf("package 1.4.2");
function run(steps, waits = "1.4.2") {
  let install = m.stage(m.newInstall("1.4.1"), waits, SHA);
  const did = [];
  for (const step of steps) {
    if (step === "up") {
      install = m.cameUp(install);
      did.push("it shows its first window");
    } else {
      const result = m.start(freeze(install), { ...usual, ...step });
      install = result.install;
      did.push(result.did);
    }
  }
  return { install, did };
}
const STARTS = [
  ["A package waits. The browser is started, and the new version shows its window", [{}, "up"], ["1.4.2", null, false]],
  ["Another window of this copy is open at the start; at a later start none is", [{ otherOpen: true }, "up", {}, "up"], ["1.4.2", null, false]],
  ["What waits is no longer what was checked", [{ stagedIntact: false }, "up"], ["1.4.1", null, false]],
  ["The new version does not come up at its first start, and does at its second", [{}, {}, "up"], ["1.4.2", null, false]],
  ["The new version comes up at neither start, and the browser is started a third time", [{}, {}, {}, "up"], ["1.4.1", null, true]],
  ["The power is cut straight after the new version was put in place, and the browser is started again", [{}, {}, "up"], ["1.4.2", null, false]],
  ["The folder can no longer be changed by this account when the browser is started", [{ writable: false }, "up"], ["1.4.1", null, false]],
  ["What waits is version 1.4.0: somebody has put 1.4.1 in place by hand since it was fetched", [{}, "up"], ["1.4.1", null, false], "1.4.0"],
  ["What waits is version 1.4.1, the version that is in place", [{}, "up"], ["1.4.1", null, false], "1.4.1"],
];
table(
  ["#", "What happens", "What each start does", "The version in the end", "Held back afterwards"],
  STARTS.map(([what, steps, [version, previous, held], waits = "1.4.2"], at) => {
    const { install, did } = run(steps, waits);
    expect(install.current === version && install.previous === previous, `section 10.2 row ${at + 1}: ends at ${install.current} with ${install.previous} beside it`);
    expect(install.heldBack.includes(SHA) === held && install.heldBack.length === (held ? 1 : 0), `section 10.2 row ${at + 1}: ${install.heldBack.length} packages are held back`);
    expect(install.staged === null || steps[0].writable === false, `section 10.2 row ${at + 1}: something still waits in the end`);
    expect(install.cameUp && install.starts === 0, `section 10.2 row ${at + 1}: the version in the end has not come up`);
    return [at + 1, what, did.map((one, n) => `${n + 1}. ${upper(one)}`).join(". "), install.current, install.heldBack.length ? "version 1.4.2, for 14 days" : "nothing"];
  }),
);
{
  // Every run of up to five events (VA1 to VA5): a start in each of eight states of the computer,
  // the first window, a newer package that comes to wait, and an older one.
  const events = [];
  for (const otherOpen of [false, true]) for (const writable of [false, true]) for (const stagedIntact of [false, true]) events.push({ otherOpen, writable, stagedIntact });
  events.push("up", "stage", "stage-old");
  // Written out a second time: is the first of two versions of the made-up history the higher?
  const higher = (a, b) => Number(a.split(".")[2]) > Number(b.split(".")[2]);
  let runs = 0;
  const walk = (install, running, depth) => {
    runs += 1;
    expect(install.current === "1.4.1" || install.current === "1.4.2" || install.current === "1.4.3", `starts: the version in place is ${install.current}`);
    expect(install.cameUp || install.previous !== null, "starts: a version that has not come up has none kept beside it");
    expect(install.cameUp || install.starts >= 1, "starts: a version that has not come up was never started");
    expect(!install.heldBack.includes(install.currentSha ?? "none"), "starts: the version in place is one that is held back");
    expect(install.previous === null || !install.cameUp, "starts: an old version is kept beside one that has come up");
    expect(install.previous === null || higher(install.current, install.previous), "starts: the version kept beside the one in place is not the older of the two");
    if (depth === 0) return;
    for (const event of events) {
      if (event === "up") {
        if (running) {
          const up = m.cameUp(freeze(install));
          expect(up.cameUp && up.starts === 0 && up.previous === null && up.current === install.current && JSON.stringify(up.staged) === JSON.stringify(install.staged), "starts: a first window changes more than that the version has come up");
          walk(up, running, depth - 1);
        }
      } else if (event === "stage" || event === "stage-old") {
        if (running && !install.cameUp) {
          let refused = false;
          try {
            m.stage(freeze(install), "1.4.3", w.hexOf("x"));
          } catch {
            refused = true;
          }
          expect(refused, "starts: a package came to wait beside a version that had not come up");
        }
        if (running && install.cameUp) {
          const version = event === "stage-old" ? "1.4.0" : install.current === "1.4.1" ? "1.4.2" : "1.4.3";
          const staged = m.stage(freeze(install), version, w.hexOf(`package ${version} after ${install.current}`));
          expect(staged.staged.version === version && staged.staged.sha256 === w.hexOf(`package ${version} after ${install.current}`) && staged.current === install.current, "starts: a package that comes to wait does not take the place of the one before it");
          if (!install.staged) walk(staged, running, depth - 1);
        }
      } else {
        const before = install;
        const result = m.start(freeze(install), event);
        const after = result.install;
        const free = !event.otherOpen && event.writable;
        expect(result.runs === after.current, "starts: another version runs than the one in place");
        if (after.current !== before.current) {
          const forward = before.staged && after.current === before.staged.version;
          const back = !before.cameUp && after.current === before.previous;
          expect(forward || back, `starts: the version changed from ${before.current} to ${after.current} in no way the rules know`);
          expect(free, "starts: the version changed while another window was open, or where the folder cannot be changed");
          expect(!forward || event.stagedIntact, "starts: a package that was no longer what was checked was put in place");
          expect(!forward || before.cameUp, "starts: a version was put in place over one that had not come up");
          expect(!forward || higher(after.current, before.current), "starts: a version was put in place that is not newer than the one before it");
          expect(!forward || (after.previous === before.current && after.currentSha === before.staged.sha256 && after.staged === null && !after.cameUp && after.starts === 1), "starts: after a version was put in place, what is kept is wrong");
          expect(!back || (before.starts >= 2 && after.heldBack.includes(before.currentSha) && after.heldBack.length === before.heldBack.length + 1), "starts: the browser went back too soon, or did not hold the package back");
          expect(!back || (after.said === "about_went_back" && after.cameUp && after.previous === null && after.starts === 0 && after.currentSha === null), "starts: the browser went back and did not say so, or what is kept is wrong");
        } else if (!before.cameUp && before.starts >= 2 && free) {
          expect(false, "starts: a version that did not come up in two starts is started a third time");
        } else if (!before.cameUp) {
          expect(after.starts === before.starts + 1 && !after.cameUp && after.previous === before.previous, "starts: a start of a version that has not come up is not counted");
        }
        expect(after.said === null || after.current !== before.current, "starts: the browser says that it went back and did not");
        expect(JSON.stringify(after.heldBack.slice(0, before.heldBack.length)) === JSON.stringify(before.heldBack), "starts: a package that was held back is forgotten");
        if (before.staged && before.cameUp && free) {
          const places = event.stagedIntact && higher(before.staged.version, before.current);
          expect(after.staged === null && (after.current === before.staged.version) === places, "starts: what waited and was damaged, or was not newer, is kept or put in place");
        }
        if (before.staged && before.cameUp && !free) expect(JSON.stringify(after.staged) === JSON.stringify(before.staged) && after.current === before.current, "starts: what waits is lost at a start that cannot put it in place");
        walk(after, true, depth - 1);
      }
    }
  };
  walk(m.stage(m.newInstall("1.4.1"), "1.4.2", SHA), false, 5);
  expect(runs > 20000, `the sweep of starts made only ${runs} runs`);
  globalThis.startRuns = runs;
  // A version that has not come up and has none beside it cannot go back; it is started again.
  const alone = m.start(freeze({ ...m.newInstall("1.4.1"), cameUp: false, starts: 5 }), usual);
  expect(alone.install.current === "1.4.1" && alone.runs === "1.4.1" && alone.install.heldBack.length === 0, "a version with none beside it goes back to nothing");
  // Where a package waits and both things stand in its way, the open window is the reason given.
  const reasons = [[{ otherOpen: true, writable: true }, "another window"], [{ otherOpen: true, writable: false }, "another window"], [{ otherOpen: false, writable: false }, "may not change the folder"]];
  for (const [state, reason] of reasons) {
    const did = m.start(m.stage(m.newInstall("1.4.1"), "1.4.2", SHA), { ...usual, ...state }).did;
    expect(did.includes(reason), `a start with ${JSON.stringify(state)} gives as its reason: ${did}`);
  }
  expect(m.start(m.newInstall("1.4.1"), usual).did.includes("nothing waits"), "a start with nothing waiting gives another reason");
}

// ---- Section 10.3: what an update replaces, and what it leaves ---------------------------------------------------

section("Section 10.3: what an update replaces, and what it leaves");
const oldFiles = w.goodFiles(["media-a.dll", "media-b.dll", "licences/media.txt"]);
const newFiles = w.goodFiles(["what-is-new.txt"]);
const others = ["fixed-settings.json", "update/state.json", "notes of my own.txt"];
const folder = [...oldFiles, ...others];
const after = m.folderAfter(folder, oldFiles, newFiles);
table(
  ["File in the folder", "Before", "After the update", "Why"],
  [...new Set([...folder, ...newFiles])].sort().map((name) => {
    const was = folder.includes(name);
    const is = after.includes(name);
    const old = oldFiles.includes(name);
    const fresh = newFiles.includes(name);
    const why = old && fresh ? "replaced by the new version's file of that name" : old ? "a file of the old version, which the new one does not have" : fresh ? "a file of the new version" : name === "fixed-settings.json" ? "left where it is: it is no file of a version (VA4)" : name.startsWith("update/") ? "the updater's own folder (VA2)" : "left where it is: it is no file of a version (VA4)";
    return [`\`${name}\``, was ? "there" : "not there", is ? (old && fresh ? "there, new" : "there") : "gone", upper(why)];
  }),
);
expect(others.every((name) => after.includes(name)), "an update removes a file that is no file of a version");
expect(!after.includes("media-a.dll") && !after.includes("media-b.dll") && !after.includes("licences/media.txt"), "a file of the old version that the new one does not have is still there");
expect(newFiles.every((name) => after.includes(name)) && after.length === newFiles.length + others.length, "the folder after the update is not the new version and what was left");
{
  // Every way of choosing which files the old version had, which the new has, and which are the
  // person's own, among five names.
  const names = ["a", "b", "c", "d", "fixed-settings.json"];
  let tried = 0;
  for (let code = 0; code < 3 ** 4; code += 1) {
    const oldList = [];
    const newList = [];
    const own = ["fixed-settings.json"];
    names.slice(0, 4).forEach((name, at) => {
      const which = Math.floor(code / 3 ** at) % 3;
      if (which === 0) oldList.push(name);
      if (which === 1) {
        oldList.push(name);
        newList.push(name);
      }
      if (which === 2) own.push(name);
    });
    newList.push("z");
    const got = m.folderAfter([...oldList, ...own], oldList, newList);
    tried += 1;
    expect(got.join() === [...new Set([...own, ...newList])].sort().join(), `the folder after an update: old ${oldList}, new ${newList}, own ${own} gives ${got}`);
  }
  expect(tried === 81, "the sweep of folders did not try 81 cases");
}

{
  // The old version's list is held to the rules for names before anything is removed by it (VA4):
  // a list that names the administrator's file, the updater's folder, a file outside the folder or
  // a person's own file by a name no package may hold removes none of them.
  const mine = ["fixed-settings.json", "Fixed-Settings.JSON", "update/state.json", "update", "../neighbour.txt", "/etc/hosts", "notes~1.txt", "C:/x"];
  const got = m.folderAfter([...mine, "a.dll", "b.dll"], [...mine, "a.dll"], ["c.dll"]);
  expect(mine.every((name) => got.includes(name)) && !got.includes("a.dll") && got.includes("b.dll") && got.includes("c.dll") && got.length === mine.length + 2, `an old list that names what no package holds removes it: ${got}`);
}

// ---- Section 11.2: which copy does what ----------------------------------------------------------------------------

section("Section 11.2: which copy does what");
const COPIES = [
  ["Installed for one account, in a folder that the account may change; the switch for updates is on", { writable: true, updatesOn: true }, false, [true, true, true, true]],
  ["Unpacked from the zip into a folder of the person's own; the switch is on", { writable: true, updatesOn: true }, false, [true, true, true, true]],
  ["Either of the two, with the switch off", { writable: true, updatesOn: false }, false, [false, false, false, true]],
  ["Either of the two, with the switch off, and the person presses \"Check now\"", { writable: true, updatesOn: false }, true, [true, true, true, true]],
  ["Installed for every account, in a folder that only an administrator may change; the switch is on", { writable: false, updatesOn: true }, false, [true, false, false, true]],
  ["Unpacked from the zip into a folder that the account may not change, or onto a medium that cannot be written; the switch is on", { writable: false, updatesOn: true }, false, [true, false, false, true]],
  ["A copy that someone else updates (rule UO8 of own requests)", { packaged: true, writable: false, updatesOn: false }, false, [false, false, false, false]],
  ["A copy whose `fixed-settings.json` fixes updates to off (rule EA5 of settings)", { fixedOff: true, writable: true, updatesOn: false }, false, [false, false, false, false]],
];
const SIBLING = { packaged_note: "Updates for this copy come from where you installed it.", fixed_off_note: "This copy does not check for updates.", updates_off: "Automatic checks are off. This browser learns of security fixes only when you press \"Check now\".", about_waiting: "Version {version} has been downloaded. It is installed when you next start the browser.", about_failed: "Updates could not be checked since {date}." };
const words = (name) => m.stringOf(name) ?? SIBLING[name];
table(
  ["#", "The copy", "Reads what the index says about versions", "Fetches the package", "Puts it in place at the next start", "\"Check now\"", "About says, once a newer version is known"],
  COPIES.map(([what, copy, asked, [reads, fetches, installs, checkNow]], at) => {
    const does = m.copyDoes({ packaged: false, fixedOff: false, ...copy }, asked);
    expect(does.reads === reads && does.fetches === fetches && does.installs === installs && does.checkNow === checkNow, `section 11.2 row ${at + 1} does something else`);
    const yes = (value) => (value ? "yes" : "no");
    return [at + 1, what, yes(does.reads), yes(does.fetches), yes(does.installs), does.checkNow ? "there" : "not there", `"${words(does.says)}"`];
  }),
);
for (let bits = 0; bits < 32; bits += 1) {
  const copy = { packaged: !!(bits & 1), fixedOff: !!(bits & 2), writable: !!(bits & 4), updatesOn: !!(bits & 8) };
  const asked = !!(bits & 16);
  const does = m.copyDoes(copy, asked);
  const managed = copy.packaged || copy.fixedOff;
  // Written out a second time.
  expect(does.reads === (!managed && (copy.updatesOn || asked)), `copies ${bits}: reads`);
  expect(does.fetches === (does.reads && copy.writable) && does.installs === does.fetches, `copies ${bits}: fetches or installs`);
  expect(does.checkNow === !managed, `copies ${bits}: "Check now"`);
  expect(words(does.says) !== undefined && words(does.says) !== null, `copies ${bits}: says nothing`);
  expect(does.says === (copy.packaged ? "packaged_note" : copy.fixedOff ? "fixed_off_note" : !copy.updatesOn && !asked ? "updates_off" : !copy.writable ? "about_cannot_install" : "about_waiting"), `copies ${bits}: says ${does.says}`);
}

// ---- Section 12.2: before a package is fetched ------------------------------------------------------------------------

section("Section 12.2: before a package is fetched");
const urgent = { ...entry, urgent: true };
const held = { ...at412, heldBack: [{ sha256: entry.sha256, until: m.addDays(TODAY, 14) }] };
const long = { ...at412, newerSince: m.addDays(TODAY, -14) };
const BEFORE = [
  ["A newer version is named, and nothing holds it back", at412, entry, {}, [true, null]],
  ["The system says that the connection is paid for by volume", at412, entry, { metered: true }, [false, "about_metered"]],
  ["The same, and the version is marked as urgent", at412, urgent, { metered: true }, [false, "about_metered_urgent"]],
  ["The same, and the person presses \"Download now\"", at412, urgent, { metered: true, asked: true }, [true, null]],
  ["The account may not change the folder the browser is in", at412, entry, { writable: false }, [false, "about_cannot_install"]],
  ["The same, on a connection that is paid for by volume", at412, entry, { writable: false, metered: true }, [false, "about_cannot_install"]],
  ["The computer has 200 MB of room left", at412, entry, { freeSpace: 200 * 1024 ** 2 }, [false, "about_no_space"]],
  ["A download of a package broke off three hours ago", at412, entry, { brokeToday: true }, [false, null]],
  ["The same, and the person presses \"Check now\"", at412, entry, { brokeToday: true, asked: true }, [true, null]],
  ["This package arrived once as named, and its bytes are at fault", { ...at412, unusable: [entry.sha256] }, entry, {}, [false, "about_not_usable"]],
  ["The same, and the person presses \"Check now\"", { ...at412, unusable: [entry.sha256] }, entry, { asked: true }, [false, "about_not_usable"]],
  ["This package has been fetched and checked, and waits", { ...at412, staged: { version: "1.4.2", sha256: entry.sha256, release: KEY["release-1"].open } }, entry, {}, [false, "about_waiting"]],
  ["This package arrived as named today, and its program did not start on this computer", held, entry, {}, [false, "about_held_back"]],
  ["The same, and the person presses \"Download now\"", held, entry, { asked: true }, [true, null]],
  ["The same, fourteen days later: it is fetched again, and the line says since when it has not arrived", held, entry, { today: m.addDays(TODAY, 14) }, [true, "about_not_downloaded"]],
  ["The version has been known for fourteen days, and a download broke off three hours ago", long, entry, { brokeToday: true }, [false, "about_not_downloaded"]],
  ["The same, and the next download is about to begin", long, entry, {}, [true, "about_not_downloaded"]],
  ["An urgent version has been known for two days, and a download broke off three hours ago", { ...at412, newerSince: m.addDays(TODAY, -2) }, urgent, { brokeToday: true }, [false, "about_not_downloaded_urgent"]],
];
const filled = (name, named, copy) => words(name).replace(/\{version\}/g, named.version).replace("{size}", `${Math.round(named.length / 1e6)} MB`).replace("{date}", day(name === "about_held_back" ? copy.heldBack[0].until : copy.newerSince ?? TODAY));
table(
  ["#", "The moment", "Fetched?", "About says", "Why"],
  BEFORE.map(([what, copy, named, more, [fetched, says]], at) => {
    const result = m.beforePackage(freeze({ ...copy }), named, { ...room, ...more });
    expect(result.fetched === fetched && result.says === says, `section 12.2 row ${at + 1}: fetched ${result.fetched}, says ${result.says}`);
    const line = result.says ? `"${filled(result.says, named, copy)}"` : "nothing new";
    expect(!/\{[a-z]+\}/.test(line), `section 12.2 row ${at + 1}: a gap in the line is not filled: ${line}`);
    return [at + 1, what, result.fetched ? "yes" : "no", line, upper(result.why)];
  }),
);
for (let bits = 0; bits < 2048; bits += 1) {
  const flag = (n) => !!(bits & (1 << n));
  const named = flag(7) ? urgent : entry;
  const since = flag(9) ? m.addDays(TODAY, flag(10) ? -14 : -2) : flag(10) ? m.addDays(TODAY, -13) : m.addDays(TODAY, -1);
  const copy = { ...at412, unusable: flag(5) ? [named.sha256] : [], staged: flag(6) ? { version: "1.4.2", sha256: named.sha256, release: "k" } : null, heldBack: flag(8) ? [{ sha256: named.sha256, until: m.addDays(TODAY, 1) }] : [{ sha256: named.sha256, until: TODAY }, { sha256: w.hexOf("another package"), until: m.addDays(TODAY, 9) }], newerSince: since };
  const moment = { writable: flag(0), metered: flag(1), asked: flag(2), freeSpace: flag(3) ? 10 * 1024 ** 3 : named.length + named.unpacked + m.SPACE_MARGIN - 1, brokeToday: flag(4), today: TODAY };
  const result = m.beforePackage(copy, named, moment);
  // Written out a second time: a package is fetched only where every one of these holds, and the
  // line is the one for the first thing in this order that stands in its way.
  const should = moment.writable && !flag(5) && !flag(6) && (!flag(8) || moment.asked) && flag(3) && (moment.asked || (!moment.metered && !moment.brokeToday));
  const waited = m.daysBetween(since, TODAY);
  const late = waited >= (named.urgent ? 2 : 14) ? (named.urgent ? "about_not_downloaded_urgent" : "about_not_downloaded") : null;
  const says = !moment.writable ? "about_cannot_install" : flag(5) ? "about_not_usable" : flag(6) ? "about_waiting" : flag(8) && !moment.asked ? "about_held_back" : !flag(3) ? "about_no_space" : moment.metered && !moment.asked ? (named.urgent ? "about_metered_urgent" : "about_metered") : late;
  expect(result.fetched === should, `before a package ${bits}: fetched ${result.fetched}`);
  expect(result.says === says, `before a package ${bits}: says ${result.says}, and ${says} is expected`);
  expect(result.says === null || words(result.says), `before a package ${bits}: no words for ${result.says}`);
  expect(typeof result.why === "string" && result.why.length > 10, `before a package ${bits}: no reason is given`);
}
expect(m.beforePackage(at412, entry, { ...room, freeSpace: entry.length + entry.unpacked + m.SPACE_MARGIN }).fetched, "a package is not fetched where there is exactly room");
expect(!m.beforePackage(at412, entry, { ...room, freeSpace: entry.length + entry.unpacked + m.SPACE_MARGIN - 1 }).fetched, "a package is fetched where one byte of room is lacking");
expect(m.SPACE_MARGIN === 64 * 1024 * 1024 && m.PACKAGE_MAX === 512 * 1024 * 1024 && m.UNPACKED_MAX === 2 * 1024 * 1024 * 1024, "a size of the rules is not the one the document states");
// Another package than the one that waits, or than the one that is remembered, is fetched.
expect(m.beforePackage({ ...at412, staged: { version: "1.4.2", sha256: w.hexOf("the one before"), release: "k" }, unusable: [w.hexOf("a bad one")] }, entry, room).fetched, "a package is not fetched because another one waits or is remembered");

// ---- Section 12.3: a version that does not arrive, and checks that stop working ----------------------------------------

section("Section 12.3: a version that does not arrive");
// One check a day, for `days` days from today. `indexOf` gives the day's answer, and `fetch` says
// what becomes of a package that is fetched. Gives the first day on which each line is shown.
function watch(indexOf, { arrives = false, days = 80, kind = KIND, from = at412 } = {}) {
  let copy = from;
  const known = new Map();
  const first = {};
  for (let at = 0; at <= days; at += 1) {
    const today = m.addDays(TODAY, at);
    const file = indexOf(today, at, known);
    const answer = offer(copy, file, { today, kind });
    copy = answer.keep;
    let line = m.checksLine(copy, where({ today }));
    // The line about a version is made from what is kept, also on a day whose answer cannot be used.
    if (copy.named) {
      const before = m.beforePackage(copy, copy.named, { ...room, today });
      if (answer.browser.state === "newer" && before.fetched && arrives) copy = m.afterPackage(copy, answer.browser.entry, { used: true, asNamed: true, fault: null, why: "" }, answer.browser.releaseKey, today);
      line = line ?? (copy.staged ? "about_waiting" : before.says);
    }
    if (line && !(line in first)) first[line] = today;
  }
  return first;
}
const eachDay = (releasePart) => (today, at, known) => {
  const made = later({ serial: 413 + at, issued: today, releasePart, known });
  known.set(413 + at, made.fingerprint);
  return made.file;
};
const urgent57 = m.part("release", w.releaseStatement(57, "2027-03-02", "1.4.2", { change: (b) => (b[KIND].urgent = true) }), [KEY["release-1"]]);
const renewed = (today, at, known) => eachDay(m.part("release", w.releaseStatement(57 + Math.floor(at / 30), m.addDays("2027-03-02", 30 * Math.floor(at / 30)), "1.4.2"), [KEY["release-1"]]))(today, at, known);
const WATCHED = [
  ["The makers' index every day, and the package arrives", watch(renewed, { arrives: true }), { about_waiting: TODAY }],
  ["The makers' index every day, and every download of the package breaks off or is another file", watch(renewed), { about_not_downloaded: "2027-03-17" }],
  ["The same, and the version is marked as urgent", watch(eachDay(urgent57), { days: 40 }), { about_not_downloaded_urgent: "2027-03-05" }],
  ["The same index 412 every day, and no package", watch(() => honest.file), { about_failed: "2027-03-30", about_not_downloaded: "2027-03-17" }],
  ["A new index every day from somebody who holds the daily key, with release statement 57 never renewed", watch(eachDay(RELEASE[57])), { about_failed: "2027-04-30", about_not_downloaded: "2027-03-17" }],
  ["No answer at all", watch(() => Buffer.alloc(0)), { about_failed: "2027-03-17" }],
  ["To a new profile, which has used no release statement yet: the makers' index every day, with another signature line under its release statement", watch(eachDay(m.part("release", RELEASE[57].bytes, [w.OWN["release-1"]])), { from: m.newCopy(KEYS[1].bytes) }), { about_failed: "2027-03-17" }],
];
table(
  ["#", "What the host does, from 3 March 2027", "The first day on which About says so", "With the line"],
  WATCHED.map(([what, first, expected], at) => {
    expect(JSON.stringify(Object.entries(first).sort()) === JSON.stringify(Object.entries(expected).sort()), `section 12.3: ${what}: ${JSON.stringify(first)}`);
    const lines = Object.entries(first).sort(([, a], [, b]) => (a < b ? -1 : 1));
    return [at + 1, what, lines.map(([, date]) => day(date)).join("; then "), lines.map(([name]) => `\`${name}\``).join("; then ")];
  }),
);
{
  // The line of rule UV4 by the day: 13 days after the last release statement that could be used
  // nothing is said, and on the 14th it is. A copy that does not read versions is told nothing by it.
  for (let days = 0; days <= 30; days += 1) {
    const today = m.addDays(at412.releaseDay, days);
    expect((m.checksLine(at412, where({ today })) === "about_failed") === days >= 14, `the line that updates could not be checked, ${days} days after the last release statement`);
    expect(m.checksLine(at412, where({ today, readsVersions: false })) === null, "a copy that does not read versions says that updates could not be checked");
  }
  expect(m.checksLine(m.newCopy(KEYS[1].bytes), where()) === null, "a copy that has never used a release statement says, by this rule, that updates could not be checked");
  // The day since which a newer version is known: it is kept while the version does not arrive,
  // also when the makers name a still newer one, and let go of when nothing newer is named.
  const first = offer(at411, honest.file);
  const second = offer(first.keep, later({ serial: 420, issued: "2027-03-10", releasePart: m.part("release", w.releaseStatement(58, "2027-03-10", "1.4.3"), [KEY["release-1"]]) }).file, { today: "2027-03-10" });
  const none = offer(second.keep, later({ serial: 421, issued: "2027-03-11", releasePart: m.part("release", w.releaseStatement(59, "2027-03-11", "1.4.1"), [KEY["release-1"]]), known: new Map([[420, second.keep.fingerprint]]) }).file, { today: "2027-03-11" });
  expect(first.keep.newerSince === TODAY && second.keep.newerSince === TODAY && second.browser.entry.version === "1.4.3" && none.browser.state === "none newer" && none.keep.newerSince === null, "the day since which a newer version is known is not kept as the rule says");
  expect(first.keep.named.version === "1.4.2" && second.keep.named.version === "1.4.3" && JSON.stringify(second.keep.named) === JSON.stringify(second.browser.entry) && none.keep.named === null, "the newer version that is known is not kept as the last release statement names it");
  // What waits is what the newest release statement names (VA1): a still newer version, or a
  // release that was taken back, lets go of the package that waits.
  const waiting = { ...first.keep, staged: waits142, newerSince: null };
  const same = offer(waiting, honest.file);
  const newer = offer(waiting, later({ serial: 420, issued: "2027-03-10", releasePart: m.part("release", w.releaseStatement(58, "2027-03-10", "1.4.3"), [KEY["release-1"]]) }).file, { today: "2027-03-10" });
  const takenBack = offer(waiting, later({ serial: 420, issued: "2027-03-10", releasePart: m.part("release", w.releaseStatement(58, "2027-03-10", "1.4.1"), [KEY["release-1"]]) }).file, { today: "2027-03-10" });
  const otherKind = offer(waiting, later({ serial: 420, issued: "2027-03-10", releasePart: m.part("release", w.releaseStatement(58, "2027-03-10", "1.4.3", { change: (b) => delete b[KIND] }), [KEY["release-1"]]) }).file, { today: "2027-03-10" });
  const notUsable = offer(waiting, later({ serial: 420, issued: "2027-03-10", releasePart: m.part("release", w.releaseStatement(58, "2027-03-10", "1.4.3"), [KEY["daily-1"]]) }).file, { today: "2027-03-10" });
  expect(same.keep.staged !== null && same.keep.newerSince === null && same.letGo.length === 0, "a package that the release statement still names is let go of");
  expect(newer.keep.staged !== null && newer.keep.staged.version === "1.4.2" && newer.keep.named.version === "1.4.3" && newer.keep.newerSince === "2027-03-10" && newer.letGo.length === 0, "a package that waits is let go of when a still newer version is named, before that one has arrived");
  const replaced = m.afterPackage(newer.keep, newer.browser.entry, { used: true, asNamed: true, fault: null, why: "" }, newer.browser.releaseKey, "2027-03-11");
  expect(replaced.staged.version === "1.4.3" && replaced.newerSince === null && m.beforePackage(newer.keep, newer.browser.entry, { ...room, today: "2027-03-10" }).fetched, "a still newer package is not fetched, or does not take the place of the one that waited");
  const builtAgain = offer(waiting, later({ serial: 420, issued: "2027-03-10", releasePart: m.part("release", w.releaseStatement(58, "2027-03-10", "1.4.2", { change: (b) => (b[KIND].sha256 = w.hexOf("1.4.2, built again")) }), [KEY["release-1"]]) }).file, { today: "2027-03-10" });
  expect(builtAgain.keep.staged === null && builtAgain.keep.newerSince === "2027-03-10" && builtAgain.letGo.length === 1, "a package waits although the release statement names another file for its version");
  const lower = offer({ ...first.keep, staged: { version: "1.4.3", sha256: w.hexOf("package 1.4.3"), release: KEY["release-1"].open }, newerSince: null }, honest.file);
  expect(lower.browser.state === "newer" && lower.keep.staged === null && lower.keep.newerSince === TODAY && lower.letGo.length === 1, "a package waits although the release statement names an older version than it");
  expect(takenBack.keep.staged === null && takenBack.keep.newerSince === null && takenBack.letGo.length === 1 && takenBack.browser.state === "none newer", "a package waits although its release was taken back");
  expect(otherKind.keep.staged === null && otherKind.letGo.length === 1, "a package waits although no package is named for this kind of computer");
  expect(notUsable.keep.staged !== null && notUsable.letGo.length === 0, "a release statement that is not usable lets go of the package that waits");
  expect(offer(waiting, honest.file, { readsVersions: false }).keep.staged !== null, "a copy that does not read versions lets go of the package that waits");
  const stopped = offer(first.keep, honest.file, { readsVersions: false });
  expect(first.keep.named !== null && stopped.keep.named === null && stopped.keep.newerSince === null && stopped.browser.state === "not read", "a copy that stops reading versions goes on saying that a newer one is known");
}

// ---- Section 13.1: the words ----------------------------------------------------------------------------------------------

section("Section 13: the words");
table(["Name", "Text", "Where"], m.STRINGS.map(([name, text, place]) => [`\`${name}\``, text, place]));
{
  const KNOWN = ["{version}", "{previous}", "{size}", "{serial}", "{fingerprint}", "{date}"];
  for (const [name, text] of m.STRINGS) {
    for (const hole of text.match(/\{[a-z]+\}/g) ?? []) expect(KNOWN.includes(hole), `the string ${name} has a gap that nothing fills: ${hole}`);
    expect(!/recommend|please|sorry|!|donat/i.test(text), `the string ${name} urges, begs or mentions donations`);
    expect(!/\b(Preck|Sisu|Servo|Firefox|Chrome)\b/.test(text), `the string ${name} holds a name`);
    expect(text.length <= 220, `the string ${name} is longer than 220 characters`);
  }
  expect(new Set(m.STRINGS.map(([name]) => name)).size === m.STRINGS.length, "two strings share a name");
  const both = m.STRINGS.filter(([name]) => name === "about_metered" || name === "about_metered_urgent").map(([, text]) => text);
  expect(both.length === 2 && both.every((text) => text.includes("paid for by volume") && text.includes("{size}")), "a line about a metered connection does not say why, or how large");
  expect(m.stringOf("about_two_answers").includes("fault") && m.stringOf("about_two_answers").includes("attack"), "the line about two answers does not say that it may be either");
  expect(m.stringOf("about_cannot_install").includes("Whoever installed"), "the line of a copy that cannot install does not say who can");
  // What each line and each button says, word for word. A string that changes has to be changed here as well.
  const WORDS = {
    download_now: "Download now",
    restart_now: "Restart now",
    about_evidence: "Show the two answers",
    about_remove_note: "Remove this note and the kept answers",
    about_not_downloaded: "Version {version} is available. It could not be downloaded since {date}.",
    about_held_back: "Version {version} could not be installed on this computer. It will be tried again on {date}.",
    about_went_back: "Version {version} did not start. This is version {previous} again. Version {version} will be tried again on {date}.",
    about_index: "Update information number {serial}, fingerprint {fingerprint}",
    about_metered: "Version {version} is available ({size}). It has not been downloaded, because this connection is paid for by volume.",
    about_metered_urgent: "Version {version} mends a security flaw that is being attacked ({size}). It has not been downloaded, because this connection is paid for by volume.",
    about_not_downloaded_urgent: "Version {version} mends a security flaw that is being attacked. It could not be downloaded since {date}.",
    about_urgent: "Version {version} mends a security flaw that is being attacked. It is installed when you next start the browser.",
    about_cannot_install: "Version {version} is available. This copy cannot install it: your account may not change the folder the browser is in. Whoever installed the browser can install the newer version.",
    about_no_space: "Version {version} is available ({size}). There is not enough room on this computer to download it.",
    about_two_answers: "On {date} the update server gave this browser two answers that cannot both be true (update information number {serial}). It may have been a fault, or an attack. The browser has kept both answers.",
    about_not_usable: "Version {version} could not be installed on this computer. The next version will be tried.",
  };
  for (const [name, text] of Object.entries(WORDS)) expect(m.stringOf(name) === text, `the string ${name} is not the one written down a second time`);
  expect(Object.keys(WORDS).length === m.STRINGS.length, "a string is not written down a second time");
  // The rules that the place of each string names, written down a second time.
  const RULES = { about_index: "VS4", about_metered: "VD1 VD2", about_metered_urgent: "VD2", download_now: "VD3 VD9 VP7 VA5", about_not_downloaded: "VD9", about_not_downloaded_urgent: "VD9", about_urgent: "VA7", restart_now: "VA7", about_cannot_install: "VO3", about_no_space: "VD6", about_not_usable: "VP7", about_held_back: "VP7", about_went_back: "VA5", about_two_answers: "VS3", about_evidence: "VS3", about_remove_note: "VS3" };
  for (const [name, , place] of m.STRINGS) expect((place.match(/V[A-Z][0-9]+/g) ?? []).join(" ") === RULES[name], `the place of the string ${name} names other rules than are written down a second time`);
  for (const name of ["about_metered_urgent", "about_not_downloaded_urgent", "about_urgent"]) expect(m.stringOf(name).includes("mends a security flaw that is being attacked"), `the urgent line ${name} does not say why`);
  for (const name of ["about_not_downloaded", "about_not_downloaded_urgent", "about_held_back", "about_went_back", "about_two_answers"]) expect(m.stringOf(name).includes("{date}"), `the line ${name} names no day`);
  expect(m.STRINGS.find(([name]) => name === "about_two_answers")[2].includes("14 days") && m.STRINGS.find(([name]) => name === "about_not_downloaded")[2].includes("14 days") && m.STRINGS.find(([name]) => name === "about_not_downloaded_urgent")[2].includes("2 days"), "where a line is shown does not give the days of the rules");
  expect(m.stringOf("no such string") === null, "a name that is no string has words");
  expect(m.STRINGS.every(([, text, place]) => text.length > 0 && /\(V[A-Z][0-9]+/.test(place)), "a string has no words, or its place names no rule");
}

// ---- Section 3.2: the threats, tried ------------------------------------------------------------------------------------

section("Section 3.2: the threats, tried");
const fresh140 = m.newCopy(KEYS[1].bytes);
const lastGood = (make, from, moreOf) => {
  let last = null;
  for (let at = 0; at < 80; at += 1) {
    const today = m.addDays(from, at);
    if (make(today, moreOf(today))) last = today;
  }
  return last;
};
const sameIndexUntil = lastGood((today) => offer(at411, honest.file, { today }).index.used, "2027-03-02", () => null);
const frozen = watch(() => honest.file);
const starved = watch(renewed);
const retired = attacker(["root-a", "root-c"]);
const oldBuild = m.atStart(m.newCopy(KEYS[2].bytes), KEYS[2].bytes).keep;
const retiredIndex = (copy) => offer(copy, w.index({ serial: 900, issued: "2028-06-01", keysParts: [KEYS[1], KEYS[2], m.part("keys", w.keysStatement(3, "2028-06-01", { sets: thievesSets }), [KEY["root-a"], KEY["root-c"]])], releasePart: m.part("release", w.releaseStatement(70, "2028-06-01", "9.9.9"), [w.OWN["release-1"]]), signer: w.OWN["daily-1"] }).file, { today: "2028-06-01" });
const byHand = m.atStart(pushed.keep, KEYS[2].bytes);
const oldReleaseUntil = lastGood((today) => offer(fresh140, thief.next({ after: 412, serial: 413 + m.daysBetween(TODAY, today), releasePart: RELEASE[56], issued: today }).file, { today, running: "1.4.0" }).browser.state === "newer", TODAY, () => null);
const TRIED = [
  ["VT1", "the host", "An index of their own making, signed with a key of their own", offer(at411, attacker([]).next({ after: 411 }).file), "stopped"],
  ["VT1", "the host", "The true index, and under the package's address a program of their own of the same length", m.checkPackage(entry, w.goodPackage(entry, (p) => (p.sha256 = w.hexOf("the attacker's program"))), where()), "stopped"],
  ["VT5", "the host", "Index 409 again, to a copy that has used 411", offer(at411, HISTORY[409].file), "stopped"],
  ["VT5", "the host", "Under the package's address, the package of version 1.4.1", m.checkPackage(entry, w.goodPackage(entry, (p) => (p.sha256 = w.entryFor("1.4.1", KIND).sha256)), where()), "stopped"],
  ["VT6", "the host", "The same index 412, day after day", { text: `Used until ${day(sameIndexUntil)}, its last day, and on no day after it. From ${day(frozen.about_failed)} About says that updates could not be checked` }, "limited"],
  ["VT6", "the host", "The true index every day, and under the package's address a file that breaks off, every time", { text: `Uses each index, fetches the package once a day and uses none of what arrives. From ${day(starved.about_not_downloaded)} About says that the version could not be downloaded, with a button to try at once` }, "not stopped, and said"],
  ["VT8", "the host, or a poor connection", "The package, cut off after 40 MB", m.checkPackage(entry, w.goodPackage(entry, (p) => (p.length = 40000000)), where()), "stopped"],
  ["VT2", "the host and the daily key", "An index that names lists of their own", offer(at412, thief.next({ after: 412 }).file), "not stopped", "Uses the index, and with it the lists that it names, if they pass the checks of the blocker's lists. What it says about the browser is still the makers' release statement"],
  ["VT2", "the host and the daily key", "An index with a release statement of their own, which names a program of their own", offer(at412, thief.next({ after: 412, releasePart: thief.release() }).file), "stopped"],
  ["VT5", "the host and the daily key", "A new index each day that holds release statement 56, to a copy that runs 1.4.0 and has seen no release statement", { text: `Version 1.4.1 is offered, a true and older version, until ${day(oldReleaseUntil)}, the last day of that release statement, and on no day after it` }, "limited"],
  ["VT10", "the host and the daily key", "An index with the highest number there is", pushed, "not stopped", "Uses the index. After it the makers' indexes are refused as older, until one arrives that says it was made on a later day than this one"],
  ["VT10", "nothing more: the same copy, a day later", "The makers' index 414, made on 4 March, reaches that copy", offer(pushed.keep, later({ serial: 414, issued: "2027-03-04" }).file, { today: "2027-03-04" }), "noticed"],
  ["VT10", "nothing more: the same copy, at its next check", "The makers' index 414 again", { text: offer(offer(pushed.keep, later({ serial: 414, issued: "2027-03-04" }).file, { today: "2027-03-04" }).keep, later({ serial: 414, issued: "2027-03-04" }).file, { today: "2027-03-04" }).index.used ? "Uses the index: the copy goes on from the number of the index that was made later" : "Does not use the index" }, "mended"],
  ["VT10", "nothing more: a copy that holds the highest number, and is not started for a while", "The person installs a newer version by hand, which carries keys statement 2", { text: `The keys statement inside the build takes over, and the copy lets go of ${byHand.letGo.join(" and of ")}. The makers' next index is used` }, "mended"],
  ["VT7", "the host and the daily key", "An index 412 for one person, which follows on the true 411", quietly, "not stopped", "Uses the index. Nothing shows at that moment that it is not the one everybody else got"],
  ["VT7", "nothing more: the same person, a day later", "The makers' index 413 reaches that copy", noticed, "noticed"],
  ["VT3", "the host, the daily key and the release key", "An index with a release statement of their own, which names a program of their own", offer(at412, attacker(["daily-1", "release-1"]).next({ after: 412, releasePart: attacker(["release-1"]).release() }).file), "not stopped", "Uses the index, and takes the program it names as version 1.4.3. The package then passes every check that a package of the makers passes"],
  ["VT4", "the host, the daily key and one root key", "A keys statement that names keys of their own", offer(at412, attacker(["root-a", "daily-1"]).next({ after: 412, keysParts: [KEYS[1], attacker(["root-a"]).keys()] }).file), "stopped"],
  ["VT4", "the host and two root keys", "A keys statement that names keys of their own", offer(at412, w.index({ serial: 413, issued: TODAY, keysParts: [KEYS[1], attacker(["root-a", "root-b"]).keys()], releasePart: attacker([]).release(), earlier: w.fingerprintsBefore(413), signer: w.OWN["daily-1"] }).file), "not stopped", "Follows the keys statement, and from then on takes the sender's keys for the makers'"],
  ["VT4", "the host and two root keys, one of which the makers took out of force with keys statement 3", "A keys statement 3 of their own, to a copy that has followed the makers' keys statement 3", retiredIndex(with3.keep), "stopped"],
  ["VT4", "the same", "The same, to a copy of an old build that carries keys statement 2 and has not been started since", retiredIndex(oldBuild), "not stopped", "Follows the keys statement, as that build must follow any that two of its root keys have signed, and takes the program it names as version 9.9.9"],
  ["VT9", "nothing: a mistake of the makers", "A package, properly named, in which a file is called `../outside.dll`", m.checkPackage(entry, w.goodPackage(entry, add("../outside.dll")), where()), "stopped"],
  ["VT9", "nothing: a mistake of the makers", "A version that does not start on this computer", { text: run([{}, {}, {}, "up"]).did.slice(-2, -1)[0] }, "stopped"],
];
table(
  ["Threat", "Whoever holds", "sends, or does", "What the browser does", "So the attack is"],
  TRIED.map(([threat, holds, what, result, verdict, own = null], at) => {
    let text;
    if (result.text) text = result.text;
    else if (result.index) {
      const answer = result;
      text = !answer.index.used ? `Does not use the index: ${answer.index.why}` : answer.browser.state === "newer" ? `Uses the index, and takes version ${answer.browser.entry.version} as offered` : answer.browser.state === "not usable" ? `Uses the index for the lists. The half about the browser is not usable: ${answer.browser.why}` : `Uses the index: ${answer.index.why}`;
      const through = answer.index.used && (answer.browser.state !== "not usable");
      const expected = verdict === "stopped" ? !answer.index.used || answer.browser.state === "not usable" : verdict === "noticed" ? tagOf(answer.index.why) === "VS3" : verdict === "not stopped" && through;
      expect(expected, `section 3.2 row ${at + 1}: the row says "${verdict}", and the model gives: ${text}`);
    } else {
      text = `Does not use the file: ${result.why}`;
      expect(!result.used && verdict === "stopped", `section 3.2 row ${at + 1}: the package is used`);
    }
    expect(m.THREATS.some(([id]) => id === threat), `section 3.2 row ${at + 1} names a threat that is not in the list`);
    expect(own === null || verdict === "not stopped", `section 3.2 row ${at + 1}: words of its own for an attack that is stopped`);
    return [threat, holds, what, upper(own ?? text), verdict];
  }),
);
expect(sameIndexUntil === "2027-03-16", `the same index is used until ${sameIndexUntil}`);
expect(retiredIndex(oldBuild).browser.state === "newer" && retiredIndex(oldBuild).browser.entry.version === "9.9.9" && !retiredIndex(with3.keep).index.used && numberOf(retiredIndex(with3.keep).keep) === 3, "two root keys of which one is out of force: the rows of section 3.2 do not hold");
expect(byHand.from === "the build" && offer(byHand.keep, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], KEYS[2]], signer: KEY["daily-2"] }).file, { today: "2027-03-04" }).index.used, "after a version was installed by hand, the makers' index is not used");
expect(TRIED.every(([, , , , verdict]) => ["stopped", "limited", "not stopped", "noticed", "not stopped, and said", "mended"].includes(verdict)), "a row of section 3.2 ends on a word that is not one of the six");
expect(oldReleaseUntil === "2027-03-27", `an old release statement is usable until ${oldReleaseUntil}`);
expect(new Set(TRIED.map(([threat]) => threat)).size >= 9, "fewer than nine threats are tried in section 3.2");

// ---- Section 16.1: each threat, its answer and its test ----------------------------------------------------------------------

section("Section 3.1: the threats, their answers and their tests");
table(
  ["Threat", "What it is", "Whoever makes it holds", "Answered by", "Shown by"],
  m.THREATS.map(([id, name, holds, answers, tests]) => [id, name, holds, answers.join(", "), tests.join(", ")]),
);
for (const [id, , , answers, tests] of m.THREATS) {
  expect(answers.length >= 1 && tests.length >= 1, `the threat ${id} has no answer, or no test`);
  expect(answers.every((rule) => /^V[ACDHKOPS][0-9]+$/.test(rule)) && tests.every((test) => /^VX[0-9]+$/.test(test)), `the threat ${id} names something that is no rule or no test`);
}
expect(m.THREATS.length === 13 && new Set(m.THREATS.map(([id]) => id)).size === 13, "there are not thirteen threats");
{
  // How many rules answer each threat and how many tests show it, written down a second time.
  // Which rules answer each threat and which tests show it, written down a second time.
  const SECOND = {
    VT1: "VK5 VC4 VC6 VC7 VP1 VP2 VD9 | VX1 VX2 VX3",
    VT2: "VK4 VC8 VC9 VC10 VK8 VS3 | VX1 VX4",
    VT3: "VK3 VK8 VS5 | VX4 VX5",
    VT4: "VK2 VC3 VK10 | VX4",
    VT5: "VC3 VC6 VC10 VC11 VA1 | VX1 VX3 VX7",
    VT6: "VC7 VC10 VK6 VC8 VD9 | VX1 VX3",
    VT7: "VS1 VS2 VS3 VS4 VS5 VS6 | VX5 VX10",
    VT8: "VP1 VP2 VD4 VD5 VD9 | VX3 VX6 VX8",
    VT9: "VP3 VP4 VP5 VP6 VP7 VA5 | VX6 VX7",
    VT10: "VS3 VK8 VK7 | VX4 VX5",
    VT11: "VK2 VK6 VH7 | VX1 VX9 VX10 VX11",
    VT12: "VA2 VO3 VA8 | VX7",
    VT13: "VA3 VA5 | VX7",
  };
  for (const [id, , , answers, tests] of m.THREATS) expect(`${answers.join(" ")} | ${tests.join(" ")}` === SECOND[id], `the threat ${id} names other rules or tests than are written down a second time`);
  const COUNTS = { VT1: [7, 3], VT2: [6, 2], VT3: [3, 2], VT4: [3, 1], VT5: [5, 3], VT6: [5, 2], VT7: [6, 2], VT8: [5, 3], VT9: [6, 2], VT10: [3, 2], VT11: [3, 4], VT12: [3, 1], VT13: [2, 1] };
  for (const [id, , , answers, tests] of m.THREATS) expect(answers.length === COUNTS[id][0] && tests.length === COUNTS[id][1] && new Set(answers).size === answers.length && new Set(tests).size === tests.length, `the threat ${id} has ${answers.length} answers and ${tests.length} tests`);
}

// ---- Every byte of an index (VX2) ---------------------------------------------------------------------------------------------

{
  // Each byte of the index of section 6.2 is changed in turn, in three ways. No changed file may
  // say anything that the true one does not say. A change in the signature under the release
  // statement leaves the lists' half usable (VC8). A change in a signature under the keys statement that the
  // copy already keeps changes nothing: that statement is known by its bytes, and its signatures
  // are not looked at again (VC3).
  let tried = 0;
  let usedForLists = 0;
  let usedWhole = 0;
  const base = offer(at411, honest.file);
  const keysEnd = honest.file.indexOf("\nrelease ");
  for (let at = 0; at < honest.file.length; at += 1) {
    for (const flip of [0x01, 0x20, 0x80]) {
      const file = Buffer.from(honest.file);
      file[at] ^= flip;
      const answer = offer(at411, file);
      tried += 1;
      if (answer.index.used) {
        expect(answer.lists.sha256 === base.lists.sha256 && answer.index.fingerprint === base.index.fingerprint && answer.keep.keys.equals(base.keep.keys), `a changed byte at ${at} changes what the index says and it is used`);
        if (answer.browser.state === "newer") {
          usedWhole += 1;
          expect(at < keysEnd && at > honest.file.indexOf("\nsig "), `a changed byte at ${at}, outside the signatures under the kept keys statement, leaves the half about the browser usable`);
          expect(JSON.stringify(answer.browser.entry) === JSON.stringify(base.browser.entry), `a changed byte at ${at} changes the entry that is offered`);
        } else {
          usedForLists += 1;
          expect(answer.browser.state === "not usable" && at > keysEnd, `a changed byte at ${at} gives the half about the browser as ${answer.browser.state}`);
        }
      }
    }
  }
  globalThis.bytesTried = tried;
  globalThis.bytesLists = usedForLists;
  globalThis.bytesWhole = usedWhole;
  expect(tried === honest.file.length * 3, "not every byte was changed");
  expect(usedForLists > 0 && usedForLists < tried / 2, "the changes in the release statement were not told from the others");
  expect(usedWhole > 0 && usedWhole < 600, "the changes in the signatures under the kept keys statement were not told from the others");
}

// Never backwards, every pair (VC6); and every day of an index's and a release statement's time (VC7, VC10).
{
  for (let kept = w.FIRST; kept <= w.LAST; kept += 1) {
    for (let sent = w.FIRST; sent <= w.LAST; sent += 1) {
      const answer = offer(copyAt(kept), HISTORY[sent].file, { today: "2027-03-03" });
      expect(answer.index.used === sent >= kept, `never backwards: a copy with ${kept} is sent ${sent}: ${answer.index.used ? "used" : "not used"}`);
    }
  }
  for (let at = -3; at <= 20; at += 1) {
    const today = m.addDays("2027-03-02", at);
    expect(offer(at411, honest.file, { today }).index.used === (at >= -1 && at <= 14), `an index made on 2 March, on ${today}`);
  }
  for (let at = 0; at <= 60; at += 1) {
    const today = m.addDays("2027-03-02", at);
    const answer = offer(at411, later({ serial: 412 + at, issued: today, known: new Map() }).file, { today });
    expect(answer.index.used && (answer.browser.state === "newer") === at <= 45, `release statement 57 on ${today}: ${answer.browser.state}`);
  }
}

// ---- More than one thing at a time --------------------------------------------------------------------------------------------
// What a second reader's faults showed that no row tried: two keys of a kind in force, two packages
// remembered, two faults in one statement, a profile that the browser did not write.
{
  // Two daily keys and two release keys in force: what is kept, and what is handed on, goes by the
  // key that signed and not by the first that is named (VK8, VC8, VP7).
  const twoEach = m.part("keys", w.keysStatement(2, "2027-03-04", { daily: ["daily-1", "daily-2"], release: ["release-1", "release-2"] }), [KEY["root-a"], KEY["root-b"]]);
  const by2 = m.part("release", w.releaseStatement(58, "2027-03-04", "1.4.3"), [KEY["release-2"]]);
  const second = offer(at412, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], twoEach], signer: KEY["daily-2"], releasePart: by2 }).file, { today: "2027-03-04" });
  expect(second.index.used && second.letGo.length === 0 && second.keep.dailyKey === KEY["daily-2"].open && second.lists.daily === KEY["daily-2"].open, "with two daily keys in force, the index is not kept, or the lists are not handed on, under the key that signed");
  expect(second.browser.state === "newer" && second.keep.releaseKey === KEY["release-2"].open && second.browser.releaseKey === KEY["release-2"].open, "with two release keys in force, the release statement is not kept, or not named, under the key that signed");
  // A lower number that was made on a later day, signed with the other daily key: the copy goes on
  // from it, under the key that it came under (VS3).
  const lowLate = offer(second.keep, later({ serial: 300, issued: "2027-03-05", keysParts: [KEYS[1], twoEach], signer: KEY["daily-1"], releasePart: by2 }).file, { today: "2027-03-05" });
  expect(tagOf(lowLate.index.why) === "VS3" && lowLate.keep.serial === 300 && lowLate.keep.dailyKey === KEY["daily-1"].open && lowLate.keep.releaseKey === KEY["release-2"].open, `a lower number made on a later day, under the other daily key: ${lowLate.index.why}`);

  // The evidence names the number and the two fingerprints that disagree, as the note does, and the
  // day on which the second answer arrived, which need not be the day it was made (VS3).
  const older = offer(at412, other410.file);
  expect(older.keep.evidence[0].serial === 410 && older.keep.evidence[0].kept === HISTORY[410].fingerprint && older.keep.evidence[0].seen === other410.fingerprint && older.keep.twoAnswers.kept === HISTORY[410].fingerprint, "two answers: the evidence does not name what the kept index gives for the number");
  const falsely = offer(at411, rewritten.file, { today: "2027-03-04" });
  expect(falsely.keep.evidence[0].serial === 411 && falsely.keep.evidence[0].kept === HISTORY[411].fingerprint && falsely.keep.evidence[0].seen === w.hexOf("another index 411"), "two answers: the evidence does not name what the offered index gives for the number");
  expect(falsely.keep.twoAnswers.day === "2027-03-04" && falsely.keep.evidence[0].day === "2027-03-04", "two answers: the note or the evidence gives another day than the one on which the answer arrived");

  // Two answers are looked at before any of the three things that VC7 says of an index's days.
  const ahead = offer(at412, thief.next({ after: 411, serial: 412, issued: "2027-03-08" }).file);
  expect(tagOf(ahead.index.why) === "VS3" && ahead.keep.twoAnswers !== null, `another index 412 that is dated ahead: ${ahead.index.why}`);
  const long = offer(at412, w.index({ serial: 412, issued: "2027-03-02", goodUntil: "2027-05-31", releasePart: RELEASE[57] }).file);
  expect(tagOf(long.index.why) === "VS3" && long.keep.twoAnswers !== null, `another index 412 that claims to be good for 90 days: ${long.index.why}`);

  // Where two things are wrong at once, the reason given is that of the check that comes first.
  const twoWrong = offer(at411, w.index({ serial: 412, issued: "2027-03-02", releasePart: RELEASE[57], change: (d) => { d.keys.number = 2; d.release.sha256 = w.hexOf("another release statement"); return d; } }).file);
  expect(!twoWrong.index.used && /keys statement in force \(VC5\)$/.test(twoWrong.index.why), `a daily statement made for another keys statement and another release statement: ${twoWrong.index.why}`);
  const oldAndPast = offer(at412, later({ serial: 451, issued: "2027-04-10", releasePart: RELEASE[56] }).file, { today: "2027-04-10" });
  expect(oldAndPast.index.used && oldAndPast.browser.state === "not usable" && /older than one this copy has used \(VC10\)$/.test(oldAndPast.browser.why), `a release statement that is older and past its last day: ${oldAndPast.browser.why}`);
  const longAndPast = offer(at412, later({ serial: 413, issued: "2026-11-01", goodUntil: "2027-01-30" }).file);
  expect(!longAndPast.index.used && /good for longer than an index may be \(VC7\)$/.test(longAndPast.index.why), `an index that claims too long a life and is past its last day: ${longAndPast.index.why}`);
  const olderAndPast = offer(at412, HISTORY[405].file, { today: "2027-03-20" });
  expect(tagOf(olderAndPast.index.why) === "VC6" && olderAndPast.keep.twoAnswers === null, `an index that is older and past its last day: ${olderAndPast.index.why}`);

  // The last day of a statement may be the day it was made, and not a day before it.
  const oneDay = offer(at412, later({ serial: 413, issued: TODAY, goodUntil: TODAY }).file);
  expect(oneDay.index.used, `an index whose last day is the day it was made: ${oneDay.index.why}`);
  const oneDayRelease = offer(at412, later({ serial: 413, issued: TODAY, releasePart: m.part("release", w.releaseStatement(58, TODAY, "1.4.3", { days: 0 }), [KEY["release-1"]]) }).file);
  expect(oneDayRelease.browser.state === "newer", `a release statement whose last day is the day it was made: ${oneDayRelease.browser.why}`);
  const before = offer(at412, later({ serial: 413, issued: TODAY, releasePart: m.part("release", w.releaseStatement(58, TODAY, "1.4.3", { days: -1 }), [KEY["release-1"]]) }).file);
  expect(before.browser.state === "not usable" && tagOf(before.browser.why) === "VC9", `a release statement whose last day is before the day it was made: ${before.browser.state}`);

  // Names (VP3): every name that Windows keeps for itself, and a file two folders above a name.
  for (const name of ["com0", "COM0.txt", "a/lpt9", "prn.tar.gz/x", "Aux"]) expect(!m.safeName(name), `names: "${name}" counts as safe`);
  for (const name of ["com", "com10", "lpt", "console.txt", "null"]) expect(m.safeName(name), `names: "${name}" does not count as safe`);
  const deep = m.checkPackage(entry, w.goodPackage(entry, add("licences/index.txt/deeper/more.txt")), where());
  expect(!deep.used && /under a name that is a file \(VP3\)$/.test(deep.why), `a file two folders under a name that is a file: ${deep.why}`);

  // Two packages remembered, and the one that is named is not the first, or not the last (VP7).
  const another = w.hexOf("another package");
  const twoBad = m.beforePackage({ ...at412, unusable: [another, entry.sha256] }, entry, room);
  expect(!twoBad.fetched && twoBad.says === "about_not_usable", "of two packages whose bytes are at fault, only the first is remembered");
  const twoHeld = m.beforePackage({ ...at412, heldBack: [{ sha256: entry.sha256, until: m.addDays(TODAY, 5) }, { sha256: another, until: m.addDays(TODAY, 9) }] }, entry, room);
  expect(!twoHeld.fetched && twoHeld.says === "about_held_back", "of two packages that are held back, only the last is held back");

  // What waited, was damaged and was not newer either: the damage is looked at first (VA2, then VA1).
  const damagedOld = m.start(m.stage(m.newInstall("1.4.1"), "1.4.0", SHA), { ...usual, stagedIntact: false });
  expect(/\(VA2\)$/.test(damagedOld.did) && damagedOld.install.staged === null, `what waited, was damaged and was not newer: ${damagedOld.did}`);

  // The monitor names the index's own number first, and of the earlier numbers the lowest (VS6).
  const own = m.againstLog(thief.next({ after: 411, serial: 412, issued: "2027-03-02", earlier: [...w.fingerprintsBefore(412).slice(0, -1), w.hexOf("another index 411")] }).file, LOG);
  expect(own === "another index than the one the log holds under this number", `the monitor, and another index 412 that names another 411: ${own}`);
  const twoEarlier = [...w.fingerprintsBefore(413)];
  twoEarlier[twoEarlier.length - 3] = w.hexOf("another index 410");
  twoEarlier[twoEarlier.length - 2] = w.hexOf("another index 411");
  const lowest = m.againstLog(thief.next({ after: 412, earlier: twoEarlier }).file, LOG);
  expect(lowest === "it names another index number 410 than the log holds", `the monitor, and an index that names another 410 and another 411: ${lowest}`);

  // A start with a profile that the browser did not write (VK7, VC12): kept steps that are no list,
  // and a kept step that cannot be read, does not hold or is not in the written form, in front of
  // steps that would hold.
  const noList = m.atStart({ ...with2.keep, keysSteps: null }, KEYS[1].bytes);
  expect(noList.from === "the build" && tagOf(noList.why) === "VC12" && noList.inForce === 1, `kept steps that are no list: ${noList.why}`);
  const trueStep = with2.keep.keysSteps[0];
  const junk = { kind: "keys", bytes: Buffer.from("no statement\n", "utf8"), signatures: [] };
  expect(m.atStart({ ...with2.keep, keysSteps: [junk, trueStep] }, KEYS[1].bytes).from === "the build", "a kept step that cannot be read is passed over, and the steps behind it are followed");
  const weak = m.part("keys", KEYS[2].bytes, [KEY["root-a"]]);
  expect(m.atStart({ ...with2.keep, keysSteps: [weak, trueStep] }, KEYS[1].bytes).from === "the build", "a kept step that does not hold is passed over, and the steps behind it are followed");
  const loose = m.part("keys", Buffer.from(KEYS[2].bytes.toString("utf8").replace('"number": 2', '"number":  2'), "utf8"), [KEY["root-a"], KEY["root-b"]]);
  expect(!loose.bytes.equals(KEYS[2].bytes) && m.atStart({ ...with3.keep, keysSteps: [loose, with3.keep.keysSteps[1]] }, KEYS[1].bytes).from === "the build", "a kept step that is not in the written form is read at a start");

  // What is remembered of packages that failed goes with a release key that goes, and with no other key (VK8).
  const remembers = { unusable: ["u"], heldBack: [{ sha256: "h", until: "2027-09-20" }] };
  const releaseGone = offer({ ...waiting, ...remembers }, sept(allKeys), { today: "2027-09-02" });
  expect(releaseGone.index.used && releaseGone.keep.unusable.length === 0 && releaseGone.keep.heldBack.length === 0 && releaseGone.letGo.includes("what it remembered of packages that failed") && releaseGone.letGo.length === 3, "what is remembered of packages outlives the release key it was remembered under");
  const dailyGone = offer({ ...at412, ...remembers }, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], KEYS[2]], signer: KEY["daily-2"] }).file, { today: "2027-03-04" });
  expect(dailyGone.index.used && dailyGone.keep.unusable.length === 1 && dailyGone.keep.heldBack.length === 1 && dailyGone.letGo.length === 1, "what is remembered of packages goes with a daily key");

  // A copy that has never used a release statement (VC8): the 14 days are counted from the first
  // day on which it used an index and could use no release statement.
  const badSig = m.part("release", RELEASE[57].bytes, [w.OWN["release-1"]]);
  const day1 = offer(m.newCopy(KEYS[1].bytes), later({ serial: 413, issued: TODAY, releasePart: badSig }).file);
  const day2 = offer(day1.keep, later({ serial: 414, issued: "2027-03-04", releasePart: badSig, known: new Map([[413, day1.index.fingerprint]]) }).file, { today: "2027-03-04" });
  expect(day1.index.used && day1.browser.state === "not usable" && day1.keep.noReleaseSince === TODAY && day2.keep.noReleaseSince === TODAY && day2.keep.releaseDay === null, "a copy that has never used a release statement does not keep the day since which it has been without one");
  expect(m.checksLine(day2.keep, where({ today: "2027-03-16" })) === null && m.checksLine(day2.keep, where({ today: "2027-03-17" })) === "about_failed", "a copy that has never used a release statement is not told after 14 days that updates could not be checked");
  const day3 = offer(day2.keep, later({ serial: 415, issued: "2027-03-05", known: new Map([[413, day1.index.fingerprint], [414, day2.index.fingerprint]]) }).file, { today: "2027-03-05" });
  expect(day3.browser.state === "newer" && day3.keep.noReleaseSince === null && day3.keep.releaseDay === "2027-03-05", "the day without a release statement stays when one has been used");
  const had = offer(at412, later({ serial: 413, issued: TODAY, releasePart: badSig }).file);
  expect(had.browser.state === "not usable" && had.keep.noReleaseSince === null && had.keep.releaseDay === at412.releaseDay, "a copy that has used a release statement counts from another day than that of the last one it used");
  const quiet = offer(m.newCopy(KEYS[1].bytes), later({ serial: 413, issued: TODAY, releasePart: badSig }).file, { readsVersions: false });
  expect(quiet.keep.noReleaseSince === null && m.checksLine(quiet.keep, where({ today: "2027-06-01", readsVersions: false })) === null, "a copy that does not read versions counts days without a release statement");
  const takenOver = m.atStart(pushed.keep, KEYS[2].bytes).keep;
  const afterOver = offer(takenOver, later({ serial: 414, issued: "2027-03-04", keysParts: [KEYS[1], KEYS[2]], signer: KEY["daily-2"], releasePart: badSig }).file, { today: "2027-03-04" });
  expect(takenOver.releaseDay === null && takenOver.noReleaseSince === null && afterOver.keep.noReleaseSince === "2027-03-04" && m.checksLine(afterOver.keep, where({ today: "2027-03-18" })) === "about_failed", "after a build has taken over, a copy that can use no release statement is never told");
}

// ---- What a third reader's attacks on round 3 showed ---------------------------------------------------------------------------
{
  // A lower number counts as a second answer by its day only if its own days hold (VS3, VC7). One
  // file dated far ahead would otherwise move the day that is kept beyond every true index.
  for (const [what, made] of [
    ["dated in the year 9999", { issued: "9999-12-01" }],
    ["dated two days ahead", { issued: m.addDays(TODAY, 2) }],
    ["that claims to be good for 90 days", { issued: m.addDays(TODAY, 1), goodUntil: m.addDays(TODAY, 91) }],
  ]) {
    const answer = offer(pushed.keep, later({ serial: 500, ...made }).file);
    expect(tagOf(answer.index.why) === "VC6" && answer.keep.twoAnswers === null && sameKept(answer.keep, pushed.keep), `a lower number ${what}, to a copy that holds the highest number: ${answer.index.why}`);
  }
  const past = offer(pushed.keep, later({ serial: 500, issued: "2027-03-04", goodUntil: "2027-03-05" }).file, { today: "2027-03-06" });
  expect(tagOf(past.index.why) === "VC6" && past.keep.twoAnswers === null, `a lower number made on a later day and past its last day: ${past.index.why}`);
  const oneAhead = offer(pushed.keep, later({ serial: 500, issued: m.addDays(TODAY, 1) }).file);
  expect(tagOf(oneAhead.index.why) === "VS3" && oneAhead.keep.serial === 500 && oneAhead.keep.indexMade === m.addDays(TODAY, 1), `a lower number dated one day ahead: ${oneAhead.index.why}`);
  // After the two files, the makers' index of two days later is noticed, and the one after it is used.
  const mendedAgain = offer(oneAhead.keep, later({ serial: 415, issued: m.addDays(TODAY, 2) }).file, { today: m.addDays(TODAY, 2) });
  expect(tagOf(mendedAgain.index.why) === "VS3" && mendedAgain.keep.serial === 415, `after a second false index, the makers' index of two days later: ${mendedAgain.index.why}`);

  // Never backwards by the day either (VC7): a higher number that says it was made on an earlier day
  // than the index that is kept is not used; one of the same day is.
  const earlier = offer(outOfOrder.keep, later({ serial: 430, issued: TODAY }).file, { today: "2027-03-04" });
  expect(!earlier.index.used && tagOf(earlier.index.why) === "VC7" && /earlier day/.test(earlier.index.why) && sameKept(earlier.keep, outOfOrder.keep), `a higher number made on an earlier day: ${earlier.index.why}`);
  expect(offer(outOfOrder.keep, later({ serial: 430, issued: "2027-03-04" }).file, { today: "2027-03-04" }).index.used, "a higher number made on the same day is not used");
  expect(offer(m.newCopy(KEYS[1].bytes), HISTORY[405].file, { today: "2027-02-24" }).index.used, "a copy that keeps no index holds the day of a new one against nothing");

  // An index of the makers that was dated wrongly, 10 April in the place of 4 March, and that the
  // host sends again later. While it is dated ahead it is old and nothing more. In the two days in
  // which its day has come, it is a second answer once; after that nothing older than it is used.
  const wrong = later({ serial: 414, issued: "2027-04-10" });
  const known = new Map([[414, wrong.fingerprint]]);
  const copyOn = (serial, issued) => offer(m.newCopy(KEYS[1].bytes), later({ serial, issued, known }).file, { today: issued }).keep;
  const early = offer(copyOn(440, "2027-04-01"), wrong.file, { today: "2027-04-02" });
  expect(tagOf(early.index.why) === "VC6" && early.keep.serial === 440 && early.keep.twoAnswers === null, `a wrongly dated index of the makers, sent again before its day: ${early.index.why}`);
  const onDay = offer(copyOn(448, "2027-04-09"), wrong.file, { today: "2027-04-09" });
  expect(tagOf(onDay.index.why) === "VS3" && onDay.keep.serial === 414 && onDay.keep.indexMade === "2027-04-10", `a wrongly dated index of the makers, sent again when its day has come: ${onDay.index.why}`);
  const olderTrue = offer(onDay.keep, later({ serial: 447, issued: "2027-04-08", known }).file, { today: "2027-04-09" });
  expect(!olderTrue.index.used && /earlier day/.test(olderTrue.index.why), `after it, an older true index: ${olderTrue.index.used ? "used" : olderTrue.index.why}`);
  const nextTrue = offer(onDay.keep, later({ serial: 449, issued: "2027-04-10", known }).file, { today: "2027-04-10" });
  expect(nextTrue.index.used && nextTrue.keep.serial === 449, `after it, the makers' next index: ${nextTrue.index.why}`);
  const againLater = offer(nextTrue.keep, wrong.file, { today: "2027-04-10" });
  expect(tagOf(againLater.index.why) === "VC6" && againLater.keep.evidence.length === 1, `after it, the wrongly dated index once more: ${againLater.index.why}`);

  // A copy that has never used a release statement counts from its first check, whatever becomes
  // of that check (VC8): thirteen days without an answer and then indexes whose half about the
  // browser cannot be used do not make it 27 days.
  const badSig = m.part("release", RELEASE[57].bytes, [w.OWN["release-1"]]);
  let silent = m.newCopy(KEYS[1].bytes);
  for (let at = 0; at < 13; at += 1) silent = offer(silent, Buffer.alloc(0), { today: m.addDays(TODAY, at) }).keep;
  expect(silent.noReleaseSince === TODAY && silent.serial === null, "a new copy whose checks fail does not keep the day of the first");
  silent = offer(silent, later({ serial: 430, issued: m.addDays(TODAY, 13), releasePart: badSig }).file, { today: m.addDays(TODAY, 13) }).keep;
  expect(silent.serial === 430 && silent.noReleaseSince === TODAY && m.checksLine(silent, where({ today: m.addDays(TODAY, 13) })) === null && m.checksLine(silent, where({ today: m.addDays(TODAY, 14) })) === "about_failed", "a new copy that got no answer for 13 days and then no usable release statement is not told on the 14th day");
  expect(offer(at412, Buffer.alloc(0)).keep.noReleaseSince === null && offer(m.newCopy(KEYS[1].bytes), Buffer.alloc(0), { readsVersions: false }).keep.noReleaseSince === null, "a copy that has used a release statement, or reads no versions, counts days without one");

  // An entry may take back versions before it by name (VI5, VA1): a package of such a version that
  // waits is let go of, also in a copy that never saw the statement which named the older version again.
  const waits = { ...offer(at411, honest.file).keep, staged: waits142, newerSince: null };
  const naming = (back, version = "1.4.3") => later({ serial: 420, issued: "2027-03-10", releasePart: m.part("release", w.releaseStatement(58, "2027-03-10", version, { change: (b) => (b[KIND].takes_back = back) }), [KEY["release-1"]]) }).file;
  const back = offer(waits, naming(["1.4.2"]), { today: "2027-03-10" });
  expect(back.browser.state === "newer" && back.keep.staged === null && back.letGo.length === 1 && back.keep.newerSince === "2027-03-10", `a package waits although the newer entry takes its version back: ${back.browser.why}`);
  const otherBack = offer(waits, naming(["1.4.0", "1.3.9"]), { today: "2027-03-10" });
  expect(otherBack.browser.state === "newer" && otherBack.keep.staged !== null && otherBack.letGo.length === 0, "a package that waits is let go of because other versions are taken back");
  expect(offer(waits, naming(["1.3.0", "1.3.1", "1.3.2", "1.3.3", "1.3.4", "1.3.5", "1.3.6", "1.4.2"]), { today: "2027-03-10" }).keep.staged === null, "the eighth version that an entry takes back is not read");
  for (const [what, list] of [["nothing", []], ["nine versions", ["1.3.0", "1.3.1", "1.3.2", "1.3.3", "1.3.4", "1.3.5", "1.3.6", "1.3.7", "1.4.2"]], ["the version it names", ["1.4.3"]], ["a later version", ["1.4.2", "1.5.0"]], ["something that is no version", ["1.4.2", "1.4"]], ["a number", ["1.4.2", 142]], ["a version with a tail", ["1.4.2-rc.1"]], ["a version and no list", "1.4.2"]]) {
    const answer = offer(waits, naming(list), { today: "2027-03-10" });
    expect(answer.index.used && answer.browser.state === "not usable" && tagOf(answer.browser.why) === "VC11" && answer.keep.staged !== null, `an entry that takes back ${what}: ${answer.browser.state}`);
  }

  // A build carries the steps to its keys statement, and a start writes them into the profile
  // (VK7): whichever build takes over, an older build that is started again still finds the way.
  const chain4 = allKeys.slice(1);
  const byHand = m.atStart(with3.keep, allKeys[3].bytes, chain4);
  const putBack = m.atStart(byHand.keep, KEYS[1].bytes);
  expect(byHand.from === "the build" && byHand.keep.keysSteps.length === 3 && putBack.from === "the profile" && putBack.inForce === 4 && putBack.letGo.length === 0, `a build that takes over, and the older build put back: keys statement ${putBack.inForce} from ${putBack.from}`);
  const fresh = m.atStart(m.newCopy(allKeys[3].bytes), allKeys[3].bytes, chain4);
  expect(fresh.from === "both" && fresh.keep.keysSteps.length === 3 && m.atStart(fresh.keep, KEYS[2].bytes, [KEYS[2]]).inForce === 4 && m.atStart(fresh.keep, KEYS[1].bytes).inForce === 4, "a new profile does not get the steps that its build carries");
  const followed = m.atStart(at4, KEYS[2].bytes, [KEYS[2]]);
  expect(followed.from === "the profile" && followed.keep.keysSteps.length === 3 && followed.keep.keysSteps.map((one) => JSON.parse(one.bytes.toString("utf8")).number).join(" ") === "2 3 4", "the steps that a build carries are kept twice, or out of their order");
  const mixed = m.atStart({ ...full, keys: thieves4.bytes, keysSteps: [thieves2, thieves3, thieves4] }, KEYS[2].bytes, [KEYS[2]]);
  expect(mixed.from === "the profile" && mixed.keep.keysSteps[0].bytes.equals(KEYS[2].bytes) && mixed.keep.keysSteps.length === 3, "a kept step with the number of one that the build carries is kept in its place");

  // The days that were kept with an index go with it when its daily key goes (VK8).
  const keyGone = offer(at412, attacker(["daily-1"]).next({ after: 412, keysParts: [KEYS[1], KEYS[2]], issued: "2027-03-04" }).file, { today: "2027-03-04" });
  expect(keyGone.keep.serial === null && keyGone.keep.indexMade === null && keyGone.keep.indexDay === null, "the days of a kept index outlive it");
}

// ---- Check ---------------------------------------------------------------------------------------------------------------------

section("Check");
console.log(`Answers worked: ${ANSWERS.length}. Rows about keys: ${KEYROWS.length}. Rows about a build and a profile: ${STARTKEYS.length}. Rows about two answers: ${FORKS.length}; false fingerprints tried: ${globalThis.forksTried}. Packages worked: ${PACKAGES.length}. Runs of starts worked: ${STARTS.length}; runs tried in the sweep: ${globalThis.startRuns}.`);
console.log(`Copies: ${COPIES.length}. Moments before a package: ${BEFORE.length}. Hosts watched: ${WATCHED.length}. Strings: ${m.STRINGS.length}. Threats: ${m.THREATS.length}; rows tried: ${TRIED.length}. Names put together: ${globalThis.namesTried}.`);
console.log(`Bytes of the index: ${honest.file.length}; changes tried: ${globalThis.bytesTried}, of which ${globalThis.bytesLists} left the index usable for the lists alone and ${globalThis.bytesWhole} changed nothing that is read.`);
console.log(problems.length ? `PROBLEMS (${problems.length}):\n- ${problems.slice(0, 60).join("\n- ")}` : "All checks passed.");
if (VECTORS) print(JSON.stringify(vectors, null, 1));
process.exitCode = problems.length ? 1 : 0;
