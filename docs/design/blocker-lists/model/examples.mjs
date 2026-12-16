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
import { gunzipSync, gzipSync } from "node:zlib";

import { count } from "../../ux/site-button/model/model.mjs";
import {
  ANSWERED_TODAY,
  BUILT_TODAY,
  CANDIDATES,
  COUNTED_WORDS,
  FIRST_FILE,
  FIRST_LINE,
  JOB,
  KEEP,
  KINDS_OF_RULE,
  LICENCE_IDS,
  LICENCE_TEXT,
  LIMITS,
  MODES,
  NOTICE_PARAGRAPHS,
  NOTICE_WIDTH,
  NOTICE_WORDS,
  OTHER_REQUESTS,
  PAGE_WORDS,
  PASS_ON_WORDS,
  REQUESTS,
  atStart,
  buildBlocker,
  buildFile,
  buildNotices,
  checkFile,
  fieldTerms,
  fileKeptUntil,
  heldReport,
  inFirstFile,
  licencesPage,
  listsFor,
  ownListProblems,
  readRules,
  recordKeptUntil,
  releaseMayHold,
  releaseProblems,
  runJob,
  work,
  worthFetching,
  wrap,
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
// (changed after the legal review) the licence text, as it was measured
check(measured.licenceText.url === LICENCE_TEXT.address && measured.licenceText.bytes === LICENCE_TEXT.bytes && measured.licenceText.sha256 === LICENCE_TEXT.sha256, "the licence text that was measured is not the one the model expects (BJ8)");
check(measured.licenceText.bytes === 35149 && measured.licenceText.gzip === 12091, "the licence text is no longer 35,149 bytes, and 12,091 packed, as the document says");

// ---------- Section 3.5: what a release may hold ----------

section("Section 3.5: what a release's lists file may hold");
const all = new Set([1, 2, 3, 4, 5, 6, 7, 8, 9]);
const ANSWERED = [
  ["None", new Set(), false],
  ["Questions 2, 3, 4 and 9", new Set([2, 3, 4, 9]), true],
  ["Questions 1, 2, 3, 4 and 9", new Set([1, 2, 3, 4, 9]), true],
  ["All nine", all, false],
  ["All nine", all, true],
];
table(
  ["Answered in writing", "What the answers ask for", "Lists the file may hold", "Lists it may not hold yet", "May a release with a blocker go out?"],
  ANSWERED.map(([name, answered, built]) => {
    const first = CANDIDATES.filter((candidate) => inFirstFile(candidate).in);
    const may = first.filter((candidate) => releaseMayHold(candidate, answered, built).may);
    const mayNot = first.filter((candidate) => !releaseMayHold(candidate, answered, built).may);
    return [
      name,
      built ? "built" : "not built",
      may.length ? may.map((candidate) => candidate.name).join("; ") : "none",
      mayNot.length ? mayNot.map((candidate) => candidate.name).join("; ") : "none",
      may.length === 0 ? (answered.size === 9 && !built ? "no: there is no list to block with, since the things the answers ask for are not built (BL5)" : "no: there is no list to block with (BL5)") : mayNot.length ? "yes, with those lists alone" : "yes",
    ];
  }),
);
check(CANDIDATES.filter((candidate) => inFirstFile(candidate).in).every((candidate) => !releaseMayHold(candidate, new Set(), true).may), "a list may ship with no question answered");
check(FIRST_FILE.every((id) => releaseMayHold(byId(id), new Set([1, 2, 3, 4, 9]), true).may), "the six lists may not ship although their questions are answered and the things the answers ask for are built");
check(FIRST_FILE.every((id) => !releaseMayHold(byId(id), all, false).may && !releaseMayHold(byId(id), all, undefined).may), "a list may ship although the things the answers ask for are not built (BL5)");
check(ANSWERED_TODAY.size === 9 && BUILT_TODAY === false && FIRST_FILE.every((id) => !releaseMayHold(byId(id), ANSWERED_TODAY, BUILT_TODAY).may), "today is not what section 3.5 says: every question answered, nothing built, and no list that may ship");
check(JSON.stringify(ANSWERED.map(([, answered, built]) => FIRST_FILE.filter((id) => releaseMayHold(byId(id), answered, built).may).length)) === "[0,4,6,0,6]", "the rows of section 3.5 do not hold 0, 4, 6, 0 and 6 lists");
check(!releaseMayHold(byId("peter-lowe"), all, true).may, "a list whose licence is not stated may ship once questions are answered: BL3 comes first");
check(!releaseMayHold({ ...byId("adguard-base"), wanted: true }, all, true).may, "a list whose questions were not worked out may ship (BL5)");
// (second round) BL5, with more than one value and every question in turn
for (const value of ["yes", "not yet", 1, null, {}, undefined, false]) check(!releaseMayHold(byId("easylist"), all, value).may, `a list may ship with "built" given as ${JSON.stringify(value)} (BL5)`);
for (const id of FIRST_FILE) {
  for (const question of byId(id).questions) {
    check(!releaseMayHold(byId(id), new Set([...all].filter((n) => n !== question)), true).may, `${id} may ship with its question ${question} open (BL5)`);
  }
}
check(!releaseMayHold({ ...byId("easylist"), wanted: false }, all, true).may, "a list that was not taken may ship (BL4, BL5)");
check([...ANSWERED_TODAY].join() === "1,2,3,4,5,6,7,8,9", "the questions answered today are not the nine of section 12");
check(releaseMayHold(byId("easylist"), new Set([2, 3, 4, 9]), true).why === "no: question 1 of section 12 is not answered in writing (BL5)" && releaseMayHold(byId("easylist"), new Set([1]), true).why === "no: questions 2, 3, 4, 9 of section 12 are not answered in writing (BL5)", "the reason why a list may not ship does not name its open questions, and those alone (BL5)");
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
||pictures.example^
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
! #9998 (a made-up issue): withdraws a rule of EasyList (GPL-3.0-or-later OR CC-BY-SA-3.0), which took the pictures out of shop.example
||pictures.example^$badfilter
`;
// (changed after the legal review) each list has its copyright line and where its files are;
// EasyList has the address of its second licence. The words PLACEHOLDER stand where a value
// is the owner's to give.
const LISTS = [
  { id: "easylist", name: "EasyList", publisher: "The EasyList authors (https://easylist.to/)", copyright: "Copyright (c) The EasyList authors (https://easylist.to/)", licence: "GNU General Public License version 3 or later, or Creative Commons Attribution-ShareAlike 3.0 Unported or later, at your choice", licence_at: "https://easylist.to/pages/licence.html", second_licence_at: "https://creativecommons.org/licenses/by-sa/3.0/", source: "https://easylist.to/easylist/easylist.txt", files_at: "https://github.com/easylist/easylist", fetched: "2027-03-02T04:00:12Z", text: EASYLIST },
  { id: "ublock-filters", name: "uBlock filters", publisher: "The uBlock Origin project (https://github.com/uBlockOrigin/uAssets)", copyright: "Copyright (c) The uBlock Origin project and the contributors to its lists (https://github.com/uBlockOrigin/uAssets)", licence: "GNU General Public License version 3", licence_at: "https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE", source: "https://ublockorigin.github.io/uAssets/filters/filters.min.txt", files_at: "https://github.com/uBlockOrigin/uAssets", fetched: "2027-02-27T04:00:15Z", text: UBLOCK },
  { id: "own", name: "The makers' own list", publisher: "The makers of this browser", copyright: "Copyright (c) PLACEHOLDER: the registered name of the makers", licence: "Mozilla Public License 2.0", licence_at: "https://mozilla.org/MPL/2.0/", source: "the browser's repository", files_at: "PLACEHOLDER: the address of the repository", fetched: "2027-03-02T04:00:00Z", text: OWN },
];
// A stand-in of one line for the licence text, so that the drawings stay short and the
// folder holds no copy of the text. The job and the release check of the examples are
// handed the stand-in, with its own length and SHA-256 as the expected ones.
const STAND_IN = Buffer.from(`[A stand-in of one line for the text of the ${LICENCE_TEXT.name}, which is ${LICENCE_TEXT.bytes.toLocaleString("en-GB")} bytes long.]\n`, "utf8");
const EXPECTED = { ...LICENCE_TEXT, bytes: STAND_IN.length, sha256: createHash("sha256").update(STAND_IN).digest("hex") };
const NOTICES = buildNotices(LISTS, STAND_IN, { expected: EXPECTED });
const EXAMPLES = [
  { address: "https://stopped.lists-check.invalid/a.js", for: "script", page: "https://example.org/", answer: "stop" },
  { address: "https://let-go.lists-check.invalid/a.js", for: "script", page: "https://example.org/", answer: "let go" },
  { address: "https://example.org/style.css", for: "stylesheet", page: "https://example.org/", answer: "let go" },
];
const DATE = "2027-03-02";
const file = (changes = {}, options = {}) => buildFile({ date: DATE, lists: LISTS, examples: EXAMPLES, notices: NOTICES, ...changes }, options);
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
  ["https://pictures.example/p.png", "image", "https://shop.example/", "let go", "A rule of EasyList stops it, and the makers' own list withdraws that rule and says which list it comes from (BL7)"],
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
const OTHERS = LISTS.filter((list) => list.id !== "own").map((list) => list.name);
check(ownListProblems(OWN, OTHERS).length === 0, `the makers' own list of the example: ${ownListProblems(OWN, OTHERS).join("; ")}`);
check(buildBlocker([EASYLIST]).ask({ address: "https://pictures.example/p.png", for: "image", page: "https://shop.example/" }) === "stop", "the rule that the makers' own list withdraws is not in EasyList, or does not stop");
check(ownListProblems("||ads.example^\n").length === 1, "a rule of the makers' own list that stops a real host is not found (BL7)");
check(ownListProblems("@@||ads.example/x.js\n").length === 1, "a rule of the makers' own list that names no issue is not found (BL7)");
check(ownListProblems("! #12 a made-up issue: withdraws a rule of EasyList (GPL-3.0-or-later OR CC-BY-SA-3.0)\n@@||ads.example/player.js$badfilter\n", ["EasyList"]).length === 1, "a rule of the makers' own list that withdraws a rule which lets go is not found (BL7)");
check(ownListProblems("! #12 a made-up issue: withdraws a rule of EasyList (GPL-3.0-or-later OR CC-BY-SA-3.0)\n||ads.example^$badfilter\n", OTHERS).length === 0, "the makers' own list may not withdraw a rule that stops (BL7)");
// (changed after the legal review) a rule that withdraws another says which list that one comes from
check(ownListProblems("! #12 a made-up issue\n||ads.example^$badfilter\n", OTHERS).length === 1, "a rule of the makers' own list that withdraws a rule and does not say where it comes from is not found (BL7)");
check(ownListProblems("! #12 a made-up issue: withdraws a rule of Some other list (GPL-3.0-only)\n||ads.example^$badfilter\n", OTHERS).length === 1, "a rule of the makers' own list that names a list which is not in the file is not found (BL7)");
check(ownListProblems("! #12 a made-up issue: withdraws a rule of EasyList\n||ads.example^$badfilter\n", OTHERS).length === 1, "a rule of the makers' own list that names a list without its licence is not found (BL7)");
// (second round) BL7, with more than one list, place and spelling
const WITHDRAWS = "! #12 a made-up issue: withdraws a rule of EasyList (GPL-3.0-or-later OR CC-BY-SA-3.0)\n||ads.example^$badfilter\n";
check(ownListProblems(`${WITHDRAWS}! #13 a made-up issue\n||banners.example^$badfilter\n`, OTHERS).length === 1, "a rule that withdraws another may lean on the comment of an earlier rule (BL7)");
check(ownListProblems(WITHDRAWS.replace("EasyList (GPL-3.0-or-later OR CC-BY-SA-3.0)", "uBlock filters – Privacy (GPL-3.0-only)"), OTHERS).length === 1, "a list that is not in the file is taken for one whose name it begins with (BL7)");
check(ownListProblems(WITHDRAWS.replace("EasyList (GPL-3.0-or-later OR CC-BY-SA-3.0)", "uBlock filters (GPL-3.0-only)"), OTHERS).length === 0, "only the first list of the file may be named for a withdrawn rule (BL7)");
check(ownListProblems(WITHDRAWS).length === 1 && ownListProblems(WITHDRAWS, []).length === 1, "with no other list in the file, a rule is withdrawn without a list of the file being named (BL7)");
check(ownListProblems(WITHDRAWS.replace("EasyList", "EASYLIST"), OTHERS).length === 1, "the list a withdrawn rule comes from may be named in other letters (BL7)");
check(ownListProblems(WITHDRAWS.replace("(GPL-3.0-or-later OR CC-BY-SA-3.0)", "()"), OTHERS).length === 1, "the list a withdrawn rule comes from may be named with empty brackets (BL7)");
{
  const both = ownListProblems("! #12 a made-up issue\n@@||ads.example/x.js$badfilter\n", OTHERS).join();
  check(both.includes("withdraws a rule that lets a request go") && both.includes("does not say which list"), "a rule that withdraws a rule which lets go is not found for both of its faults (BL7)");
}
check(ownListProblems(WITHDRAWS.replace("^$badfilter", "^$script,badfilter"), OTHERS).length === 0, "a rule that withdraws with another option before `badfilter` is not read as one (BL7)");

// ---------- Section 6.2: the file ----------

section("Section 6.2: the start of a lists file");
const noticeText = NOTICES.subarray(0, NOTICES.length - STAND_IN.length).toString("utf8");
{
  // The drawing is made from the file itself: its first two lines, and what follows them.
  const unpacked = gunzipSync(good);
  const firstEnd = unpacked.indexOf(10);
  const secondEnd = unpacked.indexOf(10, firstEnd + 1);
  const contents = JSON.parse(unpacked.subarray(firstEnd + 1, secondEnd).toString("utf8"));
  console.log(unpacked.subarray(0, firstEnd).toString("utf8"));
  console.log(JSON.stringify(contents, null, 2));
  const after = unpacked.subarray(secondEnd + 1).toString("utf8");
  console.log(after.split("\n").slice(0, 3).join("\n"));
  console.log("... the rest of the notices (section 6.3), which end with the licence text ...");
  const lists = unpacked.subarray(secondEnd + 1 + contents.notices.length).toString("utf8");
  console.log(lists.split("\n").slice(0, 4).join("\n"));
  console.log("... the rest of EasyList, then the other lists, each as it was fetched ...");
  check(unpacked.subarray(0, firstEnd).toString("utf8") === FIRST_LINE && lists === LISTS.map((list) => list.text).join(""), "the file is not its first line, its table of contents, the notices and then the lists (BF2)");
  check(unpacked.subarray(secondEnd + 1, secondEnd + 1 + contents.notices.length).equals(NOTICES) && contents.notices.sha256 === sha256(NOTICES), "the notices do not stand between the table of contents and the lists, or the table does not name them (BF2, BF4)");
  check(Object.keys(contents).join() === "format,date,notices,lists,examples", `the table of contents holds: ${Object.keys(contents).join()}`);
  check(Object.keys(contents.lists[0]).join() === "id,name,publisher,copyright,licence,licence_at,second_licence_at,source,files_at,fetched,length,sha256" && Object.keys(contents.lists[1]).join() === "id,name,publisher,copyright,licence,licence_at,source,files_at,fetched,length,sha256", "the entry of a list in the table of contents is not what BF4 says");
}
check(checkFile(good, { named: named(good) }).used, "the lists file of the example is not used");
check(JSON.stringify(checkFile(good, { named: named(good) }).texts) === JSON.stringify(LISTS.map((list) => list.text)), "a list does not come out of the file as it went in (BF3)");
check(checkFile(good, { named: named(good) }).notices === NOTICES.toString("utf8"), "the notices do not come out of the file as they went in");

// ---------- Section 6.3: the notices (new after the legal review) ----------

section("Section 6.3: the notices of the example");
console.log(noticeText.trimEnd());
console.log("");
console.log(`[here follows the text of the ${LICENCE_TEXT.name}, whole and unchanged: ${number(LICENCE_TEXT.bytes)} bytes]`);
{
  const without = (id) => LISTS.filter((list) => list.id !== id);
  const fails = (rows, text = STAND_IN) => {
    try {
      buildNotices(rows, text, { expected: EXPECTED });
      return false;
    } catch {
      return true;
    }
  };
  check(NOTICES.subarray(NOTICES.length - STAND_IN.length).equals(STAND_IN) && noticeText.trimEnd().endsWith(NOTICE_WORDS.divider), "the notices do not end with the dividing line and then the licence text (BF2)");
  check(NOTICE_WIDTH === 78 && noticeText.split("\n").every((line) => line.length <= 78 || !line.trim().includes(" ")), "a line of the notices is longer than 78 characters");
  check(noticeText.split("\n").filter((line) => line.length > 60).length > 20, "the lines of the notices are not filled to their width");
  check(LISTS.flatMap((list) => [list.licence_at, list.source, list.second_licence_at, list.files_at]).filter((value) => value && value.startsWith("https:")).every((address) => noticeText.split("\n").some((line) => line.includes(address))), "an address in the notices is cut in two");
  check(noticeText.startsWith(`${NOTICE_WORDS.title}\n`) && NOTICE_WORDS.opening.every((paragraph) => noticeText.replace(/\n/g, " ").includes(paragraph)), "the notices do not begin with the fixed words");
  for (const list of LISTS) {
    const paragraph = noticeText.slice(noticeText.indexOf(`\n${list.name}\n`)).split("\n\n")[0].replace(/\n {2}/g, " ");
    check(noticeText.includes(`\n${list.name}\n  Copyright (c) `) && [list.copyright, list.licence_at, list.files_at].every((value) => paragraph.includes(value)), `the notices lack the copyright line, the licence's address or the files of ${list.id} (BJ8)`);
    if (list.id !== "own") check(paragraph.includes(`Copied unchanged from: ${list.source}`), `the notices do not say where ${list.id} was copied from (BJ8)`);
  }
  check(noticeText.includes(LISTS[0].second_licence_at), "the notices lack the address of EasyList's second licence (BJ8)");
  const alone = buildNotices(without("easylist"), STAND_IN, { expected: EXPECTED }).toString("utf8");
  check(!alone.includes("EasyList\n") && !alone.includes("Creative Commons") && alone.includes("uBlock filters\n"), "a list that is not in the file has a paragraph in the notices, or its second licence is named (BJ8)");
  check(buildNotices(LISTS, STAND_IN, { expected: EXPECTED }).equals(NOTICES), "the same rows do not give the same notices twice (BJ8)");
  const flat = noticeText.replace(/\n */g, " ");
  for (const words of ["exactly as its publisher put it out", "Each list is a separate work under its own licence.", "They do not apply to the browser, which is a separate work under the Mozilla Public License 2.0.", "You may copy each list and pass it on, changed or unchanged, as its licence allows.", "limits what those licences allow.", "The lists come WITHOUT ANY WARRANTY, to the extent permitted by applicable law;", "See sections 15 and 16 of the GNU General Public License below.", "have nothing to do with this browser and have not approved it.", "Licensed, at your choice, under the GNU General Public License, version 3 or any later version, or under the Creative Commons Attribution-ShareAlike 3.0 Unported licence or any later version.", "That is the form in which its publisher puts the list out for blockers.", "The GNU General Public License, version 3: at the end of these notices."]) {
    check(flat.includes(words), `the notices do not say: ${words}`);
  }
  // (second round) lines: a word longer than a line, and letters of more than one byte
  check(wrap("x".repeat(80), "  ").length === 1 && wrap(`see https://example.org/${"a".repeat(70)}`).map((line) => line.length).join() === "3,90", "a word that is longer than a line is cut, or leaves an empty line before it (BJ8)");
  check(wrap(Array(20).fill("–––").join(" ")).map((line) => line.length).join() === "75,3", "the width of a line of the notices is not counted in characters (BJ8)");
  // (second round) every row, every value, and more than one way of lacking it
  const throws = (make) => {
    try {
      make();
      return false;
    } catch {
      return true;
    }
  };
  check(throws(() => buildNotices(LISTS, STAND_IN)) && !throws(() => buildNotices(LISTS, STAND_IN, { expected: EXPECTED })), "with no expected text named, any licence text is taken (BJ8)");
  for (const [i, list] of LISTS.entries()) {
    for (const field of ["name", "publisher", "copyright", "licence_at", "source", "files_at"]) {
      for (const value of ["", undefined, null, 5]) {
        check(throws(() => buildNotices(LISTS.map((row, j) => (j === i ? { ...row, [field]: value } : row)), STAND_IN, { expected: EXPECTED })), `notices are written although the row of ${list.id} has ${JSON.stringify(value)} as its ${field} (BJ8)`);
      }
    }
  }
  for (const value of ["", undefined, null, "not an address", "ftp://example.org/licence"]) {
    check(throws(() => buildNotices(LISTS.map((row) => (row.id === "easylist" ? { ...row, second_licence_at: value } : row)), STAND_IN, { expected: EXPECTED })), `notices are written although EasyList's second licence is at ${JSON.stringify(value)} (BJ8)`);
  }
  check(buildNotices([LISTS[2]], STAND_IN, { expected: EXPECTED }).subarray(-STAND_IN.length).equals(STAND_IN) && buildNotices([LISTS[1]], STAND_IN, { expected: EXPECTED }).subarray(-STAND_IN.length).equals(STAND_IN), "notices for one list alone do not end with the licence text (BJ8)");
  check(fails(LISTS, Buffer.concat([STAND_IN, Buffer.from(" ")])) && fails(LISTS, STAND_IN.subarray(1)) && fails(LISTS, Buffer.from(STAND_IN.toString("utf8").replace("stand-in", "stand-up"))), "notices are written with a licence text that is not the expected one (BJ8)");
  check(fails(LISTS.map((list) => (list.id === "easylist" ? { ...list, copyright: "" } : list))) && fails(LISTS.map((list) => (list.id === "ublock-filters" ? { ...list, files_at: undefined } : list))) && fails(LISTS.map((list) => (list.id === "easylist" ? { ...list, second_licence_at: undefined } : list))), "notices are written for a row that lacks its copyright line, its files or its second licence (BJ2, BJ8)");
  check(fails([...LISTS, { ...LISTS[1], id: "another", name: "Another list", publisher: "A publisher with no paragraph" }]), "notices are written for a publisher that the fixed words do not know (BJ8)");
  check(Object.keys(NOTICE_PARAGRAPHS).length === 3 && [...new Set(LISTS.map((list) => list.publisher))].every((publisher) => NOTICE_PARAGRAPHS[publisher]), "the fixed words do not have one form of paragraph for each of the three publishers");
  check(noticeText.includes("PLACEHOLDER: an address for such questions.") && (noticeText.match(/PLACEHOLDER/g) ?? []).length === 3, "the notices of the example do not hold three placeholders");
}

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
  ["The table of contents, the notices and the lists, not packed", file({}, { pack: false }), {}, "BC3"],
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
  // (changed after the legal review) rows 25 to 29
  ["A file as it was before the notices were added: its table of contents names none, and the lists follow it", file({}, { tamper: (contents, bodies, parts) => { delete contents.notices; parts.notices = Buffer.alloc(0); } }), {}, "BC5", "names no notices"],
  ["A file whose notices have one word changed, at the same length", file({}, { tamper: (contents, bodies, parts) => { parts.notices = Buffer.from(parts.notices.toString("utf8").replace("WITHOUT ANY WARRANTY", "without any warranty"), "utf8"); } }), {}, "BC5", "notices are not those"],
  ["A file whose table of contents gives the notices one byte too many", file({}, { tamper: (contents) => { contents.notices.length += 1; } }), {}, "BC5", "notices are not those"],
  ["Notices that are not text", file({}, { tamper: (contents, bodies, parts) => { parts.notices = Buffer.from([0xff, 0xfe, 0x00, 0x41]); contents.notices = { length: 4, sha256: sha256(parts.notices) }; } }), {}, "BC6", "notices are not text"],
  ["A list with no copyright line in the table of contents", file({ lists: LISTS.map((list, i) => (i === 1 ? { ...list, copyright: "" } : list)) }), {}, "BC6", "lacks"],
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

{
  // (changed after the legal review) three more files, which are checks and not rows
  const why = (bytes) => checkFile(bytes, { named: named(bytes) }).why;
  check(why(file({}, { tamper: (contents) => { contents.notices.length = 10 ** 6; } })).includes("do not fit"), "notices that would run past the end of the file are read (BC5)");
  check(why(file({ lists: LISTS.map((list, i) => (i === 0 ? { ...list, files_at: "" } : list)) })).includes("lacks"), "a list of which the table of contents does not say where its files are is used (BC6)");
  check(why(file({ lists: LISTS.map((list, i) => (i === 0 ? { ...list, second_licence_at: "not an address" } : list)) })).includes("lacks"), "a list whose second licence has no address is used (BC6)");
  check(checkFile(file({ lists: LISTS.map((list, i) => (i === 0 ? { ...list, second_licence_at: undefined } : list)) }), { named: named(file({ lists: LISTS.map((list, i) => (i === 0 ? { ...list, second_licence_at: undefined } : list)) })) }).used, "a list with no second licence is not used");
  check(why(file({}, { tamper: (contents) => { contents.notices = { length: 0, sha256: sha256(Buffer.alloc(0)) }; } })).includes("names no notices"), "a file whose notices are empty is read (BC5)");
  // (second round) every entry that has to be shown, on every list, lacking in three ways
  const tried = (changes, options) => {
    const bytes = file(changes, options);
    return checkFile(bytes, { named: named(bytes) });
  };
  for (const [i, list] of LISTS.entries()) {
    for (const field of ["name", "publisher", "copyright", "licence", "licence_at", "source", "files_at"]) {
      for (const value of ["", undefined, 5]) {
        const result = tried({}, { tamper: (contents) => { if (value === undefined) delete contents.lists[i][field]; else contents.lists[i][field] = value; } });
        check(result.rule === "BC6" && result.why.includes(`the list ${list.id} lacks`), `a list is used although the entry ${field} of ${list.id} is ${value === undefined ? "missing" : JSON.stringify(value)} (BC6)`);
      }
    }
    for (const value of ["", null, 5, "not an address", "javascript:alert(1)", "ftp://example.org/licence"]) {
      check(tried({}, { tamper: (contents) => { contents.lists[i].second_licence_at = value; } }).rule === "BC6", `${list.id} is used although its second licence is at ${JSON.stringify(value)} (BC6)`);
    }
  }
  {
    // a second licence on a list that is not the first, and two of them
    const moved = [LISTS[1], LISTS[0], LISTS[2]];
    const two = [LISTS[0], { ...LISTS[1], second_licence_at: "https://code.example/a-second-licence" }, LISTS[2]];
    const seconds = (lists) => tried({ lists }).lists.map((entry) => entry.second_licence_at ?? "none").join();
    check(seconds(moved) === `none,${LISTS[0].second_licence_at},none` && seconds(two) === `${LISTS[0].second_licence_at},https://code.example/a-second-licence,none`, "the table of contents does not give each list its own second licence, and no other (BF4)");
    // a name with a letter of more than one byte, in the notices and in a list
    const dash = LISTS.map((list) => (list.id === "ublock-filters" ? { ...list, name: "uBlock filters – Privacy", text: list.text.replace("! Title: uBlock filters", "! Title: uBlock filters – Privacy") } : list));
    check(tried({ lists: dash, notices: buildNotices(dash, STAND_IN, { expected: EXPECTED }) }).used, "a file with a name that is not plain ASCII is not used: a length is counted in characters (BF4)");
  }
  // (second round) what may stand for the notices in the table of contents, and the order of the checks
  for (const value of [null, [], "x", 5, { length: 1.5, sha256: "x" }, { length: "12", sha256: "x" }, { length: true, sha256: "x" }, { length: 12 }]) {
    const result = tried({}, { tamper: (contents) => { contents.notices = value; } });
    check(result.rule === "BC5" && result.why.includes("names no notices"), `notices named as ${JSON.stringify(value)} are read (BC5)`);
  }
  check(tried({}, { tamper: (contents, bodies, parts) => { parts.notices = Buffer.from("x"); contents.notices = { length: 1, sha256: sha256(parts.notices) }; } }).used, "notices of one byte are refused, where the least is one byte (BC5)");
  check(tried({}, { tamper: (contents, bodies, parts) => { parts.notices = Buffer.concat([parts.notices, Buffer.from([0xff])]); contents.notices = { length: parts.notices.length, sha256: sha256(parts.notices) }; } }).why.includes("notices are not text"), "notices whose last byte is not text are used (BC6)");
  check(tried({}, { tamper: (contents, bodies, parts) => { parts.notices = Buffer.from([0xff, 0xfe]); contents.notices.length = 2; } }).why.includes("notices are not those"), "whether the notices are text is asked before the table of contents has been checked whole (BC5 before BC6)");
  check(tried({ lists: LISTS.map((list) => ({ ...list, text: "" })) }).rule === "BC8", "notices that end where the file ends are refused (BC5)");
  check(tried({ date: "2027-03-03" }, { tamper: (contents) => { delete contents.notices; } }).why.includes("names no notices"), "the date is compared before the notices are looked for (BC5)");
}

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
// (changed after the legal review) a row also has what the notices name: the publisher, the
// copyright line, where the licence is stated, a second licence's address where there is
// one, where the list is fetched from and where its files are; and, for a uBlock Origin
// list, the repository whose state is written down with each copy (BJ11).
const ROWS = [
  { id: "easylist", name: "EasyList", publisher: LISTS[0].publisher, copyright: LISTS[0].copyright, licence: "as section 3.2 has it", licence_at: LISTS[0].licence_at, second_licence_at: LISTS[0].second_licence_at, source: LISTS[0].source, files_at: LISTS[0].files_at, licenceLine: "https://easylist.to/pages/licence.html", stated: "the page as it was read", cleared: true },
  { id: "easyprivacy", name: "EasyPrivacy", publisher: LISTS[0].publisher, copyright: LISTS[0].copyright, licence: "as section 3.2 has it", licence_at: LISTS[0].licence_at, second_licence_at: LISTS[0].second_licence_at, source: "https://easylist.to/easylist/easyprivacy.txt", files_at: LISTS[0].files_at, licenceLine: "https://easylist.to/pages/licence.html", stated: "the page as it was read", cleared: true },
  { id: "ublock-filters", name: "uBlock filters", publisher: LISTS[1].publisher, copyright: LISTS[1].copyright, licence: "as section 3.2 has it", licence_at: LISTS[1].licence_at, source: LISTS[1].source, files_at: LISTS[1].files_at, stateOf: "uBlockOrigin/uAssets", licenceLine: "https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE", stated: "the file as it was read", cleared: true },
];
const REPOSITORIES = { "uBlockOrigin/uAssets": { updated: true }, "easylist/easylist": { updated: true } };
const job = (options) => runJob({ rows: ROWS, previous: yesterday, keeps, licenceText: STAND_IN, expected: EXPECTED, repositories: REPOSITORIES, ...options });
const body = (n, extra = "") => `${"||host.example^\n".repeat(n)}${extra}`;
const yesterday = {
  lists: [
    { id: "easylist", text: body(100) },
    { id: "easyprivacy", text: body(80) },
    { id: "ublock-filters", text: body(60), state: "commit 9f8e7d6 (made up)" },
  ],
};
const rowOf = (id) => ROWS.find((row) => row.id === id);
const came = (id, text, over = {}) => ({ https: true, title: rowOf(id).name, licenceLine: rowOf(id).licenceLine, stated: rowOf(id).stated, text, ...(rowOf(id).stateOf ? { repositoryState: "commit a1b2c3d (made up)" } : {}), ...over });
const same = { easylist: came("easylist", body(100)), easyprivacy: came("easyprivacy", body(80)), "ublock-filters": came("ublock-filters", body(60)) };
const keeps = (texts) => !texts.some((text) => text.includes("||example.org^"));
yesterday.sha256 = job({ fetched: same, previous: { lists: yesterday.lists, sha256: "" } }).sha256;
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
  // (changed after the legal review) rows 17 to 21
  ["No list has changed; the licence text that the job holds has lost its last line", same, { licenceText: STAND_IN.subarray(0, STAND_IN.length - 10) }, ["today", "today", "today"], false, "licence text"],
  ["A changed uBlock filters came, and the state of the project's repository could not be read", { ...same, "ublock-filters": came("ublock-filters", body(61), { repositoryState: null }) }, {}, ["today", "today", "the last good copy"], false, "nothing changed"],
  ["No list has changed; the copyright line of EasyList in its row was corrected by pull request", same, { rows: ROWS.map((row) => (row.id === "easylist" ? { ...row, copyright: "Copyright (c) The EasyList authors, corrected (https://easylist.to/)" } : row)) }, ["today", "today", "today"], true],
  ["EasyPrivacy has changed; the row of EasyList has lost its copyright line", { ...same, easyprivacy: came("easyprivacy", body(82)) }, { rows: ROWS.map((row) => (row.id === "easylist" ? { ...row, copyright: "" } : row)) }, ["today", "today", "today"], false, "lacks something"],
  ["Every list came, and two have changed; the job's copy of the EasyList repository could not be brought up to date", { ...same, easylist: came("easylist", body(101)), easyprivacy: came("easyprivacy", body(82)) }, { repositories: { ...REPOSITORIES, "easylist/easylist": { updated: false } } }, ["today", "today", "today"], true],
];
table(
  ["#", "The run", "EasyList", "EasyPrivacy", "uBlock filters", "A new lists file?"],
  DAYS.map(([what, fetched, options, expected, publishes, whyHas], i) => {
    const result = job({ fetched, ...options });
    check(JSON.stringify(result.lists.map((list) => list.from)) === JSON.stringify(expected), `section 8.3, row ${i + 1}: ${result.lists.map((list) => list.from).join(", ")}`);
    check(result.publish.new === publishes, `section 8.3, row ${i + 1}: publishes ${result.publish.new}, expected ${publishes}`);
    if (whyHas) check(result.publish.why.includes(whyHas), `section 8.3, row ${i + 1}: "${result.publish.why}"`);
    check((result.notices !== null) === publishes, `section 8.3, row ${i + 1}: notices are ${result.notices === null ? "not " : ""}handed on`);
    const say = (list) => (list.from === "today" ? "today's" : `${list.from}: ${list.why}`);
    const told = result.told.length ? `. The makers are told: ${result.told.join("; ")}` : "";
    return [String(i + 1), what, ...result.lists.map(say), (result.publish.new ? `yes: ${result.publish.why}` : `no: ${result.publish.why}`) + told];
  }),
);
console.log("");
console.log(`A list in its thirteenth day of being held is "${heldReport(13)}"; on the fourteenth it is "${heldReport(14)}".`);
check(JOB.shrink === 0.5 && JOB.grow === 2 && JOB.heldDays === 14, "the bounds of BJ5 and BJ7 are not those the document names");
check(job({ rows: notCleared, fetched: same, previous: { lists: [], sha256: "none" }, forTests: true }).publish.why.includes("no host"), "the file for test builds is not said to be one (BJ2)");
{
  // (changed after the legal review) BJ8 and BJ11: the notices of a run, and what is written down
  const changed = { ...same, easylist: came("easylist", body(101)), easyprivacy: came("easyprivacy", body(82)) };
  const run = job({ fetched: changed });
  const notices = run.notices.toString("utf8");
  check(ROWS.every((row) => notices.includes(`\n${row.name}\n  Copyright (c) `)) && notices.endsWith(STAND_IN.toString("utf8")), "the notices of a run lack a list's paragraph, or do not end with the licence text (BJ8)");
  const withoutOne = job({ fetched: changed, rows: ROWS.map((row) => (row.id === "easyprivacy" ? { ...row, cleared: false } : row)) }).notices.toString("utf8");
  check(!withoutOne.includes("\nEasyPrivacy\n") && withoutOne.includes("\nEasyList\n"), "a list that is not in the file has a paragraph in the notices (BJ8)");
  const ublockAlone = job({ fetched: changed, rows: ROWS.map((row) => (row.id === "ublock-filters" ? row : { ...row, cleared: false })) }).notices.toString("utf8");
  check(!ublockAlone.includes("Creative Commons") && ublockAlone.includes("\nuBlock filters\n"), "a file with the lists of the uBlock Origin project alone names a Creative Commons licence (BJ8)");
  check(job({ fetched: changed }).sha256 === run.sha256 && job({ fetched: changed }).notices.equals(run.notices), "the same lists and the same rows do not give the same file twice (BJ8)");
  check(job({ fetched: changed, licenceText: Buffer.concat([STAND_IN, Buffer.from("\n")]) }).publish.new === false && job({ fetched: changed, expected: LICENCE_TEXT }).publish.new === false, "a file is published with a licence text that is not the expected one (BJ8)");
  check(job({ fetched: same, rows: ROWS.map((row) => (row.id === "easylist" ? { ...row, files_at: "https://code.example/another-place" } : row)) }).publish.new && job({ fetched: same, rows: ROWS.map((row) => (row.id === "easylist" ? { ...row, second_licence_at: "https://code.example/a-second-licence" } : row)) }).publish.new, "a corrected address in a row does not reach the file (BJ8)");
  check(job({ fetched: { ...same, another: { ...came("ublock-filters", body(5)), title: "Another list" } }, rows: [...ROWS, { ...ROWS[2], id: "another", name: "Another list", publisher: "A publisher with no paragraph" }] }).publish.why.includes("no paragraph"), "a list whose publisher the fixed words do not know is published (BJ8)");
  const state = (result, id) => result.record.find((entry) => entry.id === id)?.state;
  check(state(run, "ublock-filters") === "commit a1b2c3d (made up)" && state(run, "easylist") === null, "the state of the repository is not written down with today's copy of a uBlock Origin list, and with no other (BJ11)");
  const held = job({ fetched: { ...changed, "ublock-filters": came("ublock-filters", body(61), { repositoryState: "" }) } });
  check(held.lists[2].from === "the last good copy" && state(held, "ublock-filters") === "commit 9f8e7d6 (made up)", "a copy whose repository state could not be read is taken, or the record does not keep the state of the copy that is passed on (BJ11)");
  check(run.record.length === 3 && run.record.every((entry) => /^[0-9a-f]{64}$/.test(entry.sha256)), "the record of a run does not hold the SHA-256 of each list (BJ9)");
  check(run.told.length === 0 && job({ fetched: changed, repositories: { "uBlockOrigin/uAssets": { updated: false }, "easylist/easylist": { updated: false } } }).told.length === 2, "the makers are not told that a copy of a repository could not be brought up to date (BJ11)");
  check(Object.keys(REPOSITORIES).join() === "uBlockOrigin/uAssets,easylist/easylist", "the job does not keep a copy of the two repositories (BJ11)");
  // (second round) the record and the telling, on runs that hold a list or publish nothing
  const shaOf = (text) => sha256(Buffer.from(text, "utf8"));
  check(run.record.every((entry) => entry.sha256 === shaOf(run.lists.find((list) => list.id === entry.id).text)), "the record does not hold the SHA-256 of each copy that is in the file (BJ9)");
  const oneHeld = job({ fetched: { ...changed, easyprivacy: { failed: true } } });
  check(oneHeld.record.map((entry) => entry.from).join() === "today,the last good copy,today" && state(oneHeld, "easyprivacy") === null && oneHeld.record[1].sha256 === shaOf(body(80)), "the record does not say which copy of a held list is in the file (BJ9, BJ11)");
  const putBack = job({ fetched: { ...same, "ublock-filters": came("ublock-filters", body(60, bad)) } });
  check(putBack.lists[2].from === "the last good copy" && state(putBack, "ublock-filters") === "commit 9f8e7d6 (made up)", "a copy that the job's own requests put back keeps the state of today's copy (BJ11)");
  check(state(job({ fetched: { ...changed, easylist: { ...came("easylist", body(101)), repositoryState: "commit zzz" } } }), "easylist") === null, "a state is written down for a list whose row names no repository (BJ11)");
  const noState = job({ fetched: { ...same, "ublock-filters": came("ublock-filters", body(60), { repositoryState: null }) } });
  check(noState.lists[2].from === "the last good copy" && state(noState, "ublock-filters") === "commit 9f8e7d6 (made up)", "an unchanged copy is taken although the state of the repository could not be read (BJ11)");
  const quiet = job({ fetched: same, repositories: { ...REPOSITORIES, "easylist/easylist": { updated: false } } });
  check(!quiet.publish.new && quiet.record.length === 3 && quiet.told.length === 1, "a run that publishes nothing writes nothing down, or tells nobody about a repository (BJ9, BJ11)");
  check(job({ fetched: changed, repositories: { "uBlockOrigin/uAssets": { updated: true }, "easylist/easylist": {} } }).told.length === 1, "a repository of which the run says nothing counts as brought up to date (BJ11)");
  check(!job({ fetched: changed, rows: [...ROWS, { ...ROWS[2], id: "new-list", name: "A new list" }] }).notices.toString("utf8").includes("\nA new list\n"), "a list that could not be fetched and has no last good copy has a paragraph in the notices (BJ8)");
  check(job({ fetched: same, rows: ROWS.map((row) => (row.id === "easylist" ? { ...row, licence_at: "https://easylist.to/pages/licence-moved.html" } : row)) }).publish.new && job({ fetched: same, rows: ROWS.map((row) => (row.id === "easylist" ? { ...row, source: "https://easylist.to/easylist/easylist-moved.txt" } : row)) }).publish.new, "a change that only the notices show does not make a new file (BJ8)");
  check(runJob({ rows: ROWS, fetched: changed, previous: yesterday, keeps, licenceText: STAND_IN, repositories: REPOSITORIES }).publish.new === false, "with no expected text named, the job takes any licence text (BJ8)");
  {
    const told = job({ fetched: changed, contact: "lists@example.org." }).notices.toString("utf8").replace(/\n/g, " ");
    check(told.includes("go to the makers of this browser at lists@example.org.") && !told.includes("PLACEHOLDER: an address"), "the job cannot be told where questions go (BJ8)");
  }
}
{
  // each of two new copies is right alone, and the two together are wrong
  const apart = (texts) => !(texts.some((text) => text.includes("||one.example^")) && texts.some((text) => text.includes("||two.example^")));
  const result = runJob({ rows: ROWS, fetched: { ...same, easylist: came("easylist", body(100, "||one.example^\n")), easyprivacy: came("easyprivacy", body(80, "||two.example^\n")) }, previous: yesterday, keeps: apart });
  check(!result.publish.new && result.publish.why.includes("together"), "two copies that are wrong only together are published (BJ6)");
}
check(heldReport(13).includes("are told") && heldReport(14).includes("a person decides"), "a held list becomes a person's decision on another day than the fourteenth (BJ7)");

