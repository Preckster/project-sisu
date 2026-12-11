/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Prints the tables, the requests and the drawings of docs/design/own-requests.md,
// each under "== Section ... ==", and ends with the model's own checks.

import {
  APPLICATION,
  EXAMPLE_INDEX,
  HEADERS,
  HOST,
  HOUR,
  KINDS,
  MODES,
  NEVER,
  PLATFORMS,
  STRINGS,
  TIMING,
  acceptFile,
  acceptIndex,
  at,
  checkStrings,
  clock,
  copy,
  defaults,
  door,
  findMarks,
  nextCheck,
  parsed,
  rebuild,
  requestsOfOneCheck,
  text,
  throughPageLoading,
  wrap,
} from "./model.mjs";

const problems = [];
const check = (ok, what) => {
  if (!ok) problems.push(what);
};
const section = (name) => console.log(`\n== ${name} ==`);
const row = (...cells) => console.log(`| ${cells.join(" | ")} |`);
const head = (...cells) => {
  row(...cells);
  row(...cells.map(() => "---"));
};
const cell = (words) => String(words).replace(/\|/g, "\\|");

// ---------------------------------------------------------------------------
section("Section 3.2: the three requests");
head("#", "Name", "What is fetched", "Address", "When", "Made only with");
for (const kind of KINDS) {
  const path = kind.kind === "index" ? "/v1/index" : kind.kind === "lists" ? "/v1/lists/{SHA-256 of the file}" : "/v1/packages/{name of the file}";
  row(kind.id, kind.name, kind.what, `\`https://${HOST}${path}\``, kind.when, kind.needs);
}
check(KINDS.length === 3, "the closed list does not hold three requests");

// ---------------------------------------------------------------------------
section("Section 5.1: the three requests, byte for byte");
const shown = [
  ["O1, the index", door("index")],
  ["O2, the lists file (the address comes from the index)", door("lists")],
  [`O3, the package for ${PLATFORMS[0]} (the address comes from the index)`, door("package", EXAMPLE_INDEX, PLATFORMS[0])],
];
shown.forEach(([title, request], i) => {
  if (i > 0) console.log("");
  console.log(`# ${title}`);
  console.log(request.bytes.replace(/\r\n/g, "\n").trimEnd());
});
// The request for the index, written out here a second time, as test UT1 will hold it.
const GOLDEN_O1 = "GET /v1/index HTTP/1.1\r\nHost: updates.example.org\r\nUser-Agent: {application}\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n";
check(door("index").bytes === GOLDEN_O1, "the request for the index is not the one written out in examples.mjs");
check(HOST === "updates.example.org" && APPLICATION === "{application}", "the made-up host or the stand-in for the name changed");
for (const [, request] of shown) {
  check(findMarks(request, EXAMPLE_INDEX, PLATFORMS[0]).length === 0, `the door's own request has a mark: ${request.kind}`);
  check(parsed(request).headers.length === HEADERS.length, "a request has more or fewer than four header fields");
}

// ---------------------------------------------------------------------------
section("Section 5.3: never in a request");
head("Never in an own request", "Why", "The checker finds it");
const index = door("index");
let caught = 0;
for (const never of NEVER) {
  const changed = never.sample(parsed(index), index);
  const marked = rebuild(index, { ...parsed(index), ...changed });
  const marks = findMarks(marked);
  const found = marks.includes(never.id);
  if (found) caught += 1;
  check(found, `the checker does not find: ${never.id}`);
  row(cell(never.id[0].toUpperCase() + never.id.slice(1)), cell(never.why), found ? "yes" : "NO");
}

// ---------------------------------------------------------------------------
section("Section 6.1: an index");
console.log(JSON.stringify(EXAMPLE_INDEX, null, 2));

