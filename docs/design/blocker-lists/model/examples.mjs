// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Prints the tables of ../../blocker-lists.md, each under "== Section ... ==",
// and ends with the model's own checks. Run it with: node examples.mjs

import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

import { count } from "../../ux/site-button/model/model.mjs";
import {
  CANDIDATES,
  COUNTED_WORDS,
  FIRST_FILE,
  FIRST_LINE,
  JOB,
  KINDS_OF_RULE,
  LIMITS,
  MODES,
  OTHER_REQUESTS,
  PASS_ON_WORDS,
  REQUESTS,
  atStart,
  buildBlocker,
  buildFile,
  checkFile,
  heldReport,
  inFirstFile,
  listsFor,
  ownListProblems,
  readRules,
  releaseMayHold,
  runJob,
  work,
  worthFetching,
} from "./model.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const problems = [];
const check = (condition, message) => {
  if (!condition) problems.push(message);
};
const section = (name) => console.log(`\n== ${name} ==\n`);
const table = (head, rows) => {
  console.log(`| ${head.join(" | ")} |`);
  console.log(`| ${head.map(() => "---").join(" | ")} |`);
  for (const row of rows) console.log(`| ${row.join(" | ")} |`);
};
const number = (n) => n.toLocaleString("en-GB");
const lower = (text) => text.replace(/^./, (c) => c.toLowerCase());
const byId = (id) => CANDIDATES.find((candidate) => candidate.id === id);

// ---------- Section 3.2: the candidates ----------

section("Section 3.2: the candidate lists");
table(
  ["List", "What it is for", "Licence, as its publisher states it", "May others pass it on?", "In the first lists file?", "Questions of section 12"],
  CANDIDATES.map((candidate) => {
    let inFile = "**yes**";
    if (candidate.passOn !== "yes") {
      inFile = `no: ${lower(PASS_ON_WORDS[candidate.passOn])} (BL3)${candidate.unwantedWhy ? `. The licence apart: ${lower(candidate.unwantedWhy)}` : ""}`;
    } else if (!candidate.wanted) {
      inFile = `no: ${lower(candidate.unwantedWhy)}`;
    }
    return [
      candidate.name,
      candidate.purpose,
      candidate.licence,
      PASS_ON_WORDS[candidate.passOn],
      inFile,
      candidate.questions === null ? "not worked out: the list is not taken" : candidate.questions.join(", "),
    ];
  }),
);

// ---------- Section 3.4: what was measured ----------

const measured = JSON.parse(readFileSync(join(here, "measured.json"), "utf8"));
const NAMES = { "peter-lowe": "Peter Lowe's list", "easylist-cookie": "EasyList Cookie List", "adguard-base": "AdGuard Base filter, in the copy without EasyList" };
const nameOf = (id) => NAMES[id] ?? byId(id).name;
const firstLists = measured.lists.filter((list) => list.first);
const sum = (lists, field) => lists.reduce((total, list) => total + list[field], 0);

section("Section 3.4: the lists, counted");
table(
  ["List", "Bytes", "Lines", "Rules that stop a request", "Rules that let one go", "Rules that stop and name a copy", "Rules of kinds that are not used", "Lines of conditions", "Licence line in its header"],
  measured.lists.map((list) => [
    `${nameOf(list.id)}${list.first ? "" : " (not in the first file)"}`,
    number(list.bytes),
    number(list.lines),
    number(list.stop),
    number(list.allow),
    number(list.standIn),
    number(list.copyOnly + list.changed + list.policy + list.otherChange + list.hide + list.script + list.html),
    number(list.conditions),
    list.licenceLine ? `\`${list.licenceLine}\`` : "none",
  ]),
);
console.log("");
const filters = measured.lists.find((list) => list.id === "ublock-filters");
const lowe = measured.peterLowe;
console.log(
  `The six lists of the first file together: ${number(measured.firstFile.bytes)} bytes, and ${number(measured.firstFile.gzip)} bytes packed with gzip, which is ${(measured.firstFile.bytes / measured.firstFile.gzip).toFixed(1)} times less. ` +
    `Of their ${number(sum(firstLists, "lines"))} lines, ${number(sum(firstLists, "stop") + sum(firstLists, "allow") + sum(firstLists, "standIn"))} are rules of the kinds the first version uses. ` +
    `The lines of conditions in uBlock filters: ${number(filters.ifs)} that begin \`!#if\`, ${number(filters.elses)} \`!#else\` and ${number(filters.endifs)} \`!#endif\`. ` +
    `Lines that ask for another file to be put in their place (\`!#include\`): ${sum(firstLists, "includes")} in the six lists, ${sum(measured.lists, "includes")} in all ten. ` +
    `Rules with the option \`webrtc\`, in all ten lists: ${sum(measured.lists, "webrtc")}. ` +
    `Hosts in Peter Lowe's list: ${number(lowe.hosts)}, of which ${number(lowe.alreadyStopped)} (${Math.round((100 * lowe.alreadyStopped) / lowe.hosts)} in 100) are already stopped, for every kind of request, by a rule of the six lists that names the host or a host above it.`,
);
check(JSON.stringify(firstLists.map((list) => list.id)) === JSON.stringify(FIRST_FILE), "the lists that were measured as the first file are not the lists of BL4");
check(measured.firstFile.bytes === sum(firstLists, "bytes"), "the bytes of the first file do not add up");
check(measured.firstFile.gzip * 8 < LIMITS.file && measured.firstFile.gzip * 10 > LIMITS.file, "the limit of BC1 is not about nine times the first file");
check(measured.firstFile.bytes * 10 < LIMITS.unpacked && measured.firstFile.bytes * 12 > LIMITS.unpacked, "the limit of BC3 is not about eleven times the lists");
check(measured.firstFile.gzip > 1.8e6 && measured.firstFile.gzip < 1.95e6 && measured.firstFile.bytes > 5.95e6 && measured.firstFile.bytes < 6.1e6, "the first file is no longer about 6.0 MB, and about 1.9 MB packed, as the document says");
check(sum(measured.lists, "webrtc") === 0, "a list has a rule with the option webrtc: BQ9 has to be read again");
check(sum(firstLists, "includes") === 0, "one of the six lists asks for another file: BK5 has to be read again");
check(filters.ifs === filters.endifs && filters.conditions === filters.ifs + filters.elses + filters.endifs, "the lines of conditions do not add up");
check(lowe.alreadyStopped * 2 < lowe.hosts && lowe.alreadyStopped * 2.2 > lowe.hosts, "it is no longer nearly half of Peter Lowe's hosts that the six lists stop");