// ---------- Section 8.4: what is kept (new after the legal review) ----------

section("Section 8.4: what is kept, worked");
const KEPT = [
  ["A lists file that was on the host until 9 March 2027, and inside no release", [{ until: "2027-03-09" }], "2030-03-09"],
  ["A lists file that was on the host until 9 March 2027, and inside a release that was offered until 1 June 2028", [{ until: "2027-03-09" }, { until: "2028-06-01" }], "2031-06-01"],
  ["A lists file that left the host on 9 March 2027, and is inside a release that is still offered", [{ until: "2027-03-09" }, { until: null }], null],
  ["The lists file that is on the host today", [{ until: null }], null],
  ["A lists file that was inside two releases, offered until 1 June 2028 and until 29 February 2028", [{ until: "2028-06-01" }, { until: "2028-02-29" }], "2031-06-01"],
  ["A lists file that was last offered on 29 February 2028", [{ until: "2028-02-29" }], "2031-03-01"],
];
table(
  ["What", "Kept"],
  [
    ...KEPT.map(([what, offers, expected]) => {
      const until = fileKeptUntil(offers);
      check(until === expected, `section 8.4: "${what}" is kept until ${until}, expected ${expected}`);
      return [what, until === null ? "for as long as it is offered, and three years after (BJ9)" : `until ${until}: three years after it was last offered (BJ9)`];
    }),
    ["The job's record of its run of 2 March 2027", `until ${recordKeptUntil("2027-03-02")}: ten years (BJ9)`],
  ],
);
check(KEEP.fileYears === 3 && KEEP.recordYears === 10 && recordKeptUntil("2027-03-02") === "2037-03-02", "the times of BJ9 are not three years and ten");
check(fileKeptUntil([{ until: "2027-03-09" }]) > "2027-03-09" && fileKeptUntil([{ until: null }, { until: "2020-01-01" }]) === null, "a file that is still offered somewhere may be thrown away (BJ9)");
{
  let threw = false;
  try {
    fileKeptUntil([]);
  } catch {
    threw = true;
  }
  check(threw, "a file that was offered nowhere may be thrown away at once (BJ9)");
}

