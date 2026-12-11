/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// A model of the requests the browser makes on its own (docs/design/own-requests.md).
// It is a throwaway: it is not part of the browser, and nothing depends on it.
// Each part is marked with the rules of the document that it carries out.

// ---------------------------------------------------------------------------
// Made-up values. Only their form is fixed by the document.
// ---------------------------------------------------------------------------

/** The one host (UR3). Made up: the makers have no host yet. */
export const HOST = "updates.example.org";
/** Stands for the application's name, which comes from one constant and is undecided. */
export const APPLICATION = "{application}";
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
    when: "About once a day while the browser runs, at a moment drawn at random: not within 24 hours of a check that worked, and at most four tries in 24 hours (UW2 to UW5); and when the person presses \"Check now\"",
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

/** The header fields of every own request, in this order, and no others (UC2). */
export const HEADERS = [
  ["Host", HOST],
  ["User-Agent", APPLICATION],
  ["Accept-Encoding", "identity"],
  ["Connection", "close"],
];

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
    sample: (r) => setHeader(r, "User-Agent", `${APPLICATION}/1.4.1`),
  },
  {
    id: "the system, its version or the kind of processor",
    why: "The same; the index holds the entries for every kind of computer. One request has to show the kind of computer, and shows nothing else of it: O3 asks for the package that is built for it (UC1)",
    seen: (c, r) => /[();]|windows|linux|mac|x86|arm|win64/i.test(value(r, "User-Agent")),
    sample: (r) => setHeader(r, "User-Agent", `${APPLICATION} (Windows NT 10.0; Win64; x64)`),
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
    id: "any other header field",
    why: "Four fields are enough (UC2); a fifth is where the next value would go",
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
function setHeader(r, name, text) {
  return { ...r, headers: r.headers.map(([n, v]) => (n === name ? [n, text] : [n, v])) };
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
    ["User-Agent", `Mozilla/5.0 (${system}; rv:153.0) Servo/${who.version} Firefox/153.0`],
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

/** The defaults (UO2). One constant each, the same in both modes. */
export function defaults(mode) {
  if (!MODES.includes(mode)) throw new Error(`no such mode: ${mode}`);
  return { "updates.automatic": "on", "blocking.update_lists": "on" };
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
  retryDelay: [60, 120], // UW5
  triesInADay: 4, // UW5
};

const between = ([low, high], draw) => Math.round(low + draw * (high - low));

/**
 * UW5: no more than four tries in any 24 hours, whatever sets them off.
 * Returns the earliest moment a try planned for `planned` may be made, or null if it may stand.
 */
function heldBack(state, planned, draw) {
  const recent = state.tries.filter((t) => planned - t < DAY).sort((a, b) => a - b);
  if (recent.length < TIMING.triesInADay) return null;
  const free = recent[recent.length - TIMING.triesInADay] + DAY;
  return free > planned ? free + between([0, 60], draw) : null;
}

/**
 * When the next request for the index leaves (UW2 to UW6), and why.
 * `event` is one of: start, success, failure, wake, check-now, switched-on.
 * `draw` is a number from 0 to 1, drawn afresh each time (UW3).
 */
export function nextCheck(state, event, now, draw) {
  if (!state.screenFinished) return { at: null, why: "The first-run screen is not finished: no request of any kind (UR5)" };
  if (event === "check-now") return { at: now, why: "The person asked: the same request, at once (UW6)" };
  if (state.settings["updates.automatic"] !== "on" && state.settings["blocking.update_lists"] !== "on") {
    return { at: null, why: "Both switches are off: no own request at all (UO4)" };
  }
  if (event === "success") {
    return { at: now + TIMING.period + between(TIMING.spread, draw), why: "24 hours after a check that worked, plus up to 6 hours drawn at random (UW2)" };
  }
  if (event === "failure") {
    const recent = state.tries.filter((t) => now - t < DAY).length;
    if (recent >= TIMING.triesInADay) {
      return { at: now + TIMING.period + between(TIMING.spread, draw), why: "Four tries in 24 hours failed: the next is a day later (UW5)" };
    }
    return { at: now + between(TIMING.retryDelay, draw), why: "A failed check is tried again 1 to 2 hours later (UW5)" };
  }
  // start, wake, switched-on
  const after = { start: "the start", wake: "the computer wakes", "switched-on": "the switch is turned on" }[event];
  const last = state.lastSuccess;
  if (last !== null && now < last + TIMING.period) {
    const at = last + TIMING.period + between(TIMING.spread, draw);
    return { at, why: "Less than 24 hours since the last check: the next is 24 hours after it, plus up to 6 hours (UW2)" };
  }
  const overdue = last !== null && now - last > TIMING.overdueAfter;
  const planned = now + between(overdue ? TIMING.overdueDelay : TIMING.startDelay, draw);
  const later = heldBack(state, planned, draw);
  if (later !== null) {
    return { at: later, why: "Four tries were made in the last 24 hours: the next waits until the oldest of them is a day old (UW5)" };
  }
  if (overdue) return { at: planned, why: `No check for more than 72 hours: 1 to 5 minutes after ${after} (UW4)` };
  return { at: planned, why: `A check is due: 10 to 70 minutes after ${after}, never at that moment itself (UW3)` };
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