// ---------------------------------------------------------------------------
section("Section 6.3: answers, worked");
head("#", "The host answers", "Used", "Why");
const held = { serial: 411 };
const good = { status: 200, length: 1280, signed: true, index: EXAMPLE_INDEX };
const answers = [
  ["The index of the example, signed", good, true],
  ["The same index, with a signature that does not fit", { ...good, signed: false }, false],
  ["An index with serial number 409, properly signed: an old one, sent again", { ...good, index: { ...EXAMPLE_INDEX, serial: 409 } }, false],
  ["A properly signed index whose last day was 1 March 2027", { ...good, index: { ...EXAMPLE_INDEX, good_until: "2027-03-01" } }, false],
  ["A redirect (302) to another address", { ...good, status: 302 }, false],
  ["\"Not modified\" (304)", { ...good, status: 304 }, false],
  ["An answer of 2 MB where an index is expected", { ...good, length: 2 * 1024 * 1024 }, false],
];
answers.forEach(([what, answer, expected], i) => {
  const result = acceptIndex(answer, held, "2027-03-03");
  check(result.used === expected, `answer ${i + 1} was ${result.used ? "used" : "refused"}`);
  row(i + 1, what, result.used ? "yes" : "no", result.why[0].toUpperCase() + result.why.slice(1));
});
const files = [
  ["A lists file with the length and the SHA-256 that the index names", { length: EXAMPLE_INDEX.lists.length, sha256: EXAMPLE_INDEX.lists.sha256 }, EXAMPLE_INDEX.lists, true],
  ["A lists file of the right length with another SHA-256", { length: EXAMPLE_INDEX.lists.length, sha256: "00".repeat(32) }, EXAMPLE_INDEX.lists, false],
  ["A package that is shorter than the index says", { length: 1000, sha256: EXAMPLE_INDEX.browser[PLATFORMS[0]].sha256 }, EXAMPLE_INDEX.browser[PLATFORMS[0]], false],
];
files.forEach(([what, file, named, expected], i) => {
  const result = acceptFile(file, named);
  check(result.used === expected, `file ${i + 1} was ${result.used ? "used" : "refused"}`);
  row(answers.length + i + 1, what, result.used ? "yes" : "no", result.why[0].toUpperCase() + result.why.slice(1));
});

// ---------------------------------------------------------------------------
section("Section 7.2: worked days");
head("#", "What happens", "Last check that worked", "The next request for the index", "Why");
const on = { "updates.automatic": "on", "blocking.update_lists": "on" };
const off = { "updates.automatic": "off", "blocking.update_lists": "off" };
const base = { screenFinished: true, settings: on, lastSuccess: null, tries: [] };
const days = [
  ["The first-run screen has been open for two hours", { ...base, screenFinished: false }, "start", at("Mon", 9), 0.5, null],
  ["The screen is finished on Monday at 09:00; the browser has never checked", base, "start", at("Mon", 9), 0.5, at("Mon", 9, 40)],
  ["That check worked, and the browser stays open", { ...base, lastSuccess: at("Mon", 9, 40) }, "success", at("Mon", 9, 40), 0.25, at("Tue", 11, 10)],
  ["The browser was closed on Monday evening and is started on Tuesday at 08:00", { ...base, lastSuccess: at("Mon", 9, 40) }, "start", at("Tue", 8), 0.5, at("Tue", 12, 40)],
  ["It is started on Wednesday at 08:00, and has not checked since Monday", { ...base, lastSuccess: at("Mon", 9, 40) }, "start", at("Wed", 8), 0.1, at("Wed", 8, 16)],
  ["It is started on Friday at 18:00 for a few minutes, and has not checked since Monday", { ...base, lastSuccess: at("Mon", 9, 40) }, "start", at("Fri", 18), 0.5, at("Fri", 18, 3)],
  ["The check of Wednesday 08:16 fails: there is no network", { ...base, lastSuccess: at("Mon", 9, 40), tries: [at("Wed", 8, 16)] }, "failure", at("Wed", 8, 16), 0.5, at("Wed", 9, 46)],
  [
    "The fourth try of that day fails as well, at 13:10",
    { ...base, lastSuccess: at("Mon", 9, 40), tries: [at("Wed", 8, 16), at("Wed", 9, 46), at("Wed", 11, 20), at("Wed", 13, 10)] },
    "failure",
    at("Wed", 13, 10),
    0,
    at("Thu", 13, 10),
  ],
  ["Both switches are off, and the browser runs all week", { ...base, settings: off, lastSuccess: at("Mon", 9, 40) }, "start", at("Tue", 8), 0.5, null],
  ["The person presses \"Check now\" on Tuesday at 15:00", { ...base, lastSuccess: at("Tue", 11, 10) }, "check-now", at("Tue", 15), 0.5, at("Tue", 15)],
  ["The computer wakes on Thursday at 07:00 with the browser open; the last check was on Tuesday", { ...base, lastSuccess: at("Tue", 15) }, "wake", at("Thu", 7), 0.9, at("Thu", 8, 4)],
  ["Both switches were off; the person turns one on, on Saturday at 10:00", { ...base, lastSuccess: null }, "switched-on", at("Sat", 10), 0, at("Sat", 10, 10)],
  [
    "The host cannot be reached all Wednesday, four tries have failed, and the browser is started again at 16:00",
    { ...base, lastSuccess: at("Mon", 9, 40), tries: [at("Wed", 8, 16), at("Wed", 9, 46), at("Wed", 11, 20), at("Wed", 13, 10)] },
    "start",
    at("Wed", 16),
    0.5,
    at("Thu", 8, 46),
  ],
];
days.forEach(([what, state, event, now, draw, expected], i) => {
  const result = nextCheck(state, event, now, draw);
  check(result.at === expected, `worked day ${i + 1} ends at ${clock(result.at)}, not at ${clock(expected)}`);
  row(i + 1, what, clock(state.lastSuccess), result.at === null ? "none" : clock(result.at), result.why);
});