// ---------- Section 3.5: what a release may hold ----------

section("Section 3.5: what a release's lists file may hold");
const ANSWERED = [
  ["None", new Set()],
  ["Questions 2, 3, 4 and 9", new Set([2, 3, 4, 9])],
  ["Questions 1, 2, 3, 4 and 9", new Set([1, 2, 3, 4, 9])],
  ["All nine", new Set([1, 2, 3, 4, 5, 6, 7, 8, 9])],
];
table(
  ["Answered in writing", "Lists the file may hold", "Lists it may not hold yet", "May a release with a blocker go out?"],
  ANSWERED.map(([name, answered]) => {
    const first = CANDIDATES.filter((candidate) => inFirstFile(candidate).in);
    const may = first.filter((candidate) => releaseMayHold(candidate, answered).may);
    const mayNot = first.filter((candidate) => !releaseMayHold(candidate, answered).may);
    return [
      name,
      may.length ? may.map((candidate) => candidate.name).join("; ") : "none",
      mayNot.length ? mayNot.map((candidate) => candidate.name).join("; ") : "none",
      may.length === 0 ? "no: there is no list to block with (BL5)" : mayNot.length ? "yes, with those lists alone" : "yes",
    ];
  }),
);
const all = new Set([1, 2, 3, 4, 5, 6, 7, 8, 9]);
check(CANDIDATES.filter((candidate) => inFirstFile(candidate).in).every((candidate) => !releaseMayHold(candidate, new Set()).may), "a list may ship with no question answered");
check(FIRST_FILE.every((id) => releaseMayHold(byId(id), new Set([1, 2, 3, 4, 9])).may), "the six lists may not ship although their questions are answered");
check(!releaseMayHold(byId("peter-lowe"), all).may, "a list whose licence is not stated may ship once questions are answered: BL3 comes first");
check(!releaseMayHold({ ...byId("adguard-base"), wanted: true }, all).may, "a list whose questions were not worked out may ship (BL5)");
check(CANDIDATES.every((candidate) => inFirstFile(candidate).in === (candidate.passOn === "yes" && candidate.wanted)), "BL3 and BL4 are not what decides the first file");
check(CANDIDATES.filter((candidate) => candidate.passOn !== "yes").every((candidate) => candidate.questions.length > 0), "a list that is not clear has no question for the legal counsel");
check(FIRST_FILE.every((id) => byId(id).questions.length > 0), "a list of the first file has no question for the legal counsel");
for (const passOn of Object.keys(PASS_ON_WORDS).filter((word) => word !== "yes")) {
  check(!inFirstFile({ passOn, wanted: true, questions: [] }).in, `a wanted list whose licence is "${passOn}" is in the file (BL3)`);
}

// ---------- Section 4: the modes ----------

section("Section 4: the two modes");
table(["Protection mode", "Lists the blocker reads", "Kinds of rule it uses", "Requests it is asked about"], MODES.map((mode) => [mode, listsFor(mode).map((id) => byId(id).name).join("; ") + "; the makers' own list", "those of section 5.2", "those of section 9"]));
check(JSON.stringify(listsFor(MODES[0])) === JSON.stringify(listsFor(MODES[1])), "the two modes read different lists (BL6)");

// ---------- Section 5.2: kinds of rule ----------

section("Section 5.2: the kinds of rule");
table(
  ["A rule that says", "For example", "Used in the first version?", "What the blocker answers", "Why"],
  KINDS_OF_RULE.map((kind) => [kind.what, kind.example || "", kind.used === true ? "yes" : kind.used === "half" ? "the stop, not the copy" : "no", kind.answer, kind.why]),
);

// ---------- The example lists (made up) ----------

