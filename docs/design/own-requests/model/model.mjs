// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A model of the requests the browser makes on its own (docs/design/own-requests.md).
// It is a throwaway: it is not part of the browser, and nothing depends on it.
// Each part is marked with the rules of the document that it carries out.

// ---------------------------------------------------------------------------
// Made-up values. Only their form is fixed by the document.
// ---------------------------------------------------------------------------

/** The one host (UR3). Made up: the makers have no host yet. */
export const HOST = "updates.example.org";
/** The kinds of computer a package is built for. */
export const PLATFORMS = ["windows-x86_64", "linux-x86_64"];

const HASH_LISTS = "5f1c0a6f6d1e7a0c8b1d6c0e2f9a4b3c7d8e9f00112233445566778899aabbcc";
const HASH_WINDOWS = "0b9d2e41c3a85f6e7d1c2b3a49586776655443322110ffeeddccbbaa99887766";
const HASH_LINUX = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";

/** An index (UV1). Every value is made up. */
export const EXAMPLE_INDEX = {
  format: 1,
  serial: 412,
  issued: "2027-03-02",
  good_until: "2027-03-16",
  browser: {
    "windows-x86_64": {
      version: "1.4.2",
      file: "browser-1.4.2-windows-x86_64.exe",
      length: 98765432,
      sha256: HASH_WINDOWS,
      urgent: false,
    },
    "linux-x86_64": {
      version: "1.4.2",
      file: "browser-1.4.2-linux-x86_64.tar.gz",
      length: 91234567,
      sha256: HASH_LINUX,
      urgent: false,
    },
  },
  lists: { date: "2027-03-02", length: 4123456, sha256: HASH_LISTS },
};

// ---------------------------------------------------------------------------
// UR1: three own requests, and no others. UR2: one door.
// ---------------------------------------------------------------------------

export const KINDS = [
  {
    id: "O1",
    kind: "index",
    name: "The index",
    what: "One small signed file that says which version of the browser and which lists file are the newest. It is the same file for everybody",
    path: () => "/v1/index",
    when: "About once a day while the browser runs, at a moment drawn at random: not within 24 hours of a check that worked, and at most four tries of its own in 24 hours (UW2 to UW5); and when the person presses \"Check now\"",
    needs: "either switch on, or \"Check now\"",
  },
  {
    id: "O2",
    kind: "lists",
    name: "The lists file",
    what: "One file that holds all the blocker's lists, built by the makers",
    path: (index) => `/v1/lists/${index.lists.sha256}`,
    when: "Straight after the index, if the index names a lists file other than the one the browser holds",
    needs: "`blocking.update_lists` on",
  },
  {
    id: "O3",
    kind: "package",
    name: "The package",
    what: "The newer version of the browser, for this kind of computer",
    path: (index, platform) => `/v1/packages/${index.browser[platform].file}`,
    when: "Straight after the index, if the index names a version newer than the one that is running",
    needs: "`updates.automatic` on, or \"Check now\"",
  },
];

/**
 * The header fields of every own request, in this order, and no others (UC2). Each is there because
 * the message or the file needs it. There is no `User-Agent`: neither needs the application's name.
 */
export const HEADERS = [
  ["Host", HOST],
  ["Accept-Encoding", "identity"],
  ["Connection", "close"],
];
/** Which of the two needs each field (UC2). */
export const NEEDED_BY = { Host: "the message", "Accept-Encoding": "the file", Connection: "the message" };

/**
 * The door (UR2, UC1, UC2). It takes a kind from the closed list and, for O2 and O3, the index.
 * It takes nothing else: no profile, no settings, no clock, no language. That is the point.
 */
export function door(kind, index = EXAMPLE_INDEX, platform = PLATFORMS[0]) {
  const entry = KINDS.find((k) => k.kind === kind);
  if (!entry) throw new Error(`not an own request: ${kind}`);
  const path = entry.path(index, platform);
  const lines = [`GET ${path} HTTP/1.1`, ...HEADERS.map(([name, value]) => `${name}: ${value}`), "", ""];
  return {
    kind,
    scheme: "https",
    host: HOST,
    port: 443,
    bytes: lines.join("\r\n"),
    connection: { resumed: false, earlyData: false, clientCertificate: false, reused: false },
  };
}

// ---------------------------------------------------------------------------
// UC3, UC4: what is never in a request, and how a test sees it.
// ---------------------------------------------------------------------------