// ---------- Section 10.1: the checks of a release (new after the legal review) ----------

section("Section 10.1: the checks of a release, worked");
let releaseRows = 0;
{
  // A release has no placeholder left: the values are made up.
  const RELEASE_LISTS = LISTS.map((list) => (list.id === "own" ? { ...list, copyright: "Copyright (c) The makers (a made-up name)", files_at: "https://code.example/browser" } : list));
  const releaseNotices = buildNotices(RELEASE_LISTS, STAND_IN, { expected: EXPECTED, contact: "lists@example.org." });
  const releaseFile = (changes = {}, options = {}) => buildFile({ date: DATE, lists: RELEASE_LISTS, examples: EXAMPLES, notices: releaseNotices, ...changes }, options);
  const lists = releaseFile();
  const program = Buffer.from("the program's own bytes, which are made up\n", "utf8");
  const CLEARED = LISTS.map((list) => ({ id: list.id, cleared: true }));
  const FIELD = "MPL-2.0 AND GPL-3.0-only AND (GPL-3.0-or-later OR CC-BY-SA-3.0)";
  const pkg = (bytes = lists, over = {}) => ({
    files: [
      { name: "browser", kind: "program", bytes: program },
      { name: "blocker-lists.gz", kind: "lists", bytes },
      { name: "licences/GPL-3.0.txt", kind: "licence-text", bytes: STAND_IN },
    ],
    licenceField: FIELD,
    components: [sha256(bytes)],
    named: named(bytes),
    ...over,
  });
  const noLicence = buildNotices(RELEASE_LISTS, STAND_IN, { expected: EXPECTED, contact: "lists@example.org." }).subarray(0, releaseNotices.length - STAND_IN.length);
  const RELEASES = [
    ["A release as it should be", pkg(), {}, null],
    ["The lists are built into the program, and the package has no lists file", pkg(lists, { files: [{ name: "browser", kind: "program", bytes: Buffer.concat([program, lists]) }, pkg().files[2]] }), {}, "file of its own"],
    ["The lists file is a file of its own, and the program holds a copy of EasyList as well", pkg(lists, { files: [{ name: "browser", kind: "program", bytes: Buffer.concat([program, Buffer.from(EASYLIST, "utf8")]) }, ...pkg().files.slice(1)] }), {}, "built into the program"],
    ["Beside the lists file lies a compiled copy of the lists", pkg(lists, { files: [...pkg().files, { name: "blocker-lists.compiled", kind: "compiled-lists", bytes: Buffer.from("made up") }] }), {}, "compiled copy"],
    ["The lists file is one from before the notices were added", pkg(releaseFile({}, { tamper: (contents, bodies, parts) => { delete contents.notices; parts.notices = Buffer.alloc(0); } })), {}, "names no notices"],
    ["The notices in the lists file stop before the licence text", pkg(releaseFile({ notices: noLicence })), {}, "do not end with the licence text"],
    ["The licence text among the package's licence texts has one byte changed", pkg(lists, { files: [...pkg().files.slice(0, 2), { name: "licences/GPL-3.0.txt", kind: "licence-text", bytes: Buffer.from(STAND_IN.toString("utf8").replace("stand-in", "stand-up")) }] }), {}, "licence text is not among"],
    ["The package's licence field says `MPL-2.0` and nothing else", pkg(lists, { licenceField: "MPL-2.0" }), {}, "licence field"],
    ["A package of a kind that has no licence field", pkg(lists, { licenceField: null }), {}, null],
    ["A lists file in which PLACEHOLDER still stands where the makers' name belongs", pkg(good), {}, "PLACEHOLDER"],
    ["The lists file that the job built for test builds: the row of uBlock filters is not cleared", pkg(), { rows: CLEARED.map((row) => (row.id === "ublock-filters" ? { ...row, cleared: false } : row)) }, "not cleared"],
    ["The SHA-256 of the lists file is not in the component list", pkg(lists, { components: [] }), {}, "component list"],
    ["The notices in the lists file have no paragraph for uBlock filters", pkg(releaseFile({ notices: buildNotices(RELEASE_LISTS.filter((list) => list.id !== "ublock-filters"), STAND_IN, { expected: EXPECTED, contact: "lists@example.org." }) })), {}, "no paragraph"],
  ];
  table(
    ["#", "The package", "May it go out?", "Why"],
    RELEASES.map(([what, built, options, expected], i) => {
      const found = releaseProblems(built, { rows: CLEARED, expected: EXPECTED, ...options });
      check(expected === null ? found.length === 0 : found.length > 0 && found.every((problem) => problem.includes(expected)), `section 10.1, row ${i + 1}: ${found.join("; ") || "nothing found"}`);
      return [String(i + 1), what, found.length ? "no" : "yes", found.length ? found.map((problem) => problem.replace(/^./, (c) => c.toUpperCase())).join("; ") : "Every check passed"];
    }),
  );
  check(releaseProblems(pkg(), { rows: CLEARED }).some((problem) => problem.includes("do not end with the licence text")), "the release check takes the stand-in for the licence text that is expected (BT7)");
  check(releaseProblems(pkg(releaseFile({ notices: buildNotices(RELEASE_LISTS, STAND_IN, { expected: EXPECTED }) })), { rows: CLEARED, expected: EXPECTED }).join() === "a PLACEHOLDER is left in the notices or in the table of contents (BT7)", "a PLACEHOLDER that is left in the notices alone passes (BT7)");
  check(releaseProblems(pkg(releaseFile({ lists: LISTS })), { rows: CLEARED, expected: EXPECTED }).some((problem) => problem.includes("PLACEHOLDER")), "a PLACEHOLDER that is left in the table of contents alone passes (BT7)");
  check(releaseProblems(pkg(lists, { files: pkg().files.slice(0, 2) }), { rows: CLEARED, expected: EXPECTED }).join().includes("licence text is not among"), "a package without the licence text among its licence texts passes (BT7)");
  check(releaseProblems(pkg(lists, { files: [{ name: "browser", kind: "program", bytes: Buffer.concat([program, lists]) }, ...pkg().files.slice(1)] }), { rows: CLEARED, expected: EXPECTED }).join().includes("built into the program"), "a program that holds the whole lists file beside the file of its own passes (BT7)");
  check(releaseProblems(pkg(lists, { files: [...pkg().files, { name: "blocker-lists-2.gz", kind: "lists", bytes: lists }] }), { rows: CLEARED, expected: EXPECTED }).join().includes("one file of its own"), "a package with two lists files passes (BT7)");
  // (second round) every list in turn, every place, and more than one value
  const found = (built, options = {}) => releaseProblems(built, { rows: CLEARED, expected: EXPECTED, ...options });
  check(found(pkg(lists, { named: named(good) })).join().includes("fails a check of section 7"), "the lists file need not be the one that the build wrote down (BT7)");
  for (const list of RELEASE_LISTS) {
    check(found(pkg(lists, { files: [pkg().files[0], { name: "helper", kind: "program", bytes: Buffer.concat([program, Buffer.from(list.text, "utf8")]) }, ...pkg().files.slice(1)] })).join().includes("built into the program"), `a second program that holds ${list.id} passes (BT7)`);
    check(found(pkg(), { rows: CLEARED.map((row) => (row.id === list.id ? { ...row, cleared: false } : row)) }).join().includes(`the list ${list.id} is in the file although its row is not cleared`), `${list.id} passes although its row is not cleared (BT7)`);
    check(found(pkg(), { rows: CLEARED.filter((row) => row.id !== list.id) }).join().includes(`the list ${list.id} is in the file`) && found(pkg(), { rows: CLEARED.map((row) => (row.id === list.id ? { id: row.id } : row)) }).join().includes(`the list ${list.id} is in the file`), `${list.id} passes although it has no row, or a row that does not say that it is cleared (BT7)`);
    const without = buildNotices(RELEASE_LISTS.filter((row) => row.id !== list.id), STAND_IN, { expected: EXPECTED, contact: "lists@example.org." });
    check(found(pkg(releaseFile({ notices: without }))).join().includes(`no paragraph for the list ${list.id}`), `notices without a paragraph for ${list.id} pass (BT7)`);
  }
  check(found(pkg(), { rows: [CLEARED[0], { id: "easyprivacy", cleared: false }, ...CLEARED.slice(1)] }).length === 0, "the row of a list is found by its place in the table and not by its short name (BT7)");
  check(found(pkg(lists, { files: [{ name: "blocker-lists.compiled", kind: "compiled-lists", bytes: Buffer.from("made up") }, ...pkg().files] })).join().includes("compiled copy"), "a compiled copy that is not the last file of the package passes (BT7)");
  {
    const other = RELEASE_LISTS.map((list) => (list.id === "own" ? { ...list, copyright: "Copyright (c) Somebody else (a made-up name)" } : list));
    check(found(pkg(releaseFile({ notices: buildNotices(other, STAND_IN, { expected: EXPECTED, contact: "lists@example.org." }) }))).join().includes("no paragraph for the list own"), "notices that give a list another copyright line than the table of contents pass (BT7)");
    const inFiles = RELEASE_LISTS.map((list) => (list.id === "own" ? { ...list, files_at: "PLACEHOLDER: the address of the repository" } : list));
    check(found(pkg(releaseFile({ lists: inFiles }))).join().includes("PLACEHOLDER"), "a PLACEHOLDER in the place of a list's files alone passes (BT7)");
    check(found(pkg(releaseFile({ notices: buildNotices(inFiles, STAND_IN, { expected: EXPECTED, contact: "lists@example.org." }) }))).join().includes("PLACEHOLDER"), "a PLACEHOLDER in a list's paragraph of the notices alone passes (BT7)");
  }
  check(found(pkg(lists, { files: [...pkg().files.slice(0, 2), { name: "licences/MPL-2.0.txt", kind: "licence-text", bytes: Buffer.from("a stand-in for another licence text\n") }, pkg().files[2]] })).length === 0, "a package with another licence text before the expected one fails (BT7)");
  check(found(pkg(lists, { files: [...pkg().files.slice(0, 2), { name: "GPL-3.0.txt", kind: "other", bytes: STAND_IN }] })).join().includes("licence text is not among"), "the licence text passes as a file that is not among the licence texts (BT7)");
  check(found(pkg(lists, { licenceField: "" })).length === 3, "an empty licence field passes (BT7)");
  check(found(pkg(releaseFile({ lists: RELEASE_LISTS.map((list) => (list.id === "ublock-filters" ? { ...list, licence: "Some other licence" } : list)) }))).join().includes("licence of the list ublock-filters"), "a list whose licence has no identifier passes (BT7)");
  check(JSON.stringify(LICENCE_IDS) === JSON.stringify({ [LISTS[0].licence]: "(GPL-3.0-or-later OR CC-BY-SA-3.0)", "GNU General Public License version 3": "GPL-3.0-only", "Mozilla Public License 2.0": "MPL-2.0" }), "the identifiers of the three licences are not those of section 10.1");
  for (const [field, id] of [["MPL-2.0 AND (GPL-3.0-or-later OR CC-BY-SA-3.0)", "ublock-filters"], ["MPL-2.0 AND GPL-3.0-only AND GPL-3.0-or-later", "easylist"], ["MPL-1.1 AND GPL-3.0-only AND (GPL-3.0-or-later OR CC-BY-SA-3.0)", "own"], ["MPL-2.0 AND LGPL-3.0-only AND (GPL-3.0-or-later OR CC-BY-SA-3.0)", "ublock-filters"]]) {
    const problems = found(pkg(lists, { licenceField: field }));
    check(problems.length === 1 && problems[0].includes(`licence of the list ${id}`), `the licence field "${field}" passes, or fails for another list than ${id} (BT7)`);
  }
  check(fieldTerms(FIELD).join("|") === "MPL-2.0|GPL-3.0-only|(GPL-3.0-or-later OR CC-BY-SA-3.0)", "the licence field is not read term by term (BT7)");
  check(found(pkg(lists, { components: ["0".repeat(64), sha256(lists)] })).length === 0, "the SHA-256 of the lists file has to be the first of the component list (BT7)");
  check(FIELD.includes(LICENCE_IDS[LISTS[0].licence]) && FIELD.includes(LICENCE_IDS[LISTS[1].licence]) && FIELD.includes(LICENCE_IDS[LISTS[2].licence]) && LISTS.every((list) => LICENCE_IDS[list.licence]), "the licence field of the example does not name the licence of each of the three lists");
  check(releaseProblems(pkg(lists, { licenceField: "MPL-2.0 AND GPL-3.0-only" }), { rows: CLEARED, expected: EXPECTED }).join().includes("easylist"), "a licence field that leaves out EasyList's two licences passes (BT7)");
  releaseRows = RELEASES.length;
}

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
  // (changed after the legal review) the page is read from the table of contents of the file in use
  const result = checkFile(good, { named: named(good) });
  const page = licencesPage(result.lists);
  console.log(page.join("\n"));
  const text = page.join("\n");
  check(result.lists.length === LISTS.length && result.lists.every((list) => list.licence && list.publisher && list.source), "the licences page lacks a line for a list");
  for (const list of LISTS) {
    check([list.name, list.copyright, list.licence, list.licence_at, list.source, list.fetched.slice(0, 10)].every((value) => text.includes(value)), `the licences page lacks the name, the copyright line, the licence, its address, the source or the day of ${list.id} (BL8)`);
    if (list.id !== "own") check(text.includes(`The files it is put together from: ${list.files_at}`), `the licences page does not say where the files of ${list.id} are (BL8)`);
  }
  check(text.includes(`Its second licence: ${LISTS[0].second_licence_at}`) && (text.match(/Its second licence/g) ?? []).length === 1, "the licences page does not give the address of EasyList's second licence, or gives one for another list (BL8)");
  check((text.match(/Passed on unchanged\. This browser uses its rules that stop a request or let one go, and no others\./g) ?? []).length === 2 && !text.includes("In this browser unchanged"), "the sentence about which rules are used does not stand with each list that others write (BL8)");
  check(page[0] === PAGE_WORDS.title && page[2] === PAGE_WORDS.opening && page[page.length - 1] === PAGE_WORDS.button, "the licences page does not begin with its opening words and end with the button for the licence text (BL8)");
  for (const words of ["They are not part of the browser's program: each is a separate work under its own licence, and is here exactly as its publisher put it out.", "Their publishers have nothing to do with this browser and have not approved it.", "The lists come without any warranty, to the extent the law permits.", "You may copy them and pass them on as their licences allow.", "[Show the GNU General Public License, version 3]"]) {
    check(text.includes(words), `the licences page does not say: ${words}`);
  }
  // (second round) the lists in another order, two second licences, and no list of the makers' own
  const moved = licencesPage([LISTS[1], LISTS[0], LISTS[2]]);
  check(moved.filter((line) => line.includes("Its second licence")).join() === `  Its second licence: ${LISTS[0].second_licence_at}` && moved.indexOf(`  Its second licence: ${LISTS[0].second_licence_at}`) > moved.indexOf("EasyList"), "the page shows a second licence only for the first list (BL8)");
  const twice = licencesPage([LISTS[0], { ...LISTS[1], second_licence_at: "https://code.example/a-second-licence" }]);
  check(twice.filter((line) => line.includes("Its second licence")).join() === `  Its second licence: ${LISTS[0].second_licence_at},  Its second licence: https://code.example/a-second-licence`, "the page gives a list the second licence of another (BL8)");
  const ownFirst = licencesPage([LISTS[2], LISTS[0]]);
  check(ownFirst.includes("  Licence: Mozilla Public License 2.0 (https://mozilla.org/MPL/2.0/)") && ownFirst.filter((line) => line.includes("Its publisher says so")).length === 1 && ownFirst.filter((line) => line.includes("Passed on unchanged")).length === 1, "the page takes a list for the makers' own by its place (BL8)");
  check(!licencesPage(LISTS.slice(0, 2)).join("\n").includes("Mozilla") && licencesPage(LISTS.slice(0, 2)).filter((line) => line.includes("Passed on unchanged")).length === 2, "a page without the makers' own list treats its last list as the makers' own (BL8)");
  // the sentence has to stay true: it names the kinds of rule that are in use (BK3)
  check(KINDS_OF_RULE.filter((kind) => kind.used).map((kind) => kind.id).join() === "stop,allow,narrow,cancel,stand-in", "a further kind of rule is in use: the sentence on the licences page has to be read again (BL8, BK3)");
}

// ---------- Check ----------

section("Check");
console.log(`${CANDIDATES.length} candidate lists; ${FIRST_FILE.length} in the first lists file; ${CANDIDATES.filter((candidate) => candidate.passOn === "yes").length} whose publisher states a licence that lets others pass them on; ${CANDIDATES.filter((candidate) => candidate.passOn !== "yes").length} left out because that is not clear.`);
console.log(`${KINDS_OF_RULE.length} kinds of rule, ${KINDS_OF_RULE.filter((kind) => kind.used === true).length} used in full.`);
console.log(`${QUESTIONS.length} questions; ${FILES.length} files; ${STARTS.length} starts; ${INDEXES.length} files named by an index; ${DAYS.length} runs of the job; ${KEPT.length + 1} things kept; ${releaseRows} packages; ${REQUESTS.length} requests of section 3.5; ${WORKED.length} worked.`);
if (problems.length === 0) {
  console.log("All checks passed.");
} else {
  for (const problem of problems) console.log(`PROBLEM: ${problem}`);
  process.exitCode = 1;
}