const EASYLIST = `[Adblock Plus 2.0]
! Title: EasyList
! Licence: https://easylist.to/pages/licence.html
||ads.example^
||banners.example^$third-party
@@||ads.example/player.js
##.ad-banner
`;
const UBLOCK = `! Title: uBlock filters
! License: https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE
||tracker.example^$script,redirect=noop.js
||tracker.example/pixel.gif$image,redirect-rule=1x1.gif
||metrics.example^$removeparam=id
||widgets.example^$script,domain=news.example
@@||ads.example/forced.js
||ads.example/forced.js$important
news.example##+js(set-constant, ads, false)
!#include another-list.txt
!#if env_mobile
||mobile-only.example^
!#else
||not-mobile.example^
!#endif
!#if env_firefox || env_chromium
||two-names.example^
!#else
||other-names.example^
!#endif
||old.example^
||old.example^$badfilter
||later.example^$some-option-of-2031
`;
const OWN = `! Title: The makers' own list
! Licence: https://mozilla.org/MPL/2.0/
! The name below is one of the two on which the examples of the lists file are tried (BF5).
||stopped.lists-check.invalid^
! #9999 (a made-up issue): the player of shop.example needs this file
@@||ads.example/needed.js
`;
const LISTS = [
  { id: "easylist", name: "EasyList", publisher: "The EasyList authors (https://easylist.to/)", licence: "GNU General Public License version 3 or later, or Creative Commons Attribution-ShareAlike 3.0 Unported or later", licence_at: "https://easylist.to/pages/licence.html", source: "https://easylist.to/easylist/easylist.txt", fetched: "2027-03-02T04:00:12Z", text: EASYLIST },
  { id: "ublock-filters", name: "uBlock filters", publisher: "The uBlock Origin project (https://github.com/uBlockOrigin/uAssets)", licence: "GNU General Public License version 3", licence_at: "https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE", source: "https://ublockorigin.github.io/uAssets/filters/filters.min.txt", fetched: "2027-02-27T04:00:15Z", text: UBLOCK },
  { id: "own", name: "The makers' own list", publisher: "The makers of this browser", licence: "Mozilla Public License 2.0", licence_at: "https://mozilla.org/MPL/2.0/", source: "the browser's repository", fetched: "2027-03-02T04:00:00Z", text: OWN },
];
const EXAMPLES = [
  { address: "https://stopped.lists-check.invalid/a.js", for: "script", page: "https://example.org/", answer: "stop" },
  { address: "https://let-go.lists-check.invalid/a.js", for: "script", page: "https://example.org/", answer: "let go" },
  { address: "https://example.org/style.css", for: "stylesheet", page: "https://example.org/", answer: "let go" },
];
const DATE = "2027-03-02";
const file = (changes = {}, options = {}) => buildFile({ date: DATE, lists: LISTS, examples: EXAMPLES, ...changes }, options);
const good = file();
const named = (bytes, date = DATE) => ({ length: bytes.length, sha256: sha256(bytes), date });

// ---------- Section 5.3: questions, answered ----------

section("Section 5.3: rules at work");
const blocker = buildBlocker(LISTS.map((list) => list.text));
const QUESTIONS = [
  ["https://ads.example/a.js", "script", "https://news.example/", "stop", "A rule that stops: `||ads.example^`"],
  ["https://ads.example/player.js", "script", "https://news.example/", "let go", "A rule that lets go: `@@||ads.example/player.js`"],
  ["https://ads.example/needed.js", "script", "https://shop.example/", "let go", "A rule of the makers' own list lets it go (BL7)"],
  ["https://ads.example/forced.js", "script", "https://news.example/", "stop", "A rule lets it go, and a rule with `$important` puts the stop beyond that"],
  ["https://banners.example/b.png", "image", "https://news.example/", "stop", "`||banners.example^$third-party`, asked for by another site"],
  ["https://banners.example/b.png", "image", "https://banners.example/", "let go", "The same rule; the page is of the same site"],
  ["https://widgets.example/w.js", "script", "https://news.example/", "stop", "`||widgets.example^$script,domain=news.example`, on a page of that site"],
  ["https://widgets.example/w.js", "script", "https://shop.example/", "let go", "The same rule; the page is of another site than the rule names"],
  ["https://tracker.example/t.js", "script", "https://news.example/", "stop", "A rule that stops and names a copy: the stop is used, and no copy is given (BK3)"],
  ["https://tracker.example/pixel.gif", "image", "https://news.example/", "let go", "A rule with `redirect-rule` only names a copy for a request that another rule stops, and none does; the rule above is for scripts"],
  ["https://metrics.example/m?id=7", "xhr", "https://news.example/", "let go", "A rule that would change the address is not used (BK3); the request goes out unchanged"],
  ["https://mobile-only.example/x.js", "script", "https://news.example/", "let go", "The rule stands under a condition that does not hold (BK4)"],
  ["https://not-mobile.example/x.js", "script", "https://news.example/", "stop", "The rule stands after the `!#else` of that condition, and so is used (BK4)"],
  ["https://two-names.example/x.js", "script", "https://news.example/", "let go", "The rule stands under a condition that this model cannot read (BK4)"],
  ["https://other-names.example/x.js", "script", "https://news.example/", "let go", "The rule stands after the `!#else` of that condition: neither side of a condition that cannot be read is used (BK4)"],
  ["https://old.example/x.js", "script", "https://news.example/", "let go", "The rule was withdrawn by `$badfilter`"],
  ["https://later.example/x.js", "script", "https://news.example/", "let go", "The rule has an option this version cannot read, and is skipped (BK2)"],
  ["https://example.org/app.js", "script", "https://example.org/", "let go", "No rule names it"],
  ["stun:stun.ads.example:3478", "other", "https://news.example/", "let go", "A call's server, by its own address: the model's blocker, like the assumed library, answers only for addresses that begin with `http` or `ws`"],
  ["https://stun.ads.example/", "other", "https://news.example/", "stop", "The same server, asked about by its host (BQ9): `||ads.example^`"],
];
table(
  ["The page asks for", "As", "The page is", "The blocker answers", "Why"],
  QUESTIONS.map(([address, as, page, expected, why]) => {
    const answer = blocker.ask({ address, for: as, page });
    check(answer === expected, `section 5.3: ${address} from ${page} is "${answer}", expected "${expected}"`);
    return [`\`${address}\``, as, `\`${page}\``, answer, why];
  }),
);
const read = readRules(UBLOCK);
check(read.skipped.underCondition === 3 && read.skipped.notUsed === 3 && read.skipped.notRead === 1 && read.skipped.includes === 1, `the example list is not read as section 5.3 says: ${JSON.stringify(read.skipped)}`);
check(ownListProblems(OWN).length === 0, `the makers' own list of the example: ${ownListProblems(OWN).join("; ")}`);
check(ownListProblems("||ads.example^\n").length === 1, "a rule of the makers' own list that stops a real host is not found (BL7)");
check(ownListProblems("@@||ads.example/x.js\n").length === 1, "a rule of the makers' own list that names no issue is not found (BL7)");
check(ownListProblems("! #12 a made-up issue\n@@||ads.example/player.js$badfilter\n").length === 1, "a rule of the makers' own list that withdraws a rule which lets go is not found (BL7)");
check(ownListProblems("! #12 a made-up issue\n||ads.example^$badfilter\n").length === 0, "the makers' own list may not withdraw a rule that stops (BL7)");