function parse(bytes) {
  const [head, ...rest] = bytes.split("\r\n\r\n");
  const [requestLine, ...headerLines] = head.split("\r\n");
  const [method, target, version] = requestLine.split(" ");
  const headers = headerLines.map((line) => {
    const at = line.indexOf(":");
    return [line.slice(0, at).trim(), line.slice(at + 1).trim()];
  });
  return { method, target, version, headers, body: rest.join("\r\n\r\n") };
}

const has = (request, name) => request.headers.some(([n]) => n.toLowerCase() === name.toLowerCase());
const value = (request, name) => (request.headers.find(([n]) => n.toLowerCase() === name.toLowerCase()) || [])[1] || "";

/** Every thing that must never be there. `seen` reads a capture and says whether it is. */
export const NEVER = [
  {
    id: "an identifier of the copy, the profile or the computer",
    why: "It would tie one day's request to the next, and with it the addresses the person was at",
    seen: (c, r) => r.headers.some(([n]) => /^(x-|client-id|device-id|install-id)/i.test(n)),
    sample: (r) => addHeader(r, "X-Client-Id", "3f6c2a1e-9d4b-4c1a-8f0e-2b7d5a9c1e44"),
  },
  {
    id: "a cookie",
    why: "A cookie is an identifier that the host chooses",
    seen: (c, r) => has(r, "Cookie"),
    sample: (r) => addHeader(r, "Cookie", "id=3f6c2a1e"),
  },
  {
    id: "the version of the browser that is running",
    why: "The comparison is made on the computer (UC5), so the host has no use for it; with the address it narrows down who is asking",
    seen: (c, r) => /\d/.test(value(r, "User-Agent")),
    sample: (r) => addHeader(r, "User-Agent", "Browser/1.4.1"),
  },
  {
    id: "the system, its version or the kind of processor",
    why: "The same; the index holds the entries for every kind of computer. One request has to show the kind of computer, and shows nothing else of it: O3 asks for the package that is built for it (UC1)",
    seen: (c, r) => /[();]|windows|linux|mac|x86|arm|win64/i.test(value(r, "User-Agent")),
    sample: (r) => addHeader(r, "User-Agent", "Browser (Windows NT 10.0; Win64; x64)"),
  },
  {
    id: "the language of the system or of the person",
    why: "It is read from the computer, and the index has no languages",
    seen: (c, r) => has(r, "Accept-Language"),
    sample: (r) => addHeader(r, "Accept-Language", "sv-SE"),
  },
  {
    id: "a date, a time, or a count of days or of requests",
    why: "\"Days since the last check\" and \"days since installation\" make one copy recognisable from one request to the next",
    seen: (c, r) => has(r, "Date") || /[?&](a|r|ad|rd|age|days|count|since)=/i.test(r.target),
    sample: (r) => setTarget(r, `${r.target}?r=3&installage=41`),
  },
  {
    id: "the mode, a setting, or anything from the record of the first-run screen",
    why: "FR9 and FP3 of the first-run screen: neither is reported to anyone",
    seen: (c) => /x-mode|privacy-first|user-friendly|terms-\d|privacy-\d/i.test(c.bytes),
    sample: (r) => addHeader(r, "X-Mode", "privacy-first"),
  },
  {
    id: "anything about a page, a site or a search",
    why: "Own requests have nothing to do with browsing",
    seen: (c, r) => has(r, "Referer") || has(r, "Origin") || r.headers.some(([n]) => /^sec-/i.test(n)),
    sample: (r) => addHeader(r, "Referer", "https://example.org/"),
  },
  {
    id: "a question mark and anything after it",
    why: "A query string is where a value is most easily added later without anyone noticing",
    seen: (c, r) => r.target.includes("?"),
    sample: (r) => setTarget(r, `${r.target}?v=1`),
  },
  {
    id: "a fresh random value",
    why: "It identifies nobody by itself, but nothing needs it, and a field that holds a random value today can hold a lasting one tomorrow",
    seen: (c, r) => /[?&](nonce|rand|requestid|sessionid|cb)=/i.test(r.target) || has(r, "X-Request-Id"),
    sample: (r) => setTarget(r, `${r.target}?requestid=7b1e4c`),
  },
  {
    id: "a validator from an earlier answer (`If-None-Match`, `If-Modified-Since`)",
    why: "The host chose it, so it works as a cookie does",
    seen: (c, r) => has(r, "If-None-Match") || has(r, "If-Modified-Since"),
    sample: (r) => addHeader(r, "If-None-Match", '"u-3f6c2a1e"'),
  },
  {
    id: "a part of a file (`Range`)",
    why: "It says how far an earlier download got; a broken download starts again (UC9)",
    seen: (c, r) => has(r, "Range"),
    sample: (r) => addHeader(r, "Range", "bytes=52428800-"),
  },
  {
    id: "a name and password, or a token (`Authorization`)",
    why: "The files are public",
    seen: (c, r) => has(r, "Authorization"),
    sample: (r) => addHeader(r, "Authorization", "Bearer 3f6c2a1e"),
  },
  {
    id: "a body",
    why: "The three requests only fetch",
    seen: (c, r) => r.method !== "GET" || r.body.length > 0,
    sample: (r) => ({ ...r, method: "POST", body: '{"event":"check"}' }),
  },
  {
    id: "a `User-Agent` field, with the application's name or without it",
    why: "Neither the message nor the file needs it (UC2)",
    seen: (c, r) => has(r, "User-Agent"),
    sample: (r) => addHeader(r, "User-Agent", "Browser"),
  },
  {
    id: "any other header field",
    why: "Three fields are enough (UC2); a fourth is where the next value would go",
    seen: (c, r) => r.headers.some(([n]) => !HEADERS.some(([allowed]) => allowed.toLowerCase() === n.toLowerCase())),
    sample: (r) => addHeader(r, "Accept", "*/*"),
  },
  {
    id: "a secure connection taken up again from an earlier one",
    why: "The ticket for taking it up again is chosen by the host and ties two connections together",
    seen: (c) => c.connection.resumed || c.connection.earlyData,
    sample: (r, c) => ({ ...r, connection: { ...c.connection, resumed: true } }),
  },
  {
    id: "a connection used for more than one request",
    why: "Requests on one connection are known to come from one copy",
    seen: (c) => c.connection.reused,
    sample: (r, c) => ({ ...r, connection: { ...c.connection, reused: true } }),
  },
  {
    id: "a certificate of the browser's own",
    why: "It would name the copy outright",
    seen: (c) => c.connection.clientCertificate,
    sample: (r, c) => ({ ...r, connection: { ...c.connection, clientCertificate: true } }),
  },
  {
    id: "another host, another port, or no encryption",
    why: "UR3: one host, and nobody on the way can read or change the request",
    seen: (c, r) => c.host !== HOST || c.port !== 443 || c.scheme !== "https" || value(r, "Host") !== HOST,
    sample: (r, c) => ({ ...r, host: "cdn.example.net" }),
  },
];

