// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A throwaway model of the rules in ../../blocker-lists.md. It exists to work
// the tables of that document mechanically, and for nothing else: it is not
// part of the browser, it is no blocking library, and it goes when the tests
// of the document's section 10 exist.
//
// Each part is marked with the rules of the document that it carries out.

import { createHash } from "node:crypto";
import { gunzipSync, gzipSync } from "node:zlib";

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

// ---------- BL1 to BL6: the candidate lists ----------

// passOn is what the publisher's own statement says about passing the list on:
//   "yes"             a licence is stated, and it lets others pass the list on
//   "non-commercial"  a licence is stated that forbids commercial use
//   "not-stated"      no licence for the list was found
//   "two-statements"  the list's header and its publisher's licence page differ
// wanted is the judgement of section 3.3, licence apart; unwantedWhy says why not.
export const CANDIDATES = [
  {
    id: "easylist",
    name: "EasyList",
    publisher: "The EasyList authors (https://easylist.to/)",
    purpose: "advertising",
    licence: "GNU General Public License version 3 or later, or Creative Commons Attribution-ShareAlike 3.0 Unported or later, at the user's choice",
    passOn: "yes",
    wanted: true,
    questions: [1, 2, 3, 4, 9],
  },
  {
    id: "easyprivacy",
    name: "EasyPrivacy",
    publisher: "The EasyList authors (https://easylist.to/)",
    purpose: "tracking",
    licence: "The same two licences as EasyList",
    passOn: "yes",
    wanted: true,
    questions: [1, 2, 3, 4, 9],
  },
  {
    id: "ublock-filters",
    name: "uBlock filters",
    publisher: "The uBlock Origin project (https://github.com/uBlockOrigin/uAssets)",
    purpose: "advertising",
    licence: "GNU General Public License version 3",
    passOn: "yes",
    wanted: true,
    questions: [2, 3, 4, 9],
  },
  {
    id: "ublock-privacy",
    name: "uBlock filters – Privacy",
    publisher: "The uBlock Origin project (https://github.com/uBlockOrigin/uAssets)",
    purpose: "tracking",
    licence: "GNU General Public License version 3",
    passOn: "yes",
    wanted: true,
    questions: [2, 3, 4, 9],
  },
  {
    id: "ublock-unbreak",
    name: "uBlock filters – Unbreak",
    publisher: "The uBlock Origin project (https://github.com/uBlockOrigin/uAssets)",
    purpose: "mending sites that the other lists break",
    licence: "GNU General Public License version 3",
    passOn: "yes",
    wanted: true,
    questions: [2, 3, 4, 9],
  },
  {
    id: "ublock-quick-fixes",
    name: "uBlock filters – Quick fixes",
    publisher: "The uBlock Origin project (https://github.com/uBlockOrigin/uAssets)",
    purpose: "mending, at short notice",
    licence: "GNU General Public License version 3",
    passOn: "yes",
    wanted: true,
    questions: [2, 3, 4, 9],
  },
  {
    id: "ublock-badware",
    name: "uBlock filters – Badware risks",
    publisher: "The uBlock Origin project (https://github.com/uBlockOrigin/uAssets)",
    purpose: "dangerous sites",
    licence: "GNU General Public License version 3",
    passOn: "yes",
    wanted: false,
    unwantedWhy: "It is a list of dangerous sites, and works by stopping the tab's own document, which this blocker never does (BQ5). Protection from dangerous sites has no place in the roadmap yet",
    questions: null,
  },
  {
    id: "peter-lowe",
    name: "Peter Lowe's Ad and tracking server list",
    publisher: "Peter Lowe (https://pgl.yoyo.org/adservers/)",
    purpose: "advertising and tracking, by host",
    licence: "None found for the list",
    passOn: "not-stated",
    wanted: true,
    questions: [5],
  },
  {
    id: "disconnect",
    name: "Disconnect's tracker protection lists, which Firefox uses",
    publisher: "Disconnect, Inc. (https://github.com/disconnectme/disconnect-tracking-protection)",
    purpose: "tracking, by host and by company",
    licence: "Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International",
    passOn: "non-commercial",
    wanted: false,
    unwantedWhy: "It is written in a form of its own, by company and category, for a blocker that works as Firefox's does; the six lists already cover its purpose",
    questions: [6],
  },
  {
    id: "duckduckgo",
    name: "DuckDuckGo's tracker blocklists",
    publisher: "Duck Duck Go, Inc. (https://github.com/duckduckgo/tracker-blocklists)",
    purpose: "tracking, by host and by company",
    licence: "Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International",
    passOn: "non-commercial",
    wanted: false,
    unwantedWhy: "As for Disconnect's lists: a form of its own, for another kind of blocker",
    questions: [6],
  },
  {
    id: "adguard-base",
    name: "AdGuard Base filter",
    publisher: "AdGuard (https://github.com/AdguardTeam/AdguardFilters)",
    purpose: "advertising",
    licence: "GNU General Public License version 3",
    passOn: "yes",
    wanted: false,
    unwantedWhy: "It would be a third publisher to keep watch on, for the purpose that EasyList already serves, and the copy that was counted is larger than EasyList and EasyPrivacy together",
    questions: null,
  },
  {
    id: "brave",
    name: "Brave's own lists",
    publisher: "Brave (https://github.com/brave/adblock-lists)",
    purpose: "advertising and tracking, and mending",
    licence: "Mozilla Public License 2.0",
    passOn: "yes",
    wanted: false,
    unwantedWhy: "They are written for Brave's browser and lean on replacement files and scripts that this blocker does not use at first (BK3). To be looked at again when the library is in the tree",
    questions: null,
  },
  {
    id: "easylist-cookie",
    name: "EasyList Cookie List",
    publisher: "The EasyList authors (https://easylist.to/)",
    purpose: "consent banners",
    licence: "Its header names Creative Commons Attribution 3.0; its publisher's licence page names two other licences for its repository, and says that some lists may be under other conditions",
    passOn: "two-statements",
    wanted: false,
    unwantedWhy: "Nearly all of it hides parts of pages, which this blocker does not do at first (BK3); and hiding consent banners is a promise of its own that no document makes",
    questions: [7],
  },
  {
    id: "urlhaus",
    name: "Online Malicious URL Blocklist",
    publisher: "The malware-filter project, from URLhaus (https://gitlab.com/malware-filter/urlhaus-filter)",
    purpose: "dangerous sites",
    licence: "Creative Commons Zero 1.0 and the MIT License, by its project's page",
    passOn: "yes",
    wanted: false,
    unwantedWhy: "As for Badware risks: dangerous sites are another promise, not yet placed in the roadmap",
    questions: null,
  },
];