// ---------- Section 6.2: the file ----------

section("Section 6.2: the start of a lists file");
{
  const contents = { format: 1, date: DATE, lists: LISTS.map((list) => ({ id: list.id, name: list.name, publisher: list.publisher, licence: list.licence, licence_at: list.licence_at, source: list.source, fetched: list.fetched, length: Buffer.byteLength(list.text), sha256: sha256(Buffer.from(list.text)) })), examples: EXAMPLES };
  console.log(FIRST_LINE);
  console.log(JSON.stringify(contents, null, 2));
  console.log(EASYLIST.split("\n").slice(0, 4).join("\n"));
  console.log("... the rest of EasyList, then the other lists, each as it was fetched ...");
}
check(checkFile(good, { named: named(good) }).used, "the lists file of the example is not used");
check(JSON.stringify(checkFile(good, { named: named(good) }).texts) === JSON.stringify(LISTS.map((list) => list.text)), "a list does not come out of the file as it went in (BF3)");

// ---------- Section 7.2: files, worked ----------

section("Section 7.2: files, worked");
const big = Buffer.alloc(LIMITS.file + 1);
const bomb = gzipSync(Buffer.alloc(LIMITS.unpacked + 1), { level: 9 });
const changed = Buffer.from(good);
changed[changed.length - 9] ^= 1;
const many = Array.from({ length: LIMITS.lists + 1 }, (_, i) => ({ ...LISTS[2], id: `list-${i}` }));
const FILES = [
  ["The lists file of the example, as the index names it", good, {}, null],
  ["The same, with an entry in its table of contents that this version does not know", file({}, { tamper: (contents) => { contents.note = "an entry of a later year"; } }), {}, null],
  ["The file of the example, cut short by one byte", good.subarray(0, good.length - 1), { named: named(good) }, "BC1"],
  ["The same length, with one byte changed", changed, { named: named(good) }, "BC2"],
  ["A file of 16 MiB and one byte", big, {}, "BC1", "larger"],
  ["The lists and the table of contents, not packed", file({}, { pack: false }), {}, "BC3"],
  ["A small file that unpacks to more than 64 MiB", bomb, {}, "BC3", "larger"],
  ["A file that begins `blocker-lists 2`", file({}, { firstLine: "blocker-lists 2" }), {}, "BC4", "does not know"],
  ["A packed file of some other kind", gzipSync(Buffer.from("PK\u0003\u0004 not a lists file\n")), {}, "BC4", "does not begin"],
  ["A table of contents that is cut off in the middle", gzipSync(Buffer.from(`${FIRST_LINE}\n{"format":1,"date":"2027-03-02","lists":[{"id":"easy\n`)), {}, "BC5", "cannot be read"],
  ["A table of contents with 33 lists", file({ lists: many }), {}, "BC5", "too few or too many"],
  ["An example that names no page", file({ examples: [...EXAMPLES, { address: "https://example.org/a.js", for: "script", answer: "let go" }] }), {}, "BC5", "cannot be read"],
  ["A table of contents that says 3 March where the index says 2 March", file({ date: "2027-03-03" }), {}, "BC5", "date"],
  ["A table of contents whose lengths are one byte out", file({}, { tamper: (contents) => { contents.lists[2].length += 1; } }), {}, "BC5", "do not fit"],
  ["A list that is not the one its table of contents names", file({}, { tamper: (contents) => { contents.lists[1].sha256 = contents.lists[0].sha256; } }), {}, "BC5", "is not the one"],
  ["Something after the last list", file({}, { tamper: (contents, bodies) => { bodies.push(Buffer.from("||added-later.example^\n")); } }), {}, "BC5", "do not fit"],
  ["A list with no licence in the table of contents", file({ lists: LISTS.map((list, i) => (i === 1 ? { ...list, licence: "" } : list)) }), {}, "BC6", "lacks"],
  ["A list that is not text", file({}, { tamper: (contents, bodies) => { bodies[1] = Buffer.from([0xff, 0xfe, 0x00, 0x41]); contents.lists[1].length = 4; contents.lists[1].sha256 = sha256(bodies[1]); } }), {}, "BC6", "not text"],
  ["The first list is not text, and the second is not the one the table of contents names", file({}, { tamper: (contents, bodies) => { bodies[0] = Buffer.from([0xff, 0xfe, 0x00, 0x41]); contents.lists[0].length = 4; contents.lists[0].sha256 = sha256(bodies[0]); contents.lists[1].sha256 = contents.lists[2].sha256; } }), {}, "BC5", "is not the one"],
  ["A good file of 2 March, while the blocker has lists of 9 March", good, { inUse: "2027-03-09" }, "BC7"],
  ["A file whose own example says that `https://example.org/style.css` is stopped", file({ examples: [...EXAMPLES.slice(0, 2), { ...EXAMPLES[2], answer: "stop" }] }), {}, "BC8", "comes out wrong"],
  ["A file in which a new rule stops `https://example.org/style.css`", file({ lists: [{ ...LISTS[0], text: `${EASYLIST}||example.org^\n` }, ...LISTS.slice(1)] }), {}, "BC8", "comes out wrong"],
  ["A file whose lists hold comments only", file({ lists: LISTS.map((list) => ({ ...list, text: "! nothing\n" })) }), {}, "BC8", "no rule"],
  ["A file with no examples", file({ examples: [] }), {}, "BC8", "no example of each"],
];
table(
  ["#", "The browser is handed", "Used", "Why"],
  FILES.map(([what, bytes, context, expected, whyHas], i) => {
    const result = checkFile(bytes, { named: context.named ?? named(bytes), inUse: context.inUse ?? null });
    check((result.rule ?? null) === expected, `section 7.2, row ${i + 1}: stopped at ${result.rule}, expected ${expected}`);
    if (whyHas) check(result.why.includes(whyHas), `section 7.2, row ${i + 1}: "${result.why}"`);
    return [String(i + 1), what, result.used ? "yes" : "no", result.used ? "Every check passed" : result.why.replace(/^./, (c) => c.toUpperCase())];
  }),
);