function addHeader(r, name, text) {
  return { ...r, headers: [...r.headers, [name, text]] };
}
function setTarget(r, target) {
  return { ...r, target };
}

/** Puts a changed request back together as a capture. */
export function rebuild(capture, changed) {
  const lines = [
    `${changed.method} ${changed.target} ${changed.version}`,
    ...changed.headers.map(([n, v]) => `${n}: ${v}`),
    "",
    changed.body || "",
  ];
  return {
    ...capture,
    host: changed.host || capture.host,
    bytes: lines.join("\r\n"),
    connection: changed.connection || capture.connection,
  };
}

/**
 * The checker of tests UT2 and UT3. It is given what a stand-in host recorded and
 * returns every mark it finds. An empty answer means: each request is the constant
 * of the document, on a connection that carries nothing over.
 */
export function findMarks(capture, index = EXAMPLE_INDEX, platform = PLATFORMS[0]) {
  const request = parse(capture.bytes);
  const marks = NEVER.filter((never) => never.seen(capture, request)).map((never) => never.id);
  let golden = null;
  try {
    golden = door(capture.kind, index, platform).bytes;
  } catch {
    marks.push("not one of the three requests");
  }
  if (golden !== null && golden !== capture.bytes && marks.length === 0) marks.push("differs from the constant of section 5.1");
  return marks;
}

/** Parses a capture for the examples. */
export function parsed(capture) {
  return parse(capture.bytes);
}

// ---------------------------------------------------------------------------
// What a door built on the engine's page loading would send today (section 13).
// ---------------------------------------------------------------------------

/** A copy of the browser, as far as a request could tell copies apart. */
export function copy(name, { profile, language, mode, version, platform, day }) {
  return { name, profile, language, mode, version, platform, day };
}