export const PASS_ON_WORDS = {
  yes: "Yes, on the licence's conditions",
  "non-commercial": "Only for uses that are not commercial",
  "not-stated": "Not stated",
  "two-statements": "Not clear: two statements",
};

// BL3, BL4: a list is in the lists file only if its publisher's licence lets others
// pass it on, and it is one of those wanted. Anything else is left out (decision 4 on #176).
export function inFirstFile(candidate) {
  if (candidate.passOn !== "yes") {
    return { in: false, why: `left out: ${PASS_ON_WORDS[candidate.passOn].toLowerCase()} (BL3)` };
  }
  if (!candidate.wanted) return { in: false, why: "may be passed on; not taken (BL4)" };
  return { in: true, why: "in the first lists file (BL4)" };
}

export const FIRST_FILE = CANDIDATES.filter((candidate) => inFirstFile(candidate).in).map((candidate) => candidate.id);

// BL5: a release goes out only with a lists file whose every list has its questions
// answered in writing. answered is the set of question numbers that have been.
export function releaseMayHold(candidate, answered) {
  if (!inFirstFile(candidate).in) return { may: false, why: inFirstFile(candidate).why };
  if (candidate.questions === null) return { may: false, why: "no: its questions were not worked out (BL5)" };
  const open = candidate.questions.filter((question) => !answered.has(question));
  if (open.length > 0) {
    return { may: false, why: `no: question${open.length > 1 ? "s" : ""} ${open.join(", ")} of section 12 ${open.length > 1 ? "are" : "is"} not answered in writing (BL5)` };
  }
  return { may: true, why: "yes" };
}