// ---------- Section 7.3: at a start ----------

section("Section 7.3: at a start");
const STARTS = [
  ["A new profile", null, { passes: true, date: "2027-03-02" }, "the file inside the browser"],
  ["Lists of 9 March were fetched", { passes: true, date: "2027-03-09" }, { passes: true, date: "2027-03-02" }, "the file in the profile"],
  ["The browser was updated; the new version holds lists of 20 March", { passes: true, date: "2027-03-09" }, { passes: true, date: "2027-03-20" }, "the file inside the browser"],
  ["The file in the profile is damaged", { passes: false, date: "2027-03-09" }, { passes: true, date: "2027-03-02" }, "the file inside the browser"],
  ["The file inside the browser is damaged", { passes: true, date: "2027-03-09" }, { passes: false, date: "2027-03-02" }, "the file in the profile"],
  ["Both are damaged", { passes: false, date: "2027-03-09" }, { passes: false, date: "2027-03-02" }, "none"],
  ["A new profile, and the file inside the browser is damaged", null, { passes: false, date: "2027-03-02" }, "none"],
];
table(
  ["The state", "The file in the profile", "The file inside the browser", "The blocker reads", "Blocking"],
  STARTS.map(([what, profile, builtIn, expected]) => {
    const result = atStart({ profile, builtIn });
    check(result.which === expected, `section 7.3: "${what}" reads ${result.which}, expected ${expected}`);
    const say = (entry) => (entry ? `of ${entry.date}; ${entry.passes ? "passes" : "fails a check"}` : "none");
    return [what, say(profile), say(builtIn), result.which === "none" ? "none" : `${result.which}, of ${result.date}`, result.blocking];
  }),
);

// ---------- Section 7.4: before a file is fetched ----------