/**
 * The index request as the engine's loading of pages would dress it: its own
 * user agent, the language of the system, and what it kept from earlier answers.
 * The field names are those found in the engine (section 13); the values are made up.
 */
export function throughPageLoading(who, kept = {}) {
  const system = who.platform.startsWith("windows") ? "Windows NT 10.0; Win64; x64" : "X11; Linux x86_64";
  const headers = [
    ["Host", HOST],
    ["User-Agent", `Mozilla/5.0 (${system}; rv:153.0) Gecko/20100101 Servo/${who.version} UnnamedBrowser/${who.version} Firefox/153.0`],
    ["Accept", "*/*"],
    ["Accept-Language", who.language],
    ["Accept-Encoding", "gzip, deflate, br"],
    ["Sec-Fetch-Dest", "empty"],
    ["Sec-Fetch-Mode", "no-cors"],
    ["Sec-Fetch-Site", "none"],
  ];
  if (kept.cookie) headers.push(["Cookie", kept.cookie]);
  if (kept.etag) headers.push(["If-None-Match", kept.etag]);
  const lines = ["GET /v1/index HTTP/1.1", ...headers.map(([n, v]) => `${n}: ${v}`), "", ""];
  return {
    kind: "index",
    scheme: "https",
    host: HOST,
    port: 443,
    bytes: lines.join("\r\n"),
    connection: { resumed: Boolean(kept.ticket), earlyData: false, clientCertificate: false, reused: false },
  };
}

// ---------------------------------------------------------------------------
// UV: what is fetched, and when it is used.
// ---------------------------------------------------------------------------

function newer(a, b) {
  const pa = a.split(".").map(Number);
  const pb = b.split(".").map(Number);
  for (let i = 0; i < Math.max(pa.length, pb.length); i += 1) {
    if ((pa[i] || 0) !== (pb[i] || 0)) return (pa[i] || 0) > (pb[i] || 0);
  }
  return false;
}

/**
 * Whether an index is used (UV2 to UV4). `held` is what the browser kept from the
 * last index it accepted: its serial number.
 */
export function acceptIndex(answer, held, today) {
  if (answer.status !== 200) return { used: false, why: `the host answered ${answer.status}; an answer other than 200 is a failed check (UC6)` };
  if (answer.length > 65536) return { used: false, why: "the answer is larger than an index may be (UC6)" };
  if (!answer.signed) return { used: false, why: "the signature does not fit (UV2)" };
  if (answer.index.serial < held.serial) return { used: false, why: "it is older than the index already held (UV3)" };
  if (answer.index.good_until < today) return { used: false, why: "its last day has passed (UV4)" };
  return { used: true, why: "signed, not older than the one held, and still good" };
}

/** Whether a fetched file is used (UV5). */
export function acceptFile(file, named) {
  if (file.length !== named.length) return { used: false, why: "its length is not the one the index names (UV5)" };
  if (file.sha256 !== named.sha256) return { used: false, why: "its SHA-256 is not the one the index names (UV5)" };
  return { used: true, why: "length and SHA-256 are those the index names" };
}

// ---------------------------------------------------------------------------
// UO: the two switches, and what one check asks for (UW1).
// ---------------------------------------------------------------------------

export const MODES = ["user-friendly", "privacy-first"];

export const SWITCHES = ["updates.automatic", "blocking.update_lists"];
const CHECK_NAME = { "updates.automatic": "the check for updates", "blocking.update_lists": "the updating of the lists" };

/**
 * What a qualified lawyer has answered in writing to question 1 of section 15, for each check:
 * "yes" (the check may be on before the person has been asked), "no", or null while there is no
 * written answer. Today there is none.
 */
export const ANSWER = { "updates.automatic": null, "blocking.update_lists": null };

/**
 * The defaults a release goes out with (UO2), each switch by itself. `wanted` is what the makers
 * would choose; a switch is on by default only where the written answer for that check is "yes".
 */
export function releaseDefaults(answer = ANSWER, wanted = { "updates.automatic": "on", "blocking.update_lists": "on" }) {
  const out = {};
  for (const name of SWITCHES) out[name] = wanted[name] === "on" && answer[name] === "yes" ? "on" : "off";
  return out;
}

/** The defaults of a new profile (UO2). One constant each, set for the release, the same in both modes. */
export function defaults(mode, answer = ANSWER) {
  if (!MODES.includes(mode)) throw new Error(`no such mode: ${mode}`);
  return releaseDefaults(answer);
}