// BL7: the makers' own list mends, and does nothing else. Returns what is wrong with it.
export function ownListProblems(text) {
  const problems = [];
  const lines = text.split("\n").map((line) => line.trim());
  lines.forEach((line, i) => {
    if (line === "" || line.startsWith("!")) return;
    const withdraws = /[,$]badfilter\b/.test(line);
    const stops = !line.startsWith("@@") && !withdraws;
    if (withdraws && line.startsWith("@@")) problems.push(`it withdraws a rule that lets a request go: ${line}`);
    if (stops && !/^\|\|[a-z0-9.-]+\.invalid\^$/.test(line)) problems.push(`it stops a request to a real host: ${line}`);
    if (!stops && !/^! #[0-9]+/.test(lines[i - 1] ?? "")) problems.push(`no issue is named for: ${line}`);
  });
  return problems;
}

// BL6: both protection modes use the same lists (rule FP2 of the first-run screen).
export const MODES = ["User-friendly", "Privacy first"];
export function listsFor(mode) {
  if (!MODES.includes(mode)) throw new Error(`no such mode: ${mode}`);
  return FIRST_FILE;
}

// ---------- BK1 to BK4: the kinds of rule ----------

// answer is the answer of the site button's rule SE2 that the kind leads to.
export const KINDS_OF_RULE = [
  { id: "stop", what: "Stop a request", example: "`||ads.example^`", answer: "Stop it", used: true, why: "This is what the blocker is for" },
  { id: "allow", what: "Let a request go that another rule would stop", example: "`@@||ads.example/player.js`", answer: "Let it go", used: true, why: "Without these, the rules that stop break sites" },
  { id: "narrow", what: "Narrow either of those: by what the request is for, by whose page asks, or to another site only", example: "`$script,third-party,domain=news.example`", answer: "as the rule it narrows", used: true, why: "A rule without its limits would stop more than its writer meant" },
  { id: "cancel", what: "Withdraw another rule, or put a rule beyond exceptions", example: "`$badfilter`, `$important`", answer: "as the rule it changes", used: true, why: "They are how a list's writers correct a rule" },
  { id: "stand-in", what: "Stop a request and hand the page a harmless copy", example: "`$redirect=noop.js`", answer: "Stop it; no copy is given", used: "half", why: "The copies are files of another project's program (question 8 of section 12). The request is stopped all the same (BK3)" },
  { id: "copy-only", what: "Name a harmless copy for a request that another rule stops", example: "`$redirect-rule=noop.js`", answer: "none", used: false, why: "It stops nothing by itself, and no copy is given" },
  { id: "changed", what: "Send a request with part of its address removed", example: "`$removeparam=utm_source`", answer: "Let it go, unchanged", used: false, why: "The site button's rule SE2 allows it; each further answer gets its own change to this document, and its own tests" },
  { id: "policy", what: "Add a security policy to a page", example: "`$csp=script-src 'self'`", answer: "none", used: false, why: "It changes what a page may do, and is no answer of SE2" },
  { id: "hide", what: "Hide a part of a page", example: "`##.ad-banner`", answer: "none", used: false, why: "The site button's rule SE5 allows it later. It needs a way into the page that was not looked for" },
  { id: "script", what: "Run a script of the blocker's inside a page", example: "`##+js(set-constant, ads, false)`", answer: "none", used: false, why: "The scripts are another project's program (question 8), and each can change what a page does" },
  { id: "html", what: "Change a page's text or an answer before it is read", example: "`##^script:has-text(ads)`, `$replace=...`", answer: "none", used: false, why: "As for scripts" },
  { id: "unknown", what: "Anything this version of the browser cannot read", example: "", answer: "none", used: false, why: "A rule that is not understood is skipped, and never guessed at (BK2)" },
];

// BK4: a rule under a condition is used only if the condition holds. No name holds
// in this model: the table of names that hold is for whoever builds the blocker.
export const CONDITION_NAMES_THAT_HOLD = new Set();

// true, false, or null for a condition that cannot be read. The model reads a
// condition only if it is one name, with or without "!" before it.
export function conditionHolds(expression) {
  const text = expression.trim();
  if (!/^!?[a-z_0-9]+$/.test(text)) return null;
  return text.startsWith("!") ? !CONDITION_NAMES_THAT_HOLD.has(text.slice(1)) : CONDITION_NAMES_THAT_HOLD.has(text);
}

const TYPES = new Set(["script", "image", "stylesheet", "font", "media", "frame", "xhr", "websocket", "report", "other"]);

// Reads the rules of the kinds that are used out of a list's text. It knows the few
// shapes the examples need: "||host^", "||host/path", "@@" before either, and the
// options third-party, domain, a kind of request, badfilter, important, and a replacement.
export function readRules(text) {
  const rules = [];
  const skipped = { comments: 0, underCondition: 0, notUsed: 0, notRead: 0, includes: 0 };
  const open = []; // the stack of conditions: true, false, or null for one that cannot be read
  for (const raw of text.split("\n")) {
    const line = raw.trim();
    if (line === "") continue;
    const condition = /^!#if\s+(.*)$/.exec(line);
    if (condition) {
      open.push(conditionHolds(condition[1]));
      continue;
    }
    if (/^!#else\b/.test(line)) {
      // BK4: neither side of a condition that cannot be read is used
      if (open.length > 0 && open[open.length - 1] !== null) open[open.length - 1] = !open[open.length - 1];
      continue;
    }
    if (/^!#endif\b/.test(line)) {
      open.pop();
      continue;
    }
    if (/^!#include\b/.test(line)) {
      skipped.includes += 1; // BK5: a list gives the browser nothing to fetch
      continue;
    }
    if (line.startsWith("!") || line.startsWith("[")) {
      skipped.comments += 1;
      continue;
    }
    if (open.some((holds) => holds !== true)) {
      skipped.underCondition += 1; // BK4
      continue;
    }
    if (/#@?[?$%]?#/.test(line) && !line.startsWith("||") && !line.startsWith("@@")) {
      skipped.notUsed += 1; // BK3: hiding, scripts, changes to a page's text
      continue;
    }
    const found = /^(@@)?\|\|([a-z0-9.-]+)(\^|\/[^$]*)?(?:\$(.+))?$/.exec(line);
    if (!found) {
      skipped.notRead += 1; // BK2
      continue;
    }
    const options = found[4] ? found[4].split(",").map((option) => option.trim()) : [];
    const rule = { allow: Boolean(found[1]), host: found[2], path: found[3] && found[3] !== "^" ? found[3] : null, thirdParty: false, types: [], pages: [], notPages: [], important: false, bad: false, standIn: null, text: line };
    let readable = true;
    let used = true;
    for (const option of options) {
      const [name, value] = option.split("=");
      if (name === "third-party" || name === "3p") rule.thirdParty = true;
      else if (TYPES.has(name)) rule.types.push(name);
      else if (name === "domain" && value) {
        for (const page of value.split("|")) (page.startsWith("~") ? rule.notPages : rule.pages).push(page.replace(/^~/, ""));
      } else if (name === "important") rule.important = true;
      else if (name === "badfilter") rule.bad = true;
      else if (name === "redirect") rule.standIn = value; // BK3: the stop is used, the copy is not
      else if (name === "removeparam" || name === "csp" || name === "redirect-rule" || name === "replace") used = false;
      else readable = false;
    }
    if (!readable) skipped.notRead += 1;
    else if (!used) skipped.notUsed += 1;
    else rules.push(rule);
  }
  return { rules, skipped };
}

const siteOf = (host) => host.split(".").slice(-2).join("."); // enough for the made-up names

// The blocker of the model. A question is the three things of the site button's rule SE1.
export function buildBlocker(texts) {
  const all = texts.flatMap((text) => readRules(text).rules);
  const withdrawn = new Set(all.filter((rule) => rule.bad).map((rule) => rule.text.replace(/[,$]badfilter/, "")));
  const rules = all.filter((rule) => !rule.bad && !withdrawn.has(rule.text));
  const matches = (rule, question) => {
    const url = new URL(question.address);
    if (url.hostname !== rule.host && !url.hostname.endsWith(`.${rule.host}`)) return false;
    if (rule.path && !url.pathname.startsWith(rule.path)) return false;
    if (rule.thirdParty && siteOf(url.hostname) === siteOf(new URL(question.page).hostname)) return false;
    if (rule.types.length > 0 && !rule.types.includes(question.for)) return false;
    const page = new URL(question.page).hostname;
    const of = (name) => page === name || page.endsWith(`.${name}`);
    if (rule.pages.length > 0 && !rule.pages.some(of)) return false;
    if (rule.notPages.some(of)) return false;
    return true;
  };
  return {
    rules: rules.length,
    ask(question) {
      if (!/^(https?|wss?):$/.test(new URL(question.address).protocol)) return "let go";
      const stops = rules.filter((rule) => !rule.allow && matches(rule, question));
      if (stops.length === 0) return "let go";
      if (stops.some((rule) => rule.important)) return "stop";
      if (rules.some((rule) => rule.allow && matches(rule, question))) return "let go";
      return "stop"; // BK3: also for a rule with a replacement; no copy is given
    },
  };
}

// ---------- BF1 to BF6: the form of the lists file ----------

export const FORMAT = 1;
export const FIRST_LINE = `blocker-lists ${FORMAT}`;
export const LIMITS = {
  file: 16 * 1024 * 1024, // BC1: the largest lists file, as it is fetched
  unpacked: 64 * 1024 * 1024, // BC3: the largest it may be once unpacked
  lists: 32, // BC5
  examples: 32, // BC5
};
// BC6: what the browser shows of a list, and so what every list has to have
const SHOWN_FIELDS = ["name", "publisher", "licence", "licence_at", "source"];

// BF2 to BF5: one line that names the form, one line that is the table of contents,
// then every list as its publisher put it out, byte for byte, one after another;
// and the whole packed with gzip.
export function buildFile({ date, lists, examples }, { pack = true, firstLine = FIRST_LINE, tamper = null } = {}) {
  const bodies = lists.map((list) => Buffer.from(list.text, "utf8"));
  const contents = {
    format: FORMAT,
    date,
    lists: lists.map((list, i) => ({
      id: list.id,
      name: list.name,
      publisher: list.publisher,
      licence: list.licence,
      licence_at: list.licence_at,
      source: list.source,
      fetched: list.fetched,
      length: bodies[i].length,
      sha256: sha256(bodies[i]),
    })),
    examples,
  };
  if (tamper) tamper(contents, bodies);
  const unpacked = Buffer.concat([Buffer.from(`${firstLine}\n${JSON.stringify(contents)}\n`, "utf8"), ...bodies]);
  return pack ? gzipSync(unpacked, { level: 9 }) : unpacked;
}

// ---------- BC1 to BC9: what the browser checks before it uses a lists file ----------

const isRecord = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const isWebAddress = (text) => {
  try {
    return typeof text === "string" && /^https?:$/.test(new URL(text).protocol);
  } catch {
    return false;
  }
};

// named is what the signed index says of the file (length, sha256, date), or for the
// file inside the browser what the build wrote down. inUse is the date of the lists
// the blocker has now, or null. The checks are made in the order of the rules, each
// on the whole file before the next, and the first that fails ends them.
export function checkFile(bytes, { named, inUse = null, limits = LIMITS }) {
  const no = (rule, why) => ({ used: false, rule, why });
  if (bytes.length > limits.file) return no("BC1", "it is larger than a lists file may be (BC1)");
  if (bytes.length !== named.length) return no("BC1", "its length is not the one the index names (BC1, UV5)");
  if (sha256(bytes) !== named.sha256) return no("BC2", "its SHA-256 is not the one the index names (BC2, UV5)");
  let unpacked;
  try {
    unpacked = gunzipSync(bytes, { maxOutputLength: limits.unpacked });
  } catch (error) {
    if (error.code === "ERR_BUFFER_TOO_LARGE") return no("BC3", "unpacked, it is larger than lists may be (BC3)");
    return no("BC3", "it cannot be unpacked (BC3)");
  }
  const firstEnd = unpacked.indexOf(10);
  const first = firstEnd < 0 ? "" : unpacked.subarray(0, firstEnd).toString("latin1");
  if (!/^blocker-lists [0-9]+$/.test(first)) return no("BC4", "it does not begin as a lists file does (BC4)");
  if (first !== FIRST_LINE) return no("BC4", "it is in a form that this version does not know (BC4)");

  // BC5: the table of contents, whole, before any list is looked at
  const unreadable = no("BC5", "its table of contents cannot be read (BC5)");
  const secondEnd = unpacked.indexOf(10, firstEnd + 1);
  if (secondEnd < 0) return unreadable;
  let contents;
  try {
    contents = JSON.parse(unpacked.subarray(firstEnd + 1, secondEnd).toString("utf8"));
  } catch {
    return unreadable;
  }
  if (!isRecord(contents) || contents.format !== FORMAT || typeof contents.date !== "string" || !Array.isArray(contents.lists) || !Array.isArray(contents.examples)) return unreadable;
  if (contents.lists.length < 1 || contents.lists.length > limits.lists || contents.examples.length > limits.examples) {
    return no("BC5", "its table of contents names too few or too many things (BC5)");
  }
  for (const list of contents.lists) {
    if (!isRecord(list) || typeof list.id !== "string" || list.id === "" || !Number.isInteger(list.length) || list.length < 0 || typeof list.sha256 !== "string" || typeof list.fetched !== "string") return unreadable;
  }
  for (const example of contents.examples) {
    if (!isRecord(example) || !isWebAddress(example.address) || !isWebAddress(example.page) || typeof example.for !== "string" || !["stop", "let go"].includes(example.answer)) return unreadable;
  }
  if (contents.date !== named.date) return no("BC5", "its date is not the one the index names (BC5)");
  const lengths = no("BC5", "the lengths in its table of contents do not fit the file (BC5)");
  let at = secondEnd + 1;
  const bodies = [];
  for (const list of contents.lists) {
    if (at + list.length > unpacked.length) return lengths;
    const body = unpacked.subarray(at, at + list.length);
    at += list.length;
    if (sha256(body) !== list.sha256) return no("BC5", `the list ${list.id} is not the one its table of contents names (BC5)`);
    bodies.push(body);
  }
  if (at !== unpacked.length) return lengths;

  // BC6: every list can be shown, and is text
  const texts = [];
  for (const [i, list] of contents.lists.entries()) {
    if (SHOWN_FIELDS.some((field) => typeof list[field] !== "string" || list[field] === "")) {
      return no("BC6", `the list ${list.id} lacks something that has to be shown: its name, its publisher, its licence, where that licence is stated or where the list came from (BC6)`);
    }
    try {
      texts.push(new TextDecoder("utf-8", { fatal: true }).decode(bodies[i]));
    } catch {
      return no("BC6", `the list ${list.id} is not text (BC6)`);
    }
  }
  if (inUse && contents.date < inUse) return no("BC7", "it is older than the lists in use (BC7, UV3)");
  const blocker = buildBlocker(texts);
  if (blocker.rules === 0) return no("BC8", "no rule in it could be read (BC8)");
  const answers = new Set();
  for (const example of contents.examples) {
    const answer = blocker.ask(example);
    answers.add(example.answer);
    if (answer !== example.answer) {
      return no("BC8", `one of its own examples comes out wrong: ${example.address} should be "${example.answer}" and is "${answer}" (BC8)`);
    }
  }
  if (!answers.has("stop") || !answers.has("let go")) return no("BC8", "it has no example of each answer (BC8)");
  return { used: true, rule: null, why: "every check passed", date: contents.date, lists: contents.lists, texts, blocker };
}

// BC1, BC7, BC10: whether a lists file that the index names is fetched at all.
// held is what the browser has: the date of the lists in use and their SHA-256;
// unusable is the set of SHA-256 of files that arrived as named and failed a later check.
export function worthFetching(named, { held, unusable = new Set(), limits = LIMITS }) {
  if (named.sha256 === held.sha256) return { fetch: false, why: "it is the file the browser holds" };
  if (named.length > limits.file) return { fetch: false, why: "the index names it as larger than a lists file may be (BC1)" };
  if (named.date < held.date) return { fetch: false, why: "the index names it as older than the lists in use (BC7)" };
  if (unusable.has(named.sha256)) return { fetch: false, why: "it arrived once as the index names it, and this version could not use it (BC10)" };
  return { fetch: true, why: "it is another file than the one the browser holds, and not older" };
}

// BC9: at a start, the newer of the two files that pass: the one in the profile and the
// one inside the browser. With neither, the blocker cannot start (rule SE6 of the site button).
export function atStart({ profile, builtIn }) {
  const good = [];
  if (profile && profile.passes) good.push({ which: "the file in the profile", date: profile.date });
  if (builtIn && builtIn.passes) good.push({ which: "the file inside the browser", date: builtIn.date });
  if (good.length === 0) return { which: "none", blocking: "not working: its lists could not be loaded (SE6)" };
  good.sort((a, b) => (a.date < b.date ? 1 : a.date > b.date ? -1 : 0));
  return { which: good[0].which, date: good[0].date, blocking: "on" };
}

// ---------- BJ1 to BJ9: the makers' job ----------

export const JOB = {
  shrink: 0.5, // BJ5: a list that lost more than half of its length is held
  grow: 2, // BJ5: so is one that more than doubled
  heldDays: 14, // BJ7: after this many days a held list is a person's decision
};

// One run. rows is the job's table (BJ2); fetched maps a list's id to what came
// today (or to { failed: true }); previous is the last published lists file, as { lists, sha256 }.
// keeps(texts) says whether the job's own requests come out right (BJ6). forTests builds
// the second file, for test builds only, from every row (BJ2).
export function runJob({ rows, fetched, previous, keeps = () => true, forTests = false }) {
  const lastGood = (id) => previous.lists.find((list) => list.id === id) ?? null;
  const out = [];
  for (const row of rows) {
    const before = lastGood(row.id);
    const hold = (why) => out.push({ id: row.id, from: before ? "the last good copy" : "nothing", text: before?.text ?? null, why });
    if (!row.cleared && !forTests) {
      out.push({ id: row.id, from: "not fetched", text: null, why: "its row is not cleared (BJ2)" });
      continue;
    }
    const got = fetched[row.id];
    if (!got || got.failed) hold("it could not be fetched (BJ3)");
    else if (!got.https) hold("it did not come over an encrypted connection (BJ3)");
    else if (got.title !== row.name) hold("its header names another list (BJ4)");
    else if (got.licenceLine !== row.licenceLine) hold("the licence line in its header has changed (BJ4)");
    else if (got.stated !== row.stated) hold("what stands at the address where its licence is stated has changed (BJ4)");
    else if (before && got.text.length < before.text.length * JOB.shrink) hold("it has lost more than half of its length since its last good copy (BJ5)");
    else if (before && got.text.length > before.text.length * JOB.grow) hold("it has more than doubled since its last good copy (BJ5)");
    else out.push({ id: row.id, from: "today", text: got.text, why: "" });
  }
  // BJ6: the job's own requests. First on the last good copies alone; then with today's
  // copy of one list at a time in their midst; then on the whole of what is left.
  const inFile = out.filter((entry) => entry.from !== "not fetched");
  const base = (but) => inFile.map((entry) => (entry === but ? entry.text : (lastGood(entry.id)?.text ?? null))).filter((text) => text !== null);
  let publish = null;
  if (base(null).length > 0 && !keeps(base(null))) {
    publish = { new: false, why: "the last good copies themselves give wrong answers: the job's requests or the blocker have changed, and a person looks (BJ6)" };
  } else {
    for (const entry of inFile) {
      if (entry.from !== "today" || keeps(base(entry))) continue;
      const before = lastGood(entry.id);
      entry.from = before ? "the last good copy" : "nothing";
      entry.text = before?.text ?? null;
      entry.why = "with it, the job's own requests come out wrong (BJ6)";
    }
  }
  const texts = out.filter((entry) => entry.text !== null).map((entry) => entry.text);
  // BJ8: what is in the file: the lists, and what the table of contents shows of each
  const shown = rows.filter((row) => out.some((entry) => entry.id === row.id && entry.text !== null)).map((row) => [row.id, row.name, row.licence ?? "", row.licenceLine]);
  const whole = sha256(Buffer.from(JSON.stringify([shown, texts]), "utf8"));
  if (publish === null) {
    if (texts.length === 0) publish = { new: false, why: "there is no list to put in a file" };
    else if (!keeps(texts)) publish = { new: false, why: "together, today's copies give wrong answers although each alone does not, and a person looks (BJ6)" };
    else if (whole === previous.sha256) publish = { new: false, why: "nothing changed (BJ8)" };
    else if (forTests) publish = { new: true, why: "a file for test builds, which goes to no host and into no release (BJ2)" };
    else publish = { new: true, why: "a new lists file, for the index (BJ8)" };
  }
  return { lists: out, publish, sha256: whole };
}

// BJ7: a held list is somebody's task.
export function heldReport(days) {
  if (days >= JOB.heldDays) return `held for ${days} days: a person decides whether to mend the row or to take the list out (BJ7)`;
  return `held for ${days} day${days === 1 ? "" : "s"}: the makers are told (BJ7)`;
}

// ---------- BQ1 to BQ9: what the blocker is asked ----------

// asked: "own"   the blocker is asked a question of its own about this request
//        "with"  the answer to the request it belongs to covers it
//        "never" the blocker is not asked
// counted: whether a stop adds to the number on the site button (its rule SN1)
// ownRequestsRow is the first cell of the row in section 3.5 of ../../own-requests.md.
export const REQUESTS = [
  {
    id: "favicon",
    ownRequestsRow: "`/favicon.ico`, when a page names no icon of its own",
    what: "`/favicon.ico`, when a page names no icon of its own",
    asked: "own",
    as: "an image",
    page: "the page the icon is for",
    stopped: "No icon is fetched; the tab shows the icon of a page without one",
    counted: "tab",
    today: "Asked: `maybe_fetch_fallback_favicon` makes an ordinary request for an image",
  },
  {
    id: "read-ahead",
    ownRequestsRow: "Files that a page will need, found by reading ahead in the page",
    what: "A file that a page will need, found by reading ahead in the page",
    asked: "own",
    as: "what the file is for: a script, an image, a style sheet",
    page: "the page that is being read",
    stopped: "Nothing is fetched ahead. When the page comes to ask for the file itself, the blocker is asked again",
    counted: "later",
    today: "Asked, but the window cannot tell such a request from the page's own: the mark is the channel `FetchChannels::Prefetch`, which `WebResourceRequest` does not carry",
  },
  {
    id: "link",
    ownRequestsRow: "What a page marks as `prefetch`, `preload` or `modulepreload`",
    what: "What a page marks as `prefetch`, `preload` or `modulepreload`",
    asked: "own",
    as: "what the mark says the file is for; for `prefetch`, \"something else\"",
    page: "the page that marks it",
    stopped: "Nothing is fetched. If the page later uses the file, that is a request of its own, and is asked about again",
    counted: "tab",
    today: "Asked: each is an ordinary request",
  },
  {
    id: "preflight",
    ownRequestsRow: "A question to another site before a script's request to it (a \"preflight\")",
    what: "A question to another site before a script's request to it (a \"preflight\")",
    asked: "with",
    as: "the script's request, about which the blocker is asked first",
    page: "the page whose script asks",
    stopped: "If the script's request is stopped, no preflight is made. A preflight is never stopped alone",
    counted: "never",
    today: "So by reading: `main_fetch` asks the window before `http_fetch` makes the preflight, and `cors_preflight_fetch` does not ask again",
  },
  {
    id: "report",
    ownRequestsRow: "A report that a page broke the security policy it set for itself",
    what: "A report that a page broke the security policy it set for itself, or another report a page has asked for",
    asked: "own",
    as: "a report",
    page: "the page whose policy names the address",
    stopped: "The report is not sent, and nobody is told. A stop by the blocker is itself never reported (BQ7)",
    counted: "tab",
    today: "Asked: both are ordinary requests, marked `Destination::Report`",
  },
  {
    id: "refresh",
    ownRequestsRow: "A fresh copy of a file it has kept, fetched in the background",
    what: "A fresh copy of a file the browser has kept, fetched in the background",
    asked: "own",
    as: "what the kept file was asked for as",
    page: "the page that used the kept copy",
    stopped: "No fresh copy is fetched; the kept one is used until it runs out",
    counted: "never",
    today: "Asked again, through `fetch`, by `spawn_stale_while_revalidate`; the window cannot tell it from the page's own request",
  },
  {
    id: "call",
    ownRequestsRow: "The computer's public address, for a call between two browsers",
    what: "The computer's public address, for a call between two browsers",
    asked: "own",
    as: "\"something else\", about the server's host",
    page: "the page that sets up the call",
    stopped: "The server is not contacted. Whether the call still works is the page's matter",
    counted: "tab",
    today: "Not asked: the feature is off (`dom_webrtc_enabled`), and such a connection is not made through `main_fetch`",
  },
  {
    id: "service-worker",
    ownRequestsRow: "What a service worker of a site would fetch between visits",
    what: "What a service worker of a site fetches between visits",
    asked: "own",
    as: "what the worker asks for it as",
    page: "the worker's own site",
    stopped: "Nothing is sent; the worker is told the request failed",
    counted: "total",
    today: "Not made today: `dom_serviceworker_enabled` is off. `ServoDelegate::load_web_resource` is the place for requests that belong to no page",
  },
];

// Requests that section 3.5 does not list, and where they stand. Not new rules:
// each is settled by the document named.
export const OTHER_REQUESTS = [
  { what: "The tab's own document", asked: "never", where: "The site button, the assumptions under its rule SE6: the tab's own document is not blocked (BQ5)" },
  { what: "A redirect of a request that was let go", asked: "own", where: "The site button, rule SN6. By reading, the window is asked again and is handed the first address, not the one the redirect points to (section 11)" },
  { what: "A connection kept open (WebSocket)", asked: "own", where: "The site button, rule SE1. By reading, such a connection goes through `main_fetch` with its address turned into one that begins `http`, and the window is not told that it is one" },
  { what: "The three requests of the browser's own", asked: "never", where: "Own requests, rule UR2: they do not use the engine's loading of pages" },
  { what: "A search, and suggestions while typing", asked: "never", where: "They are the tab's own document, or the window's request; the address field, sections 5.5 and 6" },
  { what: "The lookup of a host's name, and the system's checking of a certificate", asked: "never", where: "Own requests, section 3.6. Neither is made for a request that the blocker stopped (BQ8)" },
];

export const COUNTED_WORDS = {
  tab: "yes, on the page",
  later: "no; the page's own request for the file is",
  never: "no",
  total: "in no tab; in the total of all tabs (SN4, SN7)",
};

// Works one thing that happens on a page into: how often the blocker is asked, how many
// requests go out, and the events the site button's model counts. A step is
// { request: id of REQUESTS or "page" or "redirect", answer: "stop" | "let go", needsPreflight, fromKept }.
// fromKept: the request is answered from what the engine already holds, and sends nothing.
export function work(steps, { blockingOnForSite = true } = {}) {
  let asked = 0;
  let sent = 0;
  const events = [{ type: "load" }];
  if (!blockingOnForSite) events.push({ type: "switch", to: "off" });
  for (const step of steps) {
    if (step.request === "document") {
      sent += 1; // BQ5: the tab's own document is not asked about, and is never stopped
      continue;
    }
    const row = REQUESTS.find((request) => request.id === step.request) ?? { id: step.request, asked: "own", counted: "tab" };
    if (!blockingOnForSite) {
      if (!step.fromKept) sent += 1 + (step.needsPreflight ? 1 : 0); // SE4: the blocker is not asked
      continue;
    }
    if (row.asked === "own") asked += 1;
    const stopped = step.answer === "stop";
    if (!stopped && !step.fromKept) sent += 1 + (step.needsPreflight ? 1 : 0); // BQ4: the preflight goes with its request
    if (!stopped) continue;
    if (row.counted === "tab") events.push({ type: "request", from: "page", answer: "stop", address: step.address ?? "https://ads.example/a.js", site: "ads.example", kind: "script" });
    if (row.counted === "total") events.push({ type: "request", from: "service-worker", answer: "stop", address: step.address ?? "https://ads.example/a.js", site: "ads.example", kind: "script" });
    // "later" and "never": the stop is carried out and adds to no number (BQ3, BQ6)
  }
  return { asked, sent, events };
}