// What must hold for every draw (UW2 to UW5).
let draws = 0;
for (let d = 0; d <= 10; d += 1) {
  const draw = d / 10;
  for (const last of [null, at("Mon", 9, 40)]) {
    for (const now of [at("Mon", 10), at("Tue", 8), at("Wed", 8), at("Fri", 18), at("Sun", 23, 59)]) {
      if (last !== null && now < last) continue;
      draws += 1;
      const state = { ...base, lastSuccess: last };
      const result = nextCheck(state, "start", now, draw);
      check(result.at - now >= 1, "a check at the very moment of a start");
      const overdue = last !== null && now - last > TIMING.overdueAfter;
      if (!overdue) check(result.at - now >= 10, "a check sooner than 10 minutes after a start, though not overdue");
      if (last !== null) check(result.at - last >= TIMING.period, "two automatic checks within 24 hours");
      const next = nextCheck(state, "success", now, draw);
      check(next.at - now >= TIMING.period && next.at - now <= TIMING.period + 6 * HOUR, "the check after one that worked is not 24 to 30 hours later");
    }
  }
}
// However often the browser is started while the host is down, no fifth try within 24 hours (UW5).
{
  const tries = [];
  let now = at("Wed", 8);
  for (let start = 0; start < 12; start += 1) {
    const result = nextCheck({ ...base, lastSuccess: at("Mon", 9, 40), tries }, "start", now, (start % 11) / 10);
    tries.push(result.at);
    tries.sort((a, b) => a - b);
    for (const t of tries) check(tries.filter((u) => u >= t && u - t < 24 * HOUR).length <= TIMING.triesInADay, "more than four tries within 24 hours");
    now += 45;
  }
}
check(nextCheck({ ...base, settings: off }, "check-now", at("Mon", 9), 0).at === at("Mon", 9), "\"Check now\" does nothing with both switches off");
check(nextCheck({ ...base, settings: off }, "start", at("Mon", 9), 0).at === null, "a check without being asked, with both switches off");
check(nextCheck({ ...base, screenFinished: false }, "check-now", at("Mon", 9), 0).at === null, "a check before the first-run screen is finished");