/** UN4: what the short notice on step 1 states in a build with either check on by default. */
export const STEP_1_STATES = ["N1", "N2", "N3", "N5", "N9", "N10"];
/** How UN4 asks for each of them. */
export const STEP_1_HOW = { N2: "\"about once a day\" (N2)", N3: "a clause for N3" };

/** What a release with these defaults needs beside the switches: on step 1 (UN4) and on the welcome page (UO7). */
export function releaseNeeds(chosen) {
  const anyOn = SWITCHES.some((name) => chosen[name] === "on");
  return {
    step1: anyOn ? [...STEP_1_STATES] : [],
    welcomeAsks: SWITCHES.filter((name) => chosen[name] === "off"),
  };
}

/**
 * Why a release may not go out (UO2, UN4, UO7); an empty answer means that it may.
 * `release` is: the two defaults, the written answer for each check, the facts that the short
 * notice on step 1 states, and the switches that the welcome page asks about.
 */
export function releaseProblems({ chosen, answer, step1 = [], welcomeAsks = [] }) {
  const problems = [];
  for (const name of SWITCHES) {
    if (chosen[name] !== "on") continue;
    if (answer[name] === null) problems.push(`${CHECK_NAME[name]} is on by default, and no qualified lawyer has answered question 1 in writing (UO2)`);
    else if (answer[name] !== "yes") problems.push(`${CHECK_NAME[name]} is on by default, and the written answer does not allow that (UO2)`);
  }
  const needs = releaseNeeds(chosen);
  const silentOn = needs.step1.filter((fact) => !step1.includes(fact));
  if (silentOn.length > 0) problems.push(`a check is on by default, and the short notice on step 1 does not state ${silentOn.join(", ")} (UN4)`);
  for (const name of needs.welcomeAsks) if (!welcomeAsks.includes(name)) problems.push(`${CHECK_NAME[name]} is off by default, and the welcome page does not ask about it (UO7)`);
  for (const name of welcomeAsks) if (chosen[name] === "on") problems.push(`${CHECK_NAME[name]} is on by default, and the welcome page asks about it all the same (UO7)`);
  return problems;
}

// ---------------------------------------------------------------------------
// UO7: the question on the welcome page, and the date a person turned a switch on.
// ---------------------------------------------------------------------------

/**
 * A new profile, as far as the two switches go: their values, the defaults it was made with, and
 * the dates on which the person turned them on. A default is read once, here (UO2).
 */
export function newProfile(mode, answer = ANSWER) {
  const turnedOn = {};
  for (const name of SWITCHES) turnedOn[name] = null;
  const madeWith = defaults(mode, answer);
  return { settings: { ...madeWith }, madeWith, turnedOn };
}

/**
 * A later release opens a profile that exists (UO2): whatever its defaults are, it turns no switch
 * on, and it changes nothing that the person set. A check that is off stays off until its person
 * turns it on. One case is not specified, and this function leaves it as it finds it: a switch
 * that is on only because that was the default, opened by a release whose default is off.
 */
export function openedByLaterRelease(profile, answer) {
  void answer;
  return profile;
}

const LABEL = { "updates.automatic": "updates_switch", "blocking.update_lists": "lists_switch" };
const NOTE = { "updates.automatic": "updates_note", "blocking.update_lists": "lists_note" };

/**
 * The question on the welcome page (UO7): one switch for each check that was off by default when
 * the profile was made, each with its label and its note, and each in the state the profile has
 * it in. Nothing is chosen for the person. A copy that someone else updates has no switch for
 * updates (UO8), and its question is about the lists alone.
 */
export function question(profile, packaged = false) {
  return {
    switches: SWITCHES.filter((name) => profile.madeWith[name] === "off" && !(packaged && name === "updates.automatic")).map((name) => ({
      name,
      label: text(LABEL[name]),
      note: text(NOTE[name]),
      state: profile.settings[name],
    })),
  };
}

/** Leaving the welcome page, whatever was or was not turned on: nothing changes, and no answer is needed (UO7). */
export function leave(profile) {
  return profile;
}

/**
 * The person turns a switch, on the welcome page or in Settings: it is the same switch (UO1, UO7).
 * Turning it on writes the date into the profile; turning it off takes that date out again.
 * Nothing is sent at that moment (UO6). The door is not given the profile (UR2), so it cannot send the date.
 */