section("Section 7.4: before a file is fetched");
const HELD = { date: "2027-03-02", sha256: sha256(good) };
const INDEXES = [
  ["The file the browser holds", { length: good.length, sha256: HELD.sha256, date: "2027-03-02" }, new Set(), false],
  ["Another file, of 9 March", { length: 1900000, sha256: "a".repeat(64), date: "2027-03-09" }, new Set(), true],
  ["Another file of the same day", { length: 1900000, sha256: "b".repeat(64), date: "2027-03-02" }, new Set(), true],
  ["A file of 20 MiB", { length: 20 * 1024 * 1024, sha256: "c".repeat(64), date: "2027-03-09" }, new Set(), false],
  ["A file of 1 March", { length: 1900000, sha256: "d".repeat(64), date: "2027-03-01" }, new Set(), false],
  ["A file that arrived once as the index names it, and failed a later check", { length: 1900000, sha256: "e".repeat(64), date: "2027-03-09" }, new Set(["e".repeat(64)]), false],
];
table(
  ["The index names", "Fetched?", "Why"],
  INDEXES.map(([what, index, unusable, expected]) => {
    const result = worthFetching(index, { held: HELD, unusable });
    check(result.fetch === expected, `section 7.4: "${what}" is ${result.fetch ? "" : "not "}fetched`);
    return [what, result.fetch ? "yes" : "no", result.why.replace(/^./, (c) => c.toUpperCase())];
  }),
);

// ---------- Section 8.3: the job, worked ----------

section("Section 8.3: the job, worked");
const ROWS = [
  { id: "easylist", name: "EasyList", licence: "as section 3.2 has it", licenceLine: "https://easylist.to/pages/licence.html", stated: "the page as it was read", cleared: true },
  { id: "easyprivacy", name: "EasyPrivacy", licence: "as section 3.2 has it", licenceLine: "https://easylist.to/pages/licence.html", stated: "the page as it was read", cleared: true },
  { id: "ublock-filters", name: "uBlock filters", licence: "as section 3.2 has it", licenceLine: "https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE", stated: "the file as it was read", cleared: true },
];
const body = (n, extra = "") => `${"||host.example^\n".repeat(n)}${extra}`;
const yesterday = {
  lists: [
    { id: "easylist", text: body(100) },
    { id: "easyprivacy", text: body(80) },
    { id: "ublock-filters", text: body(60) },
  ],
};
const rowOf = (id) => ROWS.find((row) => row.id === id);
const came = (id, text, over = {}) => ({ https: true, title: rowOf(id).name, licenceLine: rowOf(id).licenceLine, stated: rowOf(id).stated, text, ...over });
const same = { easylist: came("easylist", body(100)), easyprivacy: came("easyprivacy", body(80)), "ublock-filters": came("ublock-filters", body(60)) };
yesterday.sha256 = runJob({ rows: ROWS, fetched: same, previous: { lists: yesterday.lists, sha256: "" } }).sha256;
const keeps = (texts) => !texts.some((text) => text.includes("||example.org^"));
const bad = "||example.org^\n";
const notCleared = ROWS.map((row) => ({ ...row, cleared: false }));
const DAYS = [
  ["Every list came, and two have changed", { ...same, easylist: came("easylist", body(101)), easyprivacy: came("easyprivacy", body(82)) }, {}, ["today", "today", "today"], true],
  ["Every list came, and none has changed", same, {}, ["today", "today", "today"], false],
  ["EasyPrivacy could not be fetched; EasyList has changed", { ...same, easylist: came("easylist", body(101)), easyprivacy: { failed: true } }, {}, ["today", "the last good copy", "today"], true],
  ["A changed uBlock filters came from an address that begins `http:`", { ...same, "ublock-filters": came("ublock-filters", body(61), { https: false }) }, {}, ["today", "today", "the last good copy"], false],
  ["The header of a changed uBlock filters names another licence", { ...same, "ublock-filters": came("ublock-filters", body(61), { licenceLine: "https://example.org/another-licence" }) }, {}, ["today", "today", "the last good copy"], false],
  ["The licence file of the uBlock Origin project is no longer the one that was read", { ...same, "ublock-filters": came("ublock-filters", body(61), { stated: "another text" }) }, {}, ["today", "today", "the last good copy"], false],
  ["The header of a changed EasyPrivacy says \"Title: EasyList\"", { ...same, easyprivacy: came("easyprivacy", body(81), { title: "EasyList" }) }, {}, ["today", "the last good copy", "today"], false],
  ["EasyList came with 40 rules where its last good copy has 100", { ...same, easylist: came("easylist", body(40)) }, {}, ["the last good copy", "today", "today"], false],
  ["EasyList came three times as long as its last good copy", { ...same, easylist: came("easylist", body(300)) }, {}, ["the last good copy", "today", "today"], false],
  ["A new rule of EasyList stops `https://example.org/style.css`, which the job expects to be let go; EasyPrivacy has changed", { ...same, easylist: came("easylist", body(100, bad)), easyprivacy: came("easyprivacy", body(82)) }, {}, ["the last good copy", "today", "today"], true],
  ["EasyList and EasyPrivacy each came with such a rule; uBlock filters has changed", { easylist: came("easylist", body(100, bad)), easyprivacy: came("easyprivacy", body(80, bad)), "ublock-filters": came("ublock-filters", body(61)) }, {}, ["the last good copy", "the last good copy", "today"], true],
  ["The job's requests have gained `https://example.org/style.css`, which the last good copy of EasyList stops as well; EasyPrivacy has changed", { ...same, easylist: came("easylist", body(100, bad)), easyprivacy: came("easyprivacy", body(82)) }, { previous: { lists: [{ id: "easylist", text: body(100, bad) }, ...yesterday.lists.slice(1)], sha256: "another" } }, ["today", "today", "today"], false],
  ["The row of EasyPrivacy is not cleared", same, { rows: ROWS.map((row) => (row.id === "easyprivacy" ? { ...row, cleared: false } : row)) }, ["today", "not fetched", "today"], true],
  ["No list has changed; the name of EasyList's licence in its row was corrected by pull request", same, { rows: ROWS.map((row) => (row.id === "easylist" ? { ...row, licence: "as section 3.2 now has it" } : row)) }, ["today", "today", "today"], true],
  ["No row is cleared", same, { rows: notCleared }, ["not fetched", "not fetched", "not fetched"], false],
  ["The run for test builds, with no row cleared", same, { rows: notCleared, forTests: true, previous: { lists: [], sha256: "none" } }, ["today", "today", "today"], true],
];
table(
  ["#", "The run", "EasyList", "EasyPrivacy", "uBlock filters", "A new lists file?"],
  DAYS.map(([what, fetched, options, expected, publishes], i) => {
    const result = runJob({ rows: ROWS, fetched, previous: yesterday, keeps, ...options });
    check(JSON.stringify(result.lists.map((list) => list.from)) === JSON.stringify(expected), `section 8.3, row ${i + 1}: ${result.lists.map((list) => list.from).join(", ")}`);
    check(result.publish.new === publishes, `section 8.3, row ${i + 1}: publishes ${result.publish.new}, expected ${publishes}`);
    const say = (list) => (list.from === "today" ? "today's" : `${list.from}: ${list.why}`);
    return [String(i + 1), what, ...result.lists.map(say), result.publish.new ? `yes: ${result.publish.why}` : `no: ${result.publish.why}`];
  }),
);
console.log("");
console.log(`A list in its thirteenth day of being held is "${heldReport(13)}"; on the fourteenth it is "${heldReport(14)}".`);
check(JOB.shrink === 0.5 && JOB.grow === 2 && JOB.heldDays === 14, "the bounds of BJ5 and BJ7 are not those the document names");
check(runJob({ rows: notCleared, fetched: same, previous: { lists: [], sha256: "none" }, keeps, forTests: true }).publish.why.includes("no host"), "the file for test builds is not said to be one (BJ2)");
{
  // each of two new copies is right alone, and the two together are wrong
  const apart = (texts) => !(texts.some((text) => text.includes("||one.example^")) && texts.some((text) => text.includes("||two.example^")));
  const result = runJob({ rows: ROWS, fetched: { ...same, easylist: came("easylist", body(100, "||one.example^\n")), easyprivacy: came("easyprivacy", body(80, "||two.example^\n")) }, previous: yesterday, keeps: apart });
  check(!result.publish.new && result.publish.why.includes("together"), "two copies that are wrong only together are published (BJ6)");
}
check(heldReport(13).includes("are told") && heldReport(14).includes("a person decides"), "a held list becomes a person's decision on another day than the fourteenth (BJ7)");