// ---------------------------------------------------------------------------
section("Section 9.2: the switches");
head("Automatic updates", "Updating the lists", "Nothing is newer", "The lists are newer", "The browser is newer", "Both are newer");
const situations = [
  { running: "1.4.2", lists: EXAMPLE_INDEX.lists.sha256 },
  { running: "1.4.2", lists: "an older file" },
  { running: "1.4.1", lists: EXAMPLE_INDEX.lists.sha256 },
  { running: "1.4.1", lists: "an older file" },
];
const say = (list) => (list.length === 0 ? "no request" : list.join(", "));
let combinations = 0;
for (const updates of ["on", "off"]) {
  for (const lists of ["on", "off"]) {
    const cells = situations.map((situation) => {
      const answers = MODES.map((mode) =>
        say(
          requestsOfOneCheck({
            mode,
            settings: { "updates.automatic": updates, "blocking.update_lists": lists },
            running: situation.running,
            held: { lists: situation.lists },
            platform: PLATFORMS[0],
          }),
        ),
      );
      combinations += MODES.length;
      check(answers[0] === answers[1], "the mode changes what a check asks for");
      return answers[0];
    });
    row(updates, lists, ...cells);
  }
}
for (const lists of ["on", "off"]) {
  const cells = situations.map((situation) => {
    const answers = MODES.map((mode) =>
      say(
        requestsOfOneCheck({
          mode,
          settings: { "updates.automatic": "off", "blocking.update_lists": lists },
          running: situation.running,
          held: { lists: situation.lists },
          platform: PLATFORMS[0],
          asked: true,
        }),
      ),
    );
    combinations += MODES.length;
    check(answers[0] === answers[1], "the mode changes what \"Check now\" asks for");
    check(lists === "on" || !answers[0].includes("O2"), "\"Check now\" fetches lists that are switched off");
    return answers[0];
  });
  row("off, and the person presses \"Check now\"", lists, ...cells);
}
const packagedCells = situations.map((situation) => {
  const answers = MODES.map((mode) =>
    say(requestsOfOneCheck({ mode, settings: on, running: situation.running, held: { lists: situation.lists }, platform: PLATFORMS[1], packaged: true })),
  );
  combinations += MODES.length;
  check(answers[0] === answers[1], "the mode changes what a copy that someone else updates asks for");
  return answers[0];
});
row("none: a copy that someone else updates (UO8)", "on", ...packagedCells);
check(packagedCells.every((c) => !c.includes("O3")), "a copy that someone else updates fetches a package");
for (const mode of MODES) {
  const d = defaults(mode);
  check(d["updates.automatic"] === "on" && d["blocking.update_lists"] === "on", "a default differs by mode");
}

// ---------------------------------------------------------------------------
const WIDTH = 76;
const line = (left, right = "") => {
  const gap = WIDTH - 2 - left.length - right.length;
  return `| ${left}${" ".repeat(Math.max(1, gap))}${right} |`;
};
const frame = () => `+${"-".repeat(WIDTH)}+`;
const note = (name) => wrap(text(name), WIDTH - 8, "    ").map((l) => line(l));

section("Section 10.1: About");
console.log(frame());
console.log(line("About"));
console.log(line(`  ${text("about_version").replace("{version}", EXAMPLE_INDEX.browser[PLATFORMS[0]].version)}`, text("about_last").replace("{when}", "today, 09:40")));
console.log(line(`  ${text("about_newest")}`, `[ ${text("check_now")} ]`));
console.log(line(""));
console.log(line(`  ${text("updates_switch")}`, "[ on ]"));
note("updates_note").forEach((l) => console.log(l));
console.log(frame());

section("Section 10.2: Privacy and protection");
console.log(frame());
console.log(line("Privacy and protection"));
console.log(line("  ... the protection mode and its settings, and blocking ..."));
console.log(line(""));
console.log(line(`  ${text("lists_switch")}`, "[ off ]"));
note("lists_note").forEach((l) => console.log(l));
console.log(line(`    ${text("lists_date").replace("{date}", "2 March 2027")}`));
wrap(text("lists_off").replace("{date}", "2 March 2027"), WIDTH - 8, "    ").forEach((l) => console.log(line(l))); // the date is the one of the lists in the index
console.log(frame());

section("Section 10.3: the words");
head("Name", "Text", "Where");
for (const [name, words, where] of STRINGS) row(`\`${name}\``, cell(words), cell(where));
for (const problem of checkStrings()) check(false, problem);