export function turn(profile, name, to, today) {
  if (!SWITCHES.includes(name)) throw new Error(`no such switch: ${name}`);
  if (to !== "on" && to !== "off") throw new Error(`no such value: ${to}`);
  if (profile.settings[name] === to) return profile;
  return {
    ...profile,
    settings: { ...profile.settings, [name]: to },
    turnedOn: { ...profile.turnedOn, [name]: to === "on" ? today : null },
  };
}

// ---------------------------------------------------------------------------
// UL1, UL2: what the host keeps of the requests it answers.
// ---------------------------------------------------------------------------

/**
 * What the host keeps of the requests it answers (UL1): a total for each day and each file.
 * An arrival is what the host sees while it answers: the address, the moment (a day and a time), the file.
 * The address and the moment are used for the answer and are kept nowhere (UL1); requests are
 * counted, never addresses (UL2).
 */
export function hostKeeps(arrivals) {
  const totals = new Map();
  for (const { moment, file } of arrivals) {
    const key = `${moment.slice(0, 10)} ${file}`;
    totals.set(key, (totals.get(key) || 0) + 1);
  }
  return [...totals].sort(([a], [b]) => (a < b ? -1 : 1)).map(([key, count]) => ({ day: key.slice(0, 10), file: key.slice(11), requests: count }));
}

/**
 * The requests of one check (UW1), given the two switches and what the browser holds.
 * The mode is taken, and not looked at: that is rule UO2, and the examples check it.
 */
export function requestsOfOneCheck({ mode, settings, running, held, platform, packaged = false, asked = false }, index = EXAMPLE_INDEX) {
  void mode;
  // "Check now" does once what the switch for updates would do (UO4, UW6).
  const updates = (settings["updates.automatic"] === "on" || asked) && !packaged;
  const lists = settings["blocking.update_lists"] === "on";
  if (!updates && !lists) return [];
  const out = ["O1"];
  if (lists && index.lists.sha256 !== held.lists) out.push("O2");
  if (updates && newer(index.browser[platform].version, running)) out.push("O3");
  return out;
}

// ---------------------------------------------------------------------------
// UW: when. Times are minutes since Monday 00:00 of a made-up week.
// ---------------------------------------------------------------------------

export const MINUTE = 1;
export const HOUR = 60;
export const DAY = 24 * HOUR;

export const TIMING = {
  period: 24 * HOUR, // UW2
  startDelay: [10, 70], // UW3: minutes after a start, when a check is due
  overdueAfter: 72 * HOUR, // UW4
  overdueDelay: [1, 5], // UW4: minutes after a start, when a check is long overdue
  spread: [0, 6 * HOUR], // UW2: added to the 24 hours
  retryDelay: [60, 120], // UW5: the pause after a try that failed
  triesInADay: 4, // UW5: the tries whose times are kept
  window: 24 * HOUR, // UW5: the age the oldest of them must have reached
  windowSpread: [0, 60], // UW5: added to that
};

const between = ([low, high], draw) => Math.round(low + draw * (high - low));

/**
 * UW8: what the profile keeps for the waits, as the browser reads it at `now`. A kept time that
 * lies later than the clock is taken as the present moment, and the browser writes that down.
 */
export function settle(state, now) {
  return {
    ...state,
    lastSuccess: state.lastSuccess === null ? null : Math.min(state.lastSuccess, now),
    tries: [...state.tries].map((t) => Math.min(t, now)).sort((a, b) => a - b).slice(-TIMING.triesInADay),
  };
}

/**
 * UW5, the pause: after a try that failed, no unasked try for one to two hours.
 * Counted from the kept time of that try, so a start does not end it (UW8).
 * Returns the moment the pause ends, or null if the last try worked or there was none.
 */
function pauseEnds(tries, last, draw) {
  if (tries.length === 0) return null;
  const latest = tries[tries.length - 1];
  if (last !== null && latest <= last) return null; // the last try is the check that worked
  return latest + between(TIMING.retryDelay, draw);
}

/**
 * UW5, the count: no unasked try until the oldest of the last four tries is 24 hours old, and
 * up to an hour more. Counted from the kept times of the tries, whatever set them off (UW8).
 * Returns that moment, or null if fewer than four tries are kept.
 */
function countFrees(tries, draw) {
  if (tries.length < TIMING.triesInADay) return null;
  return tries[0] + TIMING.window + between(TIMING.windowSpread, draw);
}