// ---------- Section 9.2: the requests of section 3.5 ----------

section("Section 9.2: the requests the engine adds");
table(
  ["What the engine asks for", "Is the blocker asked?", "As", "With which page", "If the answer is \"stop\"", "Does a stop count on the site button?", "The engine today"],
  REQUESTS.map((request) => [
    request.what,
    request.asked === "own" ? "yes, a question of its own" : request.asked === "with" ? "with the request it belongs to: one question for both" : "no",
    request.as,
    request.page,
    request.stopped,
    COUNTED_WORDS[request.counted],
    request.today,
  ]),
);
{
  // The rows are those of section 3.5 of own-requests.md, one for one.
  const own = readFileSync(join(here, "../../own-requests.md"), "utf8");
  const part = own.slice(own.indexOf("### 3.5 "), own.indexOf("### 3.6 "));
  const rows = part
    .split("\n")
    .filter((line) => line.startsWith("| ") && !line.startsWith("| ---") && !line.startsWith("| What the engine"))
    .map((line) => line.split(" | ")[0].slice(2));
  check(rows.length === REQUESTS.length, `section 3.5 of own-requests.md has ${rows.length} rows, this model ${REQUESTS.length}`);
  rows.forEach((row, i) => check(REQUESTS[i] && REQUESTS[i].ownRequestsRow === row, `row ${i + 1} of section 3.5 of own-requests.md is "${row}"`));
  check(REQUESTS.every((request) => request.asked !== "never"), "a request of section 3.5 goes out without the blocker having been asked");
  check(REQUESTS.filter((request) => request.asked === "with").map((request) => request.id).join() === "preflight", "the preflight, and it alone, goes by the answer to another request (BQ4)");
}

section("Section 9.3: other requests");
table(["Request", "Is the blocker asked?", "Settled in"], OTHER_REQUESTS.map((request) => [request.what, request.asked === "own" ? "yes" : "no", request.where]));

// ---------- Section 9.4: worked ----------