// ---------------------------------------------------------------------------
section("Section 11.1: the facts");
const RULES = new Set([
  ...["UR1", "UR2", "UR3", "UR4", "UR5", "UR6", "UR7"],
  ...["UC1", "UC2", "UC3", "UC4", "UC5", "UC6", "UC7", "UC8", "UC9"],
  ...["UV1", "UV2", "UV3", "UV4", "UV5", "UV6", "UV7", "UV8"],
  ...["UW1", "UW2", "UW3", "UW4", "UW5", "UW6", "UW7"],
  ...["UL1", "UL2", "UL3", "UL4"],
  ...["UO1", "UO2", "UO3", "UO4", "UO5", "UO6", "UO7", "UO8"],
  ...["UN1", "UN2", "UN3"],
]);
const TESTS = new Set(["UT1", "UT2", "UT3", "UT4", "UT5", "UT6", "UT7", "UT8", "UT9", "UT10"]);
const FACTS = [
  ["The browser makes three kinds of request on its own, all to one host of its makers: for the index, for the lists file and for a newer version. It makes no other request that neither a page nor the person asked for", "UR1, UR3", "UT1, UT7"],
  ["It asks for the index about once a day while it is running, at a moment drawn at random and never at the moment it starts. After a check that worked it does not ask again for 24 hours, unless the person presses \"Check now\". A check that failed is tried again, with at most four tries in 24 hours", "UW2, UW3, UW5, UW6", "UT6"],
  ["The requests for the index and for the lists file are the same from every copy of the browser. The request for a newer version is the same from every copy on the same kind of computer. None holds an identifier, the version that is running, a language, a date, a setting, or anything else read from the profile", "UC1, UC2, UC3", "UT1, UT2"],
  ["No cookie is sent or kept. Nothing the host sends is kept, except the files themselves once they have been checked", "UC4, UC6, UV2, UV5", "UT3, UT4"],
  ["The host sees the internet (IP) address that each request comes from, and the time, as every server does", "Section 8.1", "none: it is how the network works"],
  ["Who runs the host, what it records of a request, and for how long: **to be supplied by the owner when the host is set up**", "UL1, UL4", "UT10"],
  ["The download of a newer version shows the host which kind of computer it is for, and nothing else about the computer. No request says which version was running", "UC1, UC5", "UT2"],
  ["From the number of requests, the makers can tell roughly how many copies of the browser are in use. The count says nothing about any one of them", "UL2", "UT10"],
  ["Each of the two checks can be switched off in Settings. With both off, the browser contacts its makers' host only when the person presses \"Check now\"", "UO1, UO4, UW6", "UT5"],
  ["In a new profile both checks are on from the first start, in both protection modes, until the person switches them off", "UO2, UN3", "UT5"],
  ["A check that fails is reported to nobody", "UC8", "UT4"],
  ["No request is made before the first-run screen is finished", "UR5", "UT5"],
  ["The lists come from the makers' host and from nowhere else: the people who write the lists are not contacted", "UV7", "UT7"],
  ["To reach the host, the computer looks up its name, as it does for any site. Whoever answers such lookups, and the network on the way, can see that this browser is in use there. On Windows and macOS the system may also ask the issuer of the host's certificate whether it is still good", "Section 8.1, UC7", "none: not observed (section 17)"],
];
head("#", "Fact", "Rules", "Shown by");
FACTS.forEach(([fact, rules, tests], i) => {
  for (const rule of rules.split(", ")) if (/^U[A-Z]\d/.test(rule)) check(RULES.has(rule), `fact N${i + 1} names a rule that does not exist: ${rule}`);
  for (const test of tests.split(", ")) if (/^UT\d/.test(test)) check(TESTS.has(test), `fact N${i + 1} names a test that does not exist: ${test}`);
  row(`N${i + 1}`, fact, rules, tests);
});