/**
 * When the next request for the index leaves (UW2 to UW6, UW8), and why.
 * `event` is one of: screen-finished, start, success, failure, wake, check-now, switched-on.
 * `draw` is a number from 0 to 1, drawn afresh each time (UW3).
 * `state` is what the profile keeps (the time of the last check that worked, the times of the
 * last four tries, the two switches, the record) and one thing that is not kept:
 * `firstRun`, whether the first-run screen was finished in this run, or the installer's answers
 * were taken over in it (UW4).
 */
export function nextCheck(state, event, now, draw) {
  if (!state.screenFinished) return { at: null, why: "The first-run screen is not finished: no request of any kind (UR5)" };
  if (event === "check-now") return { at: now, why: "The person asked: the same request, at once (UW6)" };
  if (state.settings["updates.automatic"] !== "on" && state.settings["blocking.update_lists"] !== "on") {
    return { at: null, why: "Both switches are off: no own request at all (UO4)" };
  }
  const { lastSuccess: last, tries } = settle(state, now);
  const dayAfter =
    state.lastSuccess !== null && state.lastSuccess > now
      ? "The kept time of the last check lies later than the clock, and is taken as the present moment: the next is 24 hours later, plus up to 6 hours (UW8)"
      : "Less than 24 hours since the last check that worked: the next is 24 hours after it, plus up to 6 hours (UW2)";
  let planned;
  let why;
  if (event === "success") {
    planned = now + TIMING.period + between(TIMING.spread, draw);
    why = "24 hours after a check that worked, plus up to 6 hours drawn at random (UW2)";
  } else if (event === "failure") {
    planned = now + between(TIMING.retryDelay, draw);
    why = "A failed check is tried again 1 to 2 hours later (UW5)";
  } else {
    const after = { "screen-finished": "the first-run screen is finished", start: "the start", wake: "the computer wakes", "switched-on": "the switch is turned on" }[event];
    if (after === undefined) throw new Error(`no such event: ${event}`);
    // UW4: a copy that has never checked is long overdue when the computer wakes or a switch is
    // turned on, except in the run of the first-run screen. After a start, whichever start it is,
    // and after the first-run screen, its check waits as in UW3.
    const firstRun = event === "screen-finished" || state.firstRun === true;
    const overdue = last === null ? (event === "wake" || event === "switched-on") && !firstRun : now - last > TIMING.overdueAfter;
    planned = now + between(overdue ? TIMING.overdueDelay : TIMING.startDelay, draw);
    if (!overdue && last === null && event === "start") why = "No check has ever worked: after a start the check still waits 10 to 70 minutes (UW3, UW4)";
    else if (!overdue) why = `A check is due: 10 to 70 minutes after ${after}, never at that moment itself (UW3)`;
    else if (last === null) why = `No check has ever worked: 1 to 5 minutes after ${after} (UW4)`;
    else why = `No check for more than 72 hours: 1 to 5 minutes after ${after} (UW4)`;
    // UW2: not within 24 hours of a check that worked. UW3 still holds: never in the 10 minutes after a start.
    if (last !== null && now < last + TIMING.period) {
      const day = last + TIMING.period + between(TIMING.spread, draw);
      if (day >= planned) {
        planned = day;
        why = dayAfter;
      } else {
        why = `The 24 hours since the last check that worked end within the wait after ${after}: the check waits those 10 to 70 minutes (UW2, UW3)`;
      }
    }
    // UW5, the pause: a start, a waking or a switch does not end it.
    const pause = pauseEnds(tries, last, draw);
    if (pause !== null && pause > planned) {
      planned = pause;
      why = "The last try failed: the next is 1 to 2 hours after it, whether or not the browser was started again (UW5)";
    }
  }
  // UW2: no unasked try within 24 hours of a check that worked, whatever failed since.
  if (last !== null && planned < last + TIMING.period) {
    planned = last + TIMING.period + between(TIMING.spread, draw);
    why = dayAfter;
  }
  // UW5, the count: the same rule for a browser that was left open and for one that was started again.
  const free = countFrees(tries, draw);
  if (free !== null && free > planned) {
    return { at: free, why: "The oldest of the last four tries is not yet a day old: the next waits until it is, plus up to an hour (UW5)" };
  }
  return { at: planned, why };
}

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
export function clock(minutes) {
  if (minutes === null) return "never";
  const day = Math.floor(minutes / DAY);
  const rest = minutes % DAY;
  const two = (n) => String(n).padStart(2, "0");
  const week = day >= 7 ? ` (week ${Math.floor(day / 7) + 1})` : "";
  return `${DAYS[day % 7]} ${two(Math.floor(rest / HOUR))}:${two(rest % HOUR)}${week}`;
}
export const at = (day, hour, minute = 0) => DAYS.indexOf(day) * DAY + hour * HOUR + minute;