section("Section 9.4: the engine's additions, worked");
const WORKED = [
  ["A script in the page's text, which the lists stop: read ahead, then asked for by the page", [{ request: "read-ahead", answer: "stop" }, { request: "page", answer: "stop" }], {}, [2, 0, 1, 1]],
  ["The same script, which the lists let go", [{ request: "read-ahead", answer: "let go" }, { request: "page", answer: "let go", fromKept: true }], {}, [2, 1, 0, 0]],
  ["A script's request to another site that needs a preflight, let go", [{ request: "page", answer: "let go", needsPreflight: true }], {}, [1, 2, 0, 0]],
  ["The same request, stopped", [{ request: "page", answer: "stop", needsPreflight: true }], {}, [1, 0, 1, 1]],
  ["`/favicon.ico` of a site whose icon the lists stop", [{ request: "favicon", answer: "stop" }], {}, [1, 0, 1, 1]],
  ["A file marked `preload` and then used by the page; the lists stop it", [{ request: "link", answer: "stop" }, { request: "page", answer: "stop" }], {}, [2, 0, 2, 2]],
  ["A report to an address that the lists stop", [{ request: "report", answer: "stop" }], {}, [1, 0, 1, 1]],
  ["A kept copy is used and refreshed in the background; the lists let it go", [{ request: "page", answer: "let go", fromKept: true }, { request: "refresh", answer: "let go" }], {}, [2, 1, 0, 0]],
  ["The same, and newer lists that stop the address were put to use in between", [{ request: "page", answer: "let go", fromKept: true }, { request: "refresh", answer: "stop" }], {}, [2, 0, 0, 0]],
  ["A request that was let go is redirected to an address the lists stop", [{ request: "page", answer: "let go" }, { request: "redirect", answer: "stop" }], {}, [2, 1, 1, 1]],
  ["A service worker asks for a stopped address between visits", [{ request: "service-worker", answer: "stop" }], {}, [1, 0, 0, 1]],
  ["A call's server on a host that the lists stop outright", [{ request: "call", answer: "stop" }], {}, [1, 0, 1, 1]],
  ["A page sends its tab to an address on a host that the lists stop outright", [{ request: "document", answer: "stop" }], {}, [0, 1, 0, 0]],
  ["Blocking is off for the site: a file read ahead, a report, and a script's request with its preflight", [{ request: "read-ahead", answer: "stop" }, { request: "report", answer: "stop" }, { request: "page", answer: "stop", needsPreflight: true }], { blockingOnForSite: false }, [0, 4, 0, 0]],
];
table(
  ["#", "What happens", "Times the blocker is asked", "Requests that go out", "Blocked on this page", "Added to the total of all tabs"],
  WORKED.map(([what, steps, settings, expected], i) => {
    const result = work(steps, settings);
    const counted = count(result.events); // the site button's own counting
    const got = [result.asked, result.sent, counted.onThisPage, counted.total];
    check(JSON.stringify(got) === JSON.stringify(expected), `section 9.4, row ${i + 1}: ${got.join(", ")}, expected ${expected.join(", ")}`);
    return [String(i + 1), what, ...got.map(String)];
  }),
);
{
  // BQ8: nothing goes out for a stop, whatever the engine added.
  for (const request of REQUESTS) {
    const result = work([{ request: request.id, answer: "stop", needsPreflight: true }]);
    check(result.sent === 0, `a stopped ${request.id} still sends something`);
  }
  // BQ2: with blocking on, no request of section 3.5 goes out before the blocker was asked about it or about the request it belongs to.
  for (const request of REQUESTS.filter((entry) => entry.asked === "own")) {
    check(work([{ request: request.id, answer: "let go" }]).asked === 1, `${request.id} goes out without a question`);
  }
}

// ---------- Section 3.6: what the licences page shows ----------

section("Section 3.6: what the licences page shows");
{
  const result = checkFile(good, { named: named(good) });
  for (const list of result.lists) {
    console.log(`${list.name}`);
    console.log(`  By ${list.publisher}.`);
    console.log(`  Licence: ${list.licence} (${list.licence_at})`);
    console.log(`  From ${list.source}, as it was on ${list.fetched.slice(0, 10)}. In this browser unchanged.`);
  }
  check(result.lists.length === LISTS.length && result.lists.every((list) => list.licence && list.publisher && list.source), "the licences page lacks a line for a list");
}

// ---------- Check ----------

section("Check");
console.log(`${CANDIDATES.length} candidate lists; ${FIRST_FILE.length} in the first lists file; ${CANDIDATES.filter((candidate) => candidate.passOn === "yes").length} whose publisher states a licence that lets others pass them on; ${CANDIDATES.filter((candidate) => candidate.passOn !== "yes").length} left out because that is not clear.`);
console.log(`${KINDS_OF_RULE.length} kinds of rule, ${KINDS_OF_RULE.filter((kind) => kind.used === true).length} used in full.`);
console.log(`${QUESTIONS.length} questions; ${FILES.length} files; ${STARTS.length} starts; ${INDEXES.length} files named by an index; ${DAYS.length} runs of the job; ${REQUESTS.length} requests of section 3.5; ${WORKED.length} worked.`);
if (problems.length === 0) {
  console.log("All checks passed.");
} else {
  for (const problem of problems) console.log(`PROBLEM: ${problem}`);
  process.exitCode = 1;
}