// ---------------------------------------------------------------------------
section("Section 12.2: two copies, two days");
const copies = [
  copy("A", { profile: "a new one", language: "en-GB", mode: "user-friendly", version: "1.4.1", platform: "windows-x86_64", day: "Monday" }),
  copy("B", { profile: "another new one", language: "sv-SE", mode: "privacy-first", version: "1.4.1", platform: "windows-x86_64", day: "Monday" }),
  copy("A again", { profile: "the profile of A", language: "en-GB", mode: "user-friendly", version: "1.4.1", platform: "windows-x86_64", day: "Tuesday" }),
  copy("C", { profile: "a third", language: "de-DE", mode: "user-friendly", version: "1.3.0", platform: "linux-x86_64", day: "Thursday" }),
];
head("Copy", "Profile", "Language of the system", "Mode", "Version", "Computer", "Day", "Its request for the index, through the door", "The same request, dressed as the engine dresses a page's");
const first = door("index").bytes;
copies.forEach((who, i) => {
  // The door is not given the copy: it has no way to ask for it (UR2).
  const request = door("index");
  const marks = findMarks(request);
  check(marks.length === 0 && request.bytes === first, `copy ${who.name} sends something of its own through the door`);
  const kept = i === 2 ? { cookie: "id=3f6c2a1e", etag: '"u-3f6c2a1e"', ticket: true } : {};
  const naive = findMarks(throughPageLoading(who, kept));
  check(naive.length > 0, "the checker passes a request dressed as a page's");
  row(who.name, who.profile, who.language, who.mode, who.version, who.platform, who.day, "the constant of section 5.1; no mark", `${naive.length} marks: ${naive.join("; ")}`);
});
const naiveBytes = copies.map((who) => throughPageLoading(who).bytes);
check(new Set(naiveBytes).size > 1, "requests dressed as a page's do not differ between the copies");

// ---------------------------------------------------------------------------
section("Section 12.3: a host that tries");
head("#", "The stand-in host", "What the browser must do", "What the test looks at");
const tries = [
  ["answers the index with a `Set-Cookie` that holds an identifier", "Keep nothing of it", "The next request, a day later: no `Cookie`"],
  ["answers with `ETag` and `Last-Modified`", "Keep neither", "The next request: no `If-None-Match`, no `If-Modified-Since`"],
  ["hands out a ticket for taking the secure connection up again", "Not use it", "The next connection: a full greeting, with no ticket and no early data in it"],
  ["asks for a certificate from the browser", "Send none", "The connection: no certificate from the browser"],
  ["answers 401 and asks for a name and password", "Treat it as a failed check", "No second request with `Authorization`; nothing asked of the person"],
  ["answers 302 to another host", "Not follow it", "No connection to the other host"],
  ["answers 302 to its own address with a token in it", "Not follow it", "No request for that address, now or a day later"],
  ["answers with `Strict-Transport-Security`, `Alt-Svc` and `Clear-Site-Data`", "Take no notice", "The next request: the same host, port and bytes"],
  ["keeps the connection open after the answer", "Close it", "The next request arrives on a new connection"],
  ["answers very slowly, or without end", "Give up after a fixed time and a fixed size", "The connection is closed; the check counts as failed; nothing is reported"],
];
tries.forEach(([offer, must, looks], i) => row(i + 1, `... ${offer}`, must, looks));
// In the model the door is given nothing and keeps nothing, so the next request is the constant.
check(door("index").bytes === first && findMarks(door("index")).length === 0, "the second request differs from the first");

// ---------------------------------------------------------------------------
section("Check");
console.log(`own requests: ${KINDS.length}; header fields in each: ${HEADERS.length}; host: ${HOST}; user agent: ${APPLICATION}`);
console.log(`things that are never in a request: ${NEVER.length}; found by the checker when put in on purpose: ${caught}`);
console.log(`answers and files worked: ${answers.length + files.length}; worked days: ${days.length}; cases of a start and a draw tried: ${draws}`);
console.log(`switches: ${combinations} combinations of mode, switches and situation, the same in both modes`);
console.log(`strings: ${STRINGS.length}; facts for the notice: ${FACTS.length}; copies compared: ${copies.length}`);
if (problems.length > 0) {
  console.log(`FAILED: ${problems.length} problem(s)`);
  for (const problem of problems) console.log(`- ${problem}`);
  process.exit(1);
}
console.log("all checks passed");