// ---------------------------------------------------------------------------
// Section 10: the words in Settings. Proposals for the settings page (#79).
// ---------------------------------------------------------------------------

export const STRINGS = [
  ["about_version", "Version {version}", "Settings, About: the version that is running"],
  ["about_newest", "This is the newest version.", "About, after a check that found nothing newer"],
  ["about_waiting", "Version {version} has been downloaded. It is installed when you next start the browser.", "About, and the line in the menu, when a package is waiting"],
  ["about_last", "Last checked: {when}", "About, beside the version; {when} is a day and a time, or \"never\""],
  ["about_failed", "Updates could not be checked since {date}.", "About, and a line in the menu, after 14 days without a check that worked (UV4)"],
  ["updates_switch", "Check for updates automatically", "About: the switch for `updates.automatic`"],
  [
    "updates_note",
    "About once a day, this browser asks its makers' server whether there is a newer version, and downloads it if there is. The question is the same from every copy of this browser and says nothing about you. A download shows only which kind of computer it is for. The server sees the internet address it comes from, as every server does.",
    "About: under the switch, whatever its state",
  ],
  ["updates_off", "Automatic checks are off. This browser learns of security fixes only when you press \"Check now\".", "About: under the note, while the switch is off"],
  ["check_now", "Check now", "About: button"],
  ["packaged_note", "Updates for this copy come from where you installed it.", "About, in a build that an outside packager updates (UO8); it takes the place of the switch"],
  ["lists_switch", "Keep the blocking lists up to date", "Settings, Privacy and protection, with blocking: the switch for `blocking.update_lists`"],
  [
    "lists_note",
    "About once a day, this browser asks its makers' server for newer lists of ads and trackers to block. The request is the same from every copy of this browser and says nothing about you. The server sees the internet address it comes from, as every server does.",
    "Privacy and protection: under the switch, whatever its state",
  ],
  ["lists_date", "Lists from {date}", "Privacy and protection: beside the switch; the date of the lists file that is in use"],
  ["lists_off", "The lists are not being updated. Ads and trackers that are newer than {date} may not be blocked.", "Privacy and protection: under the note, while the switch is off"],
];

export const text = (name) => {
  const row = STRINGS.find(([n]) => n === name);
  if (!row) throw new Error(`no such string: ${name}`);
  return row[1];
};

/** The checks on the words (UO3, and FX3 and FX4 of the first-run screen). */
export function checkStrings() {
  const problems = [];
  for (const [name, words] of STRINGS) {
    if (/donat/i.test(words)) problems.push(`${name}: mentions donations`);
    if (/preck|sisu|servo/i.test(words)) problems.push(`${name}: holds a name`);
    if (/PLACEHOLDER/.test(words)) problems.push(`${name}: a placeholder`);
  }
  for (const name of ["updates_note", "lists_note"]) {
    const words = text(name);
    if (!/makers' server/.test(words)) problems.push(`${name}: does not say to whom`);
    if (!/internet address/.test(words)) problems.push(`${name}: does not say that the address is seen`);
    if (!/once a day/.test(words)) problems.push(`${name}: does not say how often`);
  }
  if (!/kind of computer/.test(text("updates_note"))) problems.push("updates_note: does not say what a download shows");
  for (const name of ["updates_switch", "lists_switch"]) {
    if (/\b(on|off)\b/i.test(text(name))) problems.push(`${name}: a label that names a state`);
  }
  return problems;
}

/** Wraps text for a drawing. */
export function wrap(words, width, indent = "") {
  const out = [];
  let line = indent;
  for (const word of words.split(" ")) {
    if (line.trim().length > 0 && (line + " " + word).length > width) {
      out.push(line);
      line = indent + word;
    } else {
      line = line.trim().length > 0 ? `${line} ${word}` : indent + word;
    }
  }
  if (line.trim().length > 0) out.push(line);
  return out;
}
