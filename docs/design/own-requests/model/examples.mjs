// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Prints the tables, the requests and the drawings of docs/design/own-requests.md,
// each under "== Section ... ==", and ends with the model's own checks.

import {
  ANSWER,
  EXAMPLE_INDEX,
  HEADERS,
  HOST,
  HOUR,
  KINDS,
  MODES,
  NEEDED_BY,
  NEVER,
  PLATFORMS,
  STEP_1_HOW,
  STEP_1_STATES,
  STRINGS,
  SWITCHES,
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
  hostKeeps,
  leave,
  newProfile,
  nextCheck,
  openedByLaterRelease,
  parsed,
  question,
  rebuild,
  releaseDefaults,
  releaseNeeds,
  releaseProblems,
  requestsOfOneCheck,
  settle,
  text,
  throughPageLoading,
  turn,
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
const GOLDEN_O1 = "GET /v1/index HTTP/1.1\r\nHost: updates.example.org\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n";
check(door("index").bytes === GOLDEN_O1, "the request for the index is not the one written out in examples.mjs");
// The other two differ from it in their first line alone, and are held here a second time as well.
const GOLDEN_O2 = GOLDEN_O1.replace("GET /v1/index ", "GET /v1/lists/5f1c0a6f6d1e7a0c8b1d6c0e2f9a4b3c7d8e9f00112233445566778899aabbcc ");
const GOLDEN_O3 = GOLDEN_O1.replace("GET /v1/index ", "GET /v1/packages/browser-1.4.2-windows-x86_64.exe ");
check(door("lists").bytes === GOLDEN_O2, "the request for the lists is not the one written out in examples.mjs");
check(door("package", EXAMPLE_INDEX, "windows-x86_64").bytes === GOLDEN_O3, "the request for the package is not the one written out in examples.mjs");
check(HOST === "updates.example.org", "the made-up host changed");
// UC2: three header fields, each needed by the message or by the file, and no `User-Agent`.
check(HEADERS.length === 3, "the list of header fields does not hold three");
// Which of the two needs each field, written out here a second time.
const NEEDED = { Host: "the message", "Accept-Encoding": "the file", Connection: "the message" };
check(JSON.stringify(NEEDED_BY) === JSON.stringify(NEEDED), "what needs each header field is not what examples.mjs holds");
check(HEADERS.map(([name]) => name).join() === Object.keys(NEEDED).join(), "a header field that neither the message nor the file needs, or one of the three is missing");
for (const [, request] of shown) {
  check(findMarks(request, EXAMPLE_INDEX, PLATFORMS[0]).length === 0, `the door's own request has a mark: ${request.kind}`);
  check(parsed(request).headers.length === 3, "a request has more or fewer than three header fields");
  check(!/user-agent/i.test(request.bytes), `a request has a User-Agent field: ${request.kind}`);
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
head("#", "What happens", "Last check that worked", "Draw", "The next request for the index", "Why");
const on = { "updates.automatic": "on", "blocking.update_lists": "on" };
const off = { "updates.automatic": "off", "blocking.update_lists": "off" };
const base = { screenFinished: true, firstRun: false, settings: on, lastSuccess: null, tries: [] };
// The four tries of a Wednesday on which the host cannot be reached (rows 7, 8, 13 and 15).
const WEDNESDAY = [at("Wed", 8, 16), at("Wed", 9, 46), at("Wed", 11, 20), at("Wed", 13, 10)];
const monday = { ...base, lastSuccess: at("Mon", 9, 40) };
const days = [
  ["The first-run screen has been open for two hours", { ...base, screenFinished: false }, "start", at("Mon", 9), 0.5, null],
  ["The screen is finished on Monday at 09:00; the browser has never checked", base, "screen-finished", at("Mon", 9), 0.5, at("Mon", 9, 40)],
  ["That check worked, and the browser stays open", monday, "success", at("Mon", 9, 40), 0.25, at("Tue", 11, 10)],
  ["The browser was closed on Monday evening and is started on Tuesday at 08:00", monday, "start", at("Tue", 8), 0.5, at("Tue", 12, 40)],
  ["It is started on Wednesday at 08:00, and has not checked since Monday", monday, "start", at("Wed", 8), 0.1, at("Wed", 8, 16)],
  ["It is started on Friday at 18:00 for a few minutes, and has not checked since Monday", monday, "start", at("Fri", 18), 0.5, at("Fri", 18, 3)],
  ["The check of Wednesday 08:16 fails: there is no network", { ...monday, tries: WEDNESDAY.slice(0, 1) }, "failure", at("Wed", 8, 16), 0.5, at("Wed", 9, 46)],
  ["The fourth try of that day fails as well, at 13:10, and the browser stays open", { ...monday, tries: WEDNESDAY }, "failure", at("Wed", 13, 10), 0.5, at("Thu", 8, 46)],
  ["Both switches are off, and the browser runs all week", { ...monday, settings: off }, "start", at("Tue", 8), 0.5, null],
  ["The person presses \"Check now\" on Tuesday at 15:00", { ...base, lastSuccess: at("Tue", 11, 10) }, "check-now", at("Tue", 15), 0.5, at("Tue", 15)],
  ["The computer wakes on Thursday at 07:00 with the browser open; the last check was on Tuesday", { ...base, lastSuccess: at("Tue", 15) }, "wake", at("Thu", 7), 0.9, at("Thu", 8, 4)],
  ["Both switches were off, and no check has ever worked; in a later run than that of the first-run screen the person turns one on, on Saturday at 10:00", base, "switched-on", at("Sat", 10), 0, at("Sat", 10, 1)],
  ["The same four tries have failed, and the browser is closed and started again on Wednesday at 16:00", { ...monday, tries: WEDNESDAY }, "start", at("Wed", 16), 0.5, at("Thu", 8, 46)],
  ["The screen was finished on Monday at 09:00 and the browser closed five minutes later; it is started again at 14:00, and has never checked", base, "start", at("Mon", 14), 0.5, at("Mon", 14, 40)],
  ["The check of Wednesday 08:16 has failed, and the browser is closed and started again at 08:30", { ...monday, tries: WEDNESDAY.slice(0, 1) }, "start", at("Wed", 8, 30), 0.5, at("Wed", 9, 46)],
  [
    "The last check worked on Tuesday at 11:10; \"Check now\" is pressed at 15:00 with no network, and fails",
    { ...base, lastSuccess: at("Tue", 11, 10), tries: [at("Tue", 11, 10), at("Tue", 15)] },
    "failure",
    at("Tue", 15),
    0.25,
    at("Wed", 12, 40),
  ],
  ["The computer's clock has been put back: it shows Monday 12:00, and the kept time of the last check is the Thursday after", { ...base, lastSuccess: at("Thu", 10) }, "start", at("Mon", 12), 0.5, at("Tue", 15)],
  ["The last check worked on Monday at 09:40, and the browser is started on Tuesday at 09:39, a minute before a check may be made again", monday, "start", at("Tue", 9, 39), 0, at("Tue", 9, 49)],
  ["A release that goes out with both checks off: the screen is finished on Monday at 09:00, and the person turns neither switch on", { ...base, firstRun: true, settings: off }, "screen-finished", at("Mon", 9), 0.5, null],
  [
    "In that run the person turns the switch for updates on, on the welcome page, at 09:02",
    { ...base, firstRun: true, settings: { ...off, "updates.automatic": "on" } },
    "switched-on",
    at("Mon", 9, 2),
    0.5,
    at("Mon", 9, 42),
  ],
];
days.forEach(([what, state, event, now, draw, expected], i) => {
  const result = nextCheck(state, event, now, draw);
  check(result.at === expected, `worked day ${i + 1} ends at ${clock(result.at)}, not at ${clock(expected)}`);
  row(i + 1, cell(what), clock(state.lastSuccess), draw, result.at === null ? "none" : clock(result.at), result.why);
});

// What must hold for every draw (UW2 to UW4).
let draws = 0;
const MOMENTS = [at("Mon", 10), at("Tue", 8), at("Tue", 9, 39), at("Wed", 8), at("Fri", 18), at("Sun", 23, 59)];
const starts = [
  { state: base, event: "screen-finished" }, // never checked, in the run of the first-run screen
  { state: base, event: "start" }, // never checked, in a later run
  { state: monday, event: "start" },
];
for (let d = 0; d <= 10; d += 1) {
  const draw = d / 10;
  for (const { state, event } of starts) {
    const last = state.lastSuccess;
    for (const now of MOMENTS) {
      draws += 1;
      const result = nextCheck(state, event, now, draw);
      check(result.at - now >= 1, "a check at the very moment of a start");
      // A start never makes a copy long overdue that has not checked yet (UW4).
      const overdue = last !== null && now - last > TIMING.overdueAfter;
      if (last === null) check(result.at - now >= 10, "a copy that has never checked makes a check sooner than 10 minutes after a start");
      else if (!overdue) check(result.at - now >= 10, "a check sooner than 10 minutes after a start, though not overdue");
      if (last === null) check(result.at - now <= 70, "the first check of all comes later than 70 minutes after a start or after the first-run screen");
      if (overdue) check(result.at - now <= 5, "a check that is long overdue waits longer than 5 minutes after a start");
      if (last !== null) check(result.at - last >= TIMING.period, "two automatic checks within 24 hours");
      const next = nextCheck(state, "success", now, draw);
      check(next.at - now >= TIMING.period && next.at - now <= TIMING.period + 6 * HOUR, "the check after one that worked is not 24 to 30 hours later");
    }
  }
}
// A new profile of a release that goes out with both checks off (UO2): whatever happens, no check
// until the person turns a switch on.
let quiet = 0;
for (const mode of MODES) {
  const fresh = defaults(mode);
  if (!SWITCHES.every((name) => fresh[name] === "off")) continue;
  for (const event of ["screen-finished", "start", "wake"]) {
    for (const now of MOMENTS) {
      quiet += 1;
      check(nextCheck({ ...base, firstRun: event === "screen-finished", settings: fresh }, event, now, 0.5).at === null, "a check in a new profile of a release that goes out with both checks off, before a switch was turned on");
    }
  }
}
// Which of the two switches is on changes nothing in when a check is made (UO4, UW1): a copy with
// the lists alone, as a copy that someone else updates has them (UO8), is timed like one with both.
const listsAlone = { "updates.automatic": "off", "blocking.update_lists": "on" };
const updatesAlone = { "updates.automatic": "on", "blocking.update_lists": "off" };
for (let d = 0; d <= 10; d += 2) {
  for (const state of [base, monday, { ...base, firstRun: true }, { ...monday, tries: WEDNESDAY.slice(0, 2) }]) {
    for (const event of ["screen-finished", "start", "wake", "switched-on", "failure", "success"]) {
      for (const now of MOMENTS) {
        const both = nextCheck(state, event, now, d / 10).at;
        check(nextCheck({ ...state, settings: listsAlone }, event, now, d / 10).at === both, "a copy with the lists alone switched on is timed otherwise than one with both");
        check(nextCheck({ ...state, settings: updatesAlone }, event, now, d / 10).at === both, "a copy with updates alone switched on is timed otherwise than one with both");
      }
    }
  }
}
// "Check now" with both switches off is followed by nothing, whether it worked or failed (UO4, UW5).
for (const event of ["success", "failure", "start", "wake"]) {
  for (let pressedBefore = 0; pressedBefore <= 4; pressedBefore += 1) {
    const tries = [];
    for (let k = pressedBefore; k >= 0; k -= 1) tries.push(at("Tue", 15) - k * 20);
    const pressed = { ...base, settings: off, lastSuccess: event === "success" ? at("Tue", 15) : null, tries };
    check(nextCheck(pressed, event, at("Tue", 15), 0.5).at === null, `with both switches off, a check follows "Check now" (${event}, pressed ${tries.length} times)`);
  }
}
// In the run of the first-run screen, a waking or a switch does not make a copy that never checked overdue (UW4).
for (const event of ["wake", "switched-on", "start"]) {
  check(nextCheck({ ...base, firstRun: true }, event, at("Mon", 9, 5), 0).at - at("Mon", 9, 5) >= 10, "a check within 10 minutes, in the run of the first-run screen");
}
// In a later run they do (UW4): the check is 1 to 5 minutes later, and never at that moment.
let neverChecked = 0;
for (let d = 0; d <= 10; d += 1) {
  for (const now of MOMENTS) {
    for (const [event, named] of [["wake", "the computer wakes"], ["switched-on", "a switch is turned on"]]) {
      neverChecked += 1;
      const wait = nextCheck(base, event, now, d / 10).at - now;
      check(wait >= 1 && wait <= 5, `a copy that has never checked does not check 1 to 5 minutes after ${named}`);
    }
  }
}

// Closing the browser and starting it again ends no wait early (UW5, UW8). One to four tries have
// failed; the browser is started again, the computer wakes or a switch is turned on, at every
// minute of the 30 hours after the last of them. Once the last check that worked is two days old,
// once it was made an hour before the first failed try, which the person then asked for, and once
// no check has ever worked.
let restarts = 0;
const sameDay = { ...base, lastSuccess: at("Wed", 7) };
for (const [family, earlier] of [[monday, []], [sameDay, [at("Wed", 7)]], [base, []]]) {
  for (let failed = 1; failed <= WEDNESDAY.length; failed += 1) {
    const state = { ...family, tries: [...earlier, ...WEDNESDAY.slice(0, failed)] };
    const lastTry = WEDNESDAY[failed - 1];
    const keptTries = settle(state, lastTry).tries;
    for (let later = 1; later <= 30 * HOUR; later += 1) {
      const now = lastTry + later;
      for (let d = 0; d <= 10; d += 1) {
        restarts += 1;
        const draw = d / 10;
        // When the two waits of UW5 end with this draw, written out here a second time.
        const pauseEnd = lastTry + Math.round(TIMING.retryDelay[0] + draw * (TIMING.retryDelay[1] - TIMING.retryDelay[0]));
        const countEnd = keptTries.length === TIMING.triesInADay ? keptTries[0] + TIMING.window + Math.round(draw * TIMING.windowSpread[1]) : null;
        const stayed = nextCheck(state, "failure", lastTry, draw);
        check(stayed.at >= pauseEnd && (countEnd === null || stayed.at >= countEnd), "a browser that is left open tries before the pause or the count has ended");
        for (const event of ["start", "wake", "switched-on"]) {
          const again = nextCheck(state, event, now, draw);
          // With the same draw: neither wait ends sooner than in a browser that was left open.
          check(again.at >= pauseEnd, `after ${failed} failed tries, a ${event} ${later} minutes later ends the pause early`);
          if (countEnd !== null) check(again.at >= countEnd, `after ${failed} failed tries, a ${event} ${later} minutes later ends the count early`);
          // With any draw: never within an hour of the failed try, never before the oldest of four tries is a day old.
          check(again.at - lastTry >= TIMING.retryDelay[0], `a ${event} brings a try into the hour after one that failed`);
          if (countEnd !== null) check(again.at - keptTries[0] >= TIMING.window, `a ${event} brings a fifth try into 24 hours`);
          if (family === base) {
            // A copy that has never checked (UW4): after a start it waits as in UW3, after a waking or a
            // switch it is long overdue. The try comes when that wait and the two waits of UW5 have ended.
            const [low, high] = event === "start" ? TIMING.startDelay : TIMING.overdueDelay;
            const wait = now + Math.round(low + draw * (high - low));
            check(again.at === Math.max(wait, pauseEnd, countEnd ?? 0), `a copy that has never checked, with ${failed} failed tries kept: the wait after a ${event} is not the one UW4 names`);
            // In the run of the first-run screen each of the three is followed by the wait of UW3.
            const first = nextCheck({ ...state, firstRun: true }, event, now, draw);
            const firstWait = now + Math.round(TIMING.startDelay[0] + draw * (TIMING.startDelay[1] - TIMING.startDelay[0]));
            check(first.at === Math.max(firstWait, pauseEnd, countEnd ?? 0), `a copy that has never checked, with ${failed} failed tries kept, in the run of the first-run screen: the wait after a ${event} is not that of UW3`);
          }
          if (family !== sameDay) {
            // No check worked in the day before, or none ever, so nothing but the two waits is in play: the next try as a whole is no sooner.
            check(again.at >= stayed.at, `after ${failed} failed tries, a ${event} ${later} minutes later brings the next try forward`);
            if (failed === WEDNESDAY.length && now + TIMING.startDelay[1] <= stayed.at) {
              check(again.at === stayed.at, "after four failed tries, the wait differs between a browser left open and one started again");
            }
          }
        }
      }
    }
  }
}

// A host that cannot be reached for three days, a browser that is closed and started again every
// `gap` minutes, and a person who presses "Check now" now and then (UW5, UW6, UW8). Each try fails.
// No try the browser makes by itself may be the fifth within 24 hours, or come within an hour of a failed one.
let downRuns = 0;
let downTries = 0;
for (const gap of [7, 20, 45, 90, 4 * HOUR, 25 * HOUR]) {
  for (const presses of [[], [at("Wed", 12), at("Thu", 12, 5), at("Thu", 12, 6), at("Thu", 12, 7), at("Fri", 7)]]) {
    for (let seed = 1; seed <= 5; seed += 1) {
      downRuns += 1;
      let s = seed * 7919;
      const drawn = () => {
        s = (s * 1103515245 + 12345) % 2147483648;
        return s / 2147483648;
      };
      // What the profile keeps (UW8), and every try that was made, which only this check remembers.
      let state = { ...monday, tries: [] };
      const all = [];
      const unasked = [];
      const made = (time) => {
        all.push(time);
        state = settle({ ...state, tries: [...state.tries, time] }, time);
      };
      // What happens at fixed moments: a start (which forgets a try that was planned), or a press.
      const moments = [];
      for (let t = at("Wed", 8); t < at("Sat", 8); t += gap) moments.push([t, "start"]);
      for (const t of presses) moments.push([t, "check-now"]);
      moments.sort((a, b) => a[0] - b[0]);
      let planned = null;
      moments.forEach(([time, event], i) => {
        const until = i + 1 < moments.length ? moments[i + 1][0] : at("Sat", 8);
        if (event === "start") {
          planned = nextCheck(state, "start", time, drawn()).at;
        } else {
          made(time); // asked for, so never held back; it fails as well
          planned = nextCheck(state, "failure", time, drawn()).at;
        }
        while (planned !== null && planned < until) {
          const before = all.filter((t) => planned - t < TIMING.window);
          check(before.length < TIMING.triesInADay, "a try the browser makes by itself is the fifth within 24 hours");
          check(before.every((t) => planned - t >= TIMING.retryDelay[0]), "a try the browser makes by itself comes within an hour of one that failed");
          made(planned);
          unasked.push(planned);
          planned = nextCheck(state, "failure", planned, drawn()).at;
        }
      });
      downTries += unasked.length;
      check(state.tries.length <= TIMING.triesInADay, "the profile keeps more than four tries");
      check(unasked.length >= 4, "a run of three days made fewer than four unasked tries, so it tried nothing");
      check(unasked.length <= 3 * TIMING.triesInADay, "more than twelve unasked tries in three days");
    }
  }
}

// "Check now" failed within 24 hours of a check that worked: still no unasked try in those 24 hours (UW2).
for (let d = 0; d <= 10; d += 1) {
  const state = { ...base, lastSuccess: at("Tue", 11, 10), tries: [at("Tue", 11, 10), at("Tue", 15)] };
  for (const [event, now] of [["failure", at("Tue", 15)], ["start", at("Tue", 15, 20)], ["wake", at("Wed", 11)]]) {
    check(nextCheck(state, event, now, d / 10).at >= at("Tue", 11, 10) + TIMING.period, "an unasked try within 24 hours of a check that worked, after a try that failed");
  }
}

// Kept times that lie later than the clock (UW8): they hold the next check back no longer than a
// check or a try made just now would, and a second start does not begin that wait anew.
for (let d = 0; d <= 10; d += 1) {
  const now = at("Mon", 12);
  const ahead = [now + 30 * 24 * HOUR, now + 30 * 24 * HOUR + 90, now + 31 * 24 * HOUR, now + 32 * 24 * HOUR];
  for (const state of [{ ...base, lastSuccess: ahead[0] }, { ...base, lastSuccess: ahead[0], tries: ahead }, { ...monday, lastSuccess: now - 80 * HOUR, tries: ahead }]) {
    for (const event of ["start", "failure"]) {
      const result = nextCheck(state, event, now, d / 10);
      check(result.at - now <= TIMING.period + 6 * HOUR, "a kept time that lies later than the clock holds the next check back for more than 30 hours");
      check(result.at - now >= 1, "a check at the very moment of a start, with the clock put back");
    }
    // The browser writes down what it took the times to be, and is started again 8 and 20 hours later.
    const written = settle(state, now);
    for (const later of [8 * HOUR, 20 * HOUR]) {
      const again = nextCheck(written, "start", now + later, d / 10);
      check(again.at - now <= TIMING.period + 6 * HOUR + TIMING.startDelay[1], "a second start, with the clock put back, begins the wait anew");
    }
  }
}
check(nextCheck({ ...base, settings: off }, "check-now", at("Mon", 9), 0).at === at("Mon", 9), "\"Check now\" does nothing with both switches off");
check(nextCheck({ ...base, settings: off }, "start", at("Mon", 9), 0).at === null, "a check without being asked, with both switches off");
check(nextCheck({ ...base, screenFinished: false }, "check-now", at("Mon", 9), 0).at === null, "a check before the first-run screen is finished");

// ---------------------------------------------------------------------------
section("Section 8.3: what the host keeps, worked");
head("#", "The address a request comes from", "The moment", "The file");
const pathOf = (request) => parsed(request).target;
const arrivals = [
  { address: "192.0.2.17", moment: "2027-03-02 09:41", file: pathOf(door("index")) },
  { address: "192.0.2.17", moment: "2027-03-02 09:41", file: pathOf(door("lists")) },
  { address: "198.51.100.4", moment: "2027-03-02 14:05", file: pathOf(door("index")) },
  { address: "198.51.100.4", moment: "2027-03-02 14:25", file: pathOf(door("index")) },
  { address: "192.0.2.17", moment: "2027-03-02 16:30", file: pathOf(door("index")) },
  { address: "2001:db8::9", moment: "2027-03-03 08:12", file: pathOf(door("index")) },
  { address: "2001:db8::9", moment: "2027-03-03 08:12", file: pathOf(door("package", EXAMPLE_INDEX, PLATFORMS[0])) },
];
arrivals.forEach(({ address, moment, file }, i) => row(i + 1, `\`${address}\``, moment, `\`${file}\``));
console.log("");
head("Day", "File", "Requests");
const totals = hostKeeps(arrivals);
for (const { day, file, requests } of totals) row(day, `\`${file}\``, requests);
// UL1: nothing but a day, a file and a number is kept. UL2: requests are counted, never addresses.
check(totals.every((total) => Object.keys(total).sort().join() === "day,file,requests"), "the host keeps something other than a day, a file and a number");
// Each total is for a day on which, and a file for which, a request was answered; there is one total for each such pair, and it is a whole number of requests.
const pairs = new Set(arrivals.map(({ moment, file }) => `${moment.slice(0, 10)} ${file}`));
check(totals.length === pairs.size && totals.every((total) => pairs.has(`${total.day} ${total.file}`)), "the host keeps a total that is not for a day and a file of a request it answered");
check(totals.every((total) => Number.isInteger(total.requests) && total.requests >= 1), "a total of the host is not a whole number of requests");
check(totals.reduce((sum, total) => sum + total.requests, 0) === arrivals.length, "the host's totals do not add up to the requests it answered");
const keptText = JSON.stringify(totals);
check(arrivals.every(({ address, moment }) => !keptText.includes(address) && !keptText.includes(moment.slice(11))), "the host keeps an address, or the time of a single request");
check((totals.find((total) => total.day === "2027-03-02" && total.file === "/v1/index") || {}).requests === 4, "two requests from one address, on one day or within one hour, are not counted as two");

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
// Until its one switch is turned on, such a copy makes no own request at all (UO8).
for (const situation of situations) {
  for (const mode of MODES) {
    const asks = requestsOfOneCheck({ mode, settings: off, running: situation.running, held: { lists: situation.lists }, platform: PLATFORMS[1], packaged: true });
    check(asks.length === 0, "a copy that someone else updates makes an own request though its one switch is off");
  }
}
// UO2: the defaults are the same in both modes, whatever the written answer; and no check is on
// by default unless the written answer for that check allows it.
const ANSWERS = [null, "yes", "no"];
for (const updates of ANSWERS) {
  for (const lists of ANSWERS) {
    const answer = { "updates.automatic": updates, "blocking.update_lists": lists };
    const [first, second] = MODES.map((mode) => defaults(mode, answer));
    for (const name of SWITCHES) {
      check(first[name] === second[name], "a default differs by mode");
      check(first[name] === (answer[name] === "yes" ? "on" : "off"), `${name}: the default does not follow the written answer for that check alone`);
    }
    // Whatever the makers would choose for the two: a default is on only where they want it on and its own answer allows it.
    for (const wantUpdates of ["on", "off"]) {
      for (const wantLists of ["on", "off"]) {
        const wanted = { "updates.automatic": wantUpdates, "blocking.update_lists": wantLists };
        const made = releaseDefaults(answer, wanted);
        for (const name of SWITCHES) {
          check(made[name] === (wanted[name] === "on" && answer[name] === "yes" ? "on" : "off"), `${name}: the default follows something else than what the makers want for it and the written answer for it`);
        }
      }
    }
  }
}
for (const mode of MODES) {
  for (const name of SWITCHES) check(defaults(mode)[name] === "off" || ANSWER[name] === "yes", `${name} is on by default, and no written answer allows it`);
}

// ---------------------------------------------------------------------------
section("Section 9.3: releases, worked");
head("#", "A qualified lawyer's written answer to question 1", "Updates by default", "The lists by default", "Of the facts of UN4, the short notice on step 1", "The welcome page asks about", "May the release go out?");
// UN4, written out here a second time.
const UN4 = ["N1", "N2", "N3", "N5", "N9", "N10"];
check(STEP_1_STATES.length === UN4.length && UN4.every((fact) => STEP_1_STATES.includes(fact)), "the facts that UN4 asks of the short notice are not N1, N2, N3, N5, N9 and N10");
const list = (items) => (items.length <= 1 ? items.join("") : `${items.slice(0, -1).join(", ")} and ${items[items.length - 1]}`);
const sayFacts = (facts) => {
  if (facts.length === 0) return "states none of them";
  if (UN4.every((fact) => facts.includes(fact))) return "states all six";
  const plain = facts.filter((fact) => !STEP_1_HOW[fact]);
  const how = facts.filter((fact) => STEP_1_HOW[fact]).map((fact) => STEP_1_HOW[fact]);
  return `states ${list([...(plain.length > 0 ? [list(plain)] : []), ...how])}`;
};
const NAMED = { "updates.automatic": "updates", "blocking.update_lists": "the lists" };
const sayAsks = (names) => (names.length === 0 ? "neither" : names.length === 2 ? "both" : NAMED[names[0]]);
const NONE_YET = { "updates.automatic": null, "blocking.update_lists": null };
const BOTH_YES = { "updates.automatic": "yes", "blocking.update_lists": "yes" };
const UPDATES_ONLY = { "updates.automatic": "yes", "blocking.update_lists": "no" };
const LISTS_ONLY = { "updates.automatic": "no", "blocking.update_lists": "yes" };
const BOTH_NO = { "updates.automatic": "no", "blocking.update_lists": "no" };
const chosen = (updates, lists) => ({ "updates.automatic": updates, "blocking.update_lists": lists });
const releases = [
  ["There is none yet", NONE_YET, chosen("off", "off"), [], SWITCHES, true],
  ["There is none yet", NONE_YET, chosen("on", "on"), UN4, [], false],
  ["There is none yet", NONE_YET, chosen("on", "off"), UN4, ["blocking.update_lists"], false],
  ["Both may be on", BOTH_YES, chosen("on", "on"), UN4, [], true],
  ["Both may be on", BOTH_YES, chosen("on", "on"), ["N1", "N2", "N5", "N9", "N10"], [], false],
  ["Both may be on", BOTH_YES, chosen("on", "on"), [], [], false],
  ["The check for updates may be on, the updating of the lists may not", UPDATES_ONLY, chosen("on", "off"), UN4, ["blocking.update_lists"], true],
  ["The check for updates may be on, the updating of the lists may not", UPDATES_ONLY, chosen("on", "on"), UN4, [], false],
  ["The check for updates may be on, the updating of the lists may not", UPDATES_ONLY, chosen("on", "off"), UN4, [], false],
  ["The updating of the lists may be on, the check for updates may not", LISTS_ONLY, chosen("off", "on"), UN4, ["updates.automatic"], true],
  ["The updating of the lists may be on, the check for updates may not", LISTS_ONLY, chosen("on", "on"), UN4, [], false],
  ["Both may be on, and the makers keep the lists off", BOTH_YES, chosen("on", "off"), UN4, ["blocking.update_lists"], true],
  ["Both may be on, and the makers keep both off", BOTH_YES, chosen("off", "off"), [], SWITCHES, true],
  ["Neither may be on", BOTH_NO, chosen("off", "off"), [], SWITCHES, true],
  ["Neither may be on", BOTH_NO, chosen("off", "off"), [], ["updates.automatic"], false],
  ["Neither may be on", BOTH_NO, chosen("off", "on"), UN4, ["updates.automatic"], false],
  ["Both may be on", BOTH_YES, chosen("on", "on"), UN4, SWITCHES, false],
];
releases.forEach(([said, answer, release, step1, welcomeAsks, expected], i) => {
  const found = releaseProblems({ chosen: release, answer, step1, welcomeAsks });
  check((found.length === 0) === expected, `release ${i + 1} ${found.length === 0 ? "may go out" : "may not go out"}`);
  if (found.length === 0) {
    // A release that may go out has what releaseNeeds names, and its defaults are those the answer allows at most.
    const needs = releaseNeeds(release);
    check(needs.step1.every((fact) => step1.includes(fact)) && needs.welcomeAsks.every((name) => welcomeAsks.includes(name)), `release ${i + 1} may go out without what it needs`);
    for (const name of SWITCHES) check(release[name] === "off" || releaseDefaults(answer)[name] === "on", `release ${i + 1} may go out with a default that the answer does not allow`);
  }
  const verdict = found.length === 0 ? "yes" : `no: ${found.join("; ")}`;
  row(i + 1, said, release["updates.automatic"], release["blocking.update_lists"], cell(sayFacts(step1)), sayAsks(welcomeAsks), cell(verdict));
});
// UN4, tried without releaseNeeds: with a check on by default, a short notice that lacks any one of
// the six facts keeps the release back, whichever check it is; with all six it goes out.
for (const [answer, release, asks] of [[BOTH_YES, chosen("on", "on"), []], [UPDATES_ONLY, chosen("on", "off"), ["blocking.update_lists"]], [LISTS_ONLY, chosen("off", "on"), ["updates.automatic"]]]) {
  check(releaseProblems({ chosen: release, answer, step1: UN4, welcomeAsks: asks }).length === 0, "a release with all six facts on step 1 and the question for what is off may not go out");
  for (const fact of UN4) {
    const lacking = UN4.filter((other) => other !== fact);
    check(releaseProblems({ chosen: release, answer, step1: lacking, welcomeAsks: asks }).length > 0, `a release with a check on by default may go out with a short notice that does not state ${fact}`);
  }
}
// Today: no written answer, so a new profile has both off, and such a release needs the question for both.
for (const mode of MODES) {
  const today = defaults(mode);
  check(releaseProblems({ chosen: today, answer: ANSWER, step1: [], welcomeAsks: SWITCHES }).length === 0, "the release that the model's own defaults make may not go out");
  check(releaseNeeds(today).welcomeAsks.length === SWITCHES.filter((name) => today[name] === "off").length, "a switch that is off by default is not asked about on the welcome page");
}
// One default changes without the other (UO2, UO7), either way round.
check(releaseDefaults(UPDATES_ONLY)["updates.automatic"] === "on" && releaseDefaults(UPDATES_ONLY)["blocking.update_lists"] === "off", "one default cannot change without the other");
check(releaseDefaults(LISTS_ONLY)["updates.automatic"] === "off" && releaseDefaults(LISTS_ONLY)["blocking.update_lists"] === "on", "one default cannot change without the other, the other way round");
// The makers may keep a check off that could be on (UO2), and wanting a check on does not turn it on.
check(JSON.stringify(releaseDefaults(BOTH_YES, chosen("on", "off"))) === JSON.stringify(chosen("on", "off")), "the makers cannot keep a check off that could be on");
check(JSON.stringify(releaseDefaults(BOTH_YES, chosen("off", "off"))) === JSON.stringify(chosen("off", "off")), "the makers cannot keep both checks off where both could be on");
check(JSON.stringify(releaseDefaults(NONE_YET, chosen("on", "on"))) === JSON.stringify(chosen("off", "off")), "wanting a check on turns it on without a written answer");
// How UN4 asks for two of the six facts, written out here a second time.
check(JSON.stringify(STEP_1_HOW) === JSON.stringify({ N2: '"about once a day" (N2)', N3: "a clause for N3" }), "how UN4 asks for N2 and N3 is not what examples.mjs holds");
check(releaseNeeds(chosen("on", "off")).step1.length === UN4.length && releaseNeeds(chosen("off", "on")).step1.length === UN4.length, "a release with one check on by default is asked for no short notice");
check(releaseNeeds(chosen("off", "off")).step1.length === 0, "a release with both checks off is asked for the short notice of UN4");

// ---------------------------------------------------------------------------
section("Section 9.4: the question on the welcome page, worked");
head("#", "What the person does", "Updates", "The lists", "The dates kept in the profile", "Sent at that moment");
const kept = (profile) => {
  const dates = SWITCHES.filter((name) => profile.turnedOn[name] !== null).map((name) => `\`${name}\` turned on by the person on ${profile.turnedOn[name]}`);
  return dates.length === 0 ? "nothing" : dates.join("; ");
};
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const steps = [
  ["Finishes the first-run screen; the welcome page opens with the question", (p) => p],
  ["Turns the switch for updates on, on the welcome page, on 2 March 2027", (p) => turn(p, "updates.automatic", "on", "2027-03-02")],
  ["Leaves the welcome page", (p) => leave(p)],
  ["Turns the switch for the lists on in Settings, on 9 March", (p) => turn(p, "blocking.update_lists", "on", "2027-03-09")],
  ["Turns the switch for updates off in Settings, on 20 March", (p) => turn(p, "updates.automatic", "off", "2027-03-20")],
  ["Turns it on again, on 1 April", (p) => turn(p, "updates.automatic", "on", "2027-04-01")],
];
const WORDS = { "updates.automatic": ["updates_switch", "updates_note"], "blocking.update_lists": ["lists_switch", "lists_note"] };
let asked = 0;
for (const mode of MODES) {
  let profile = newProfile(mode, NONE_YET);
  const opened = question(profile);
  // UO7: every switch that is off by default is asked about, in its own words, and none is turned on for the person.
  check(opened.switches.map((entry) => entry.name).join() === SWITCHES.join(), "the welcome page does not ask about both checks, though both are off by default");
  check(opened.switches.every((entry) => entry.state === "off"), "a switch of the question is on before the person has touched it");
  check(opened.switches.every((entry) => entry.label === text(WORDS[entry.name][0]) && entry.note === text(WORDS[entry.name][1])), "a switch of the question does not have the label and the note that it has in Settings");
  check(opened.switches.every((entry) => /once a day/.test(entry.note) && /makers' server/.test(entry.note) && /says nothing about you/.test(entry.note) && /internet address/.test(entry.note)), "a switch of the question stands without the note that says how often it asks, whom, that the request says nothing about the person, and what the server sees");
  // The page can be left without an answer, and leaving changes nothing.
  let untouched = null;
  try {
    untouched = leave(profile);
  } catch {
    check(false, "the welcome page cannot be left without an answer");
  }
  if (untouched !== null) check(SWITCHES.every((name) => untouched.settings[name] === "off" && untouched.turnedOn[name] === null), "leaving the welcome page without an answer turns a switch on, or writes a date");
  steps.forEach(([what, act], i) => {
    const before = profile;
    profile = act(profile);
    asked += 1;
    for (const name of SWITCHES) {
      // A date is kept exactly while the switch is on because the person turned it on.
      check((profile.settings[name] === "on") === (profile.turnedOn[name] !== null), `${name}: on without the date it was turned on, or off with one`);
    }
    const changed = SWITCHES.filter((name) => before.settings[name] !== profile.settings[name]);
    check(changed.length <= 1, "turning one switch turns the other as well");
    if (what === "Leaves the welcome page") check(same(profile, before), "leaving the welcome page changes a switch that the person had turned on, or its date");
    // The page still shows both switches, each as the profile now has it (condition 4 of UO7).
    const now = question(profile).switches;
    check(now.length === SWITCHES.length && now.every((entry) => entry.state === profile.settings[entry.name]), "the welcome page drops a switch once it is turned on, or shows it in another state than the profile has");
    if (mode === MODES[0]) row(i + 1, what, profile.settings["updates.automatic"], profile.settings["blocking.update_lists"], kept(profile), "nothing");
  });
  check(profile.turnedOn["updates.automatic"] === "2027-04-01" && profile.turnedOn["blocking.update_lists"] === "2027-03-09", "the dates kept at the end are not those of the last time each switch was turned on");
  // Turning on a switch that is on already changes nothing: the date stays the one of the day it was turned on.
  check(same(turn(profile, "blocking.update_lists", "on", "2027-05-05"), profile), "turning on a switch that is on writes a new date");
  // A later release with other defaults turns no switch on in a profile that exists, and changes nothing that the person set (UO2).
  const untouchedProfile = newProfile(mode, NONE_YET);
  for (const answer of [BOTH_YES, UPDATES_ONLY, LISTS_ONLY, BOTH_NO]) {
    check(same(openedByLaterRelease(untouchedProfile, answer), untouchedProfile), "a later release turns a check on in a profile that exists");
    check(same(openedByLaterRelease(profile, answer), profile), "a later release changes a switch that the person set, or its date");
  }
  // A check that is on by default is not asked about, and has no date: nobody turned it on. Either way round.
  for (const [answer, onByDefault, asksAbout] of [[UPDATES_ONLY, "updates.automatic", "blocking.update_lists"], [LISTS_ONLY, "blocking.update_lists", "updates.automatic"]]) {
    const half = newProfile(mode, answer);
    check(question(half).switches.map((entry) => entry.name).join() === asksAbout, "the welcome page asks about a check that is on by default, or not about the one that is off");
    check(half.settings[onByDefault] === "on" && half.turnedOn[onByDefault] === null, "a check that is on by default carries a date, though nobody turned it on");
    // Nothing is chosen for the person there either: the profile starts as the release has it, and the other switch is off.
    check(same(half.settings, half.madeWith) && half.settings[asksAbout] === "off", "a profile of a release with one check on by default does not start with the defaults of that release");
    check(question(half).switches.every((entry) => entry.state === "off"), "where one check is on by default, the switch of the other is on before the person has touched it");
    check(same(leave(half), half), "where one check is on by default, leaving the welcome page changes a switch");
    // The person answers: the switch that was asked about is on, with its date; the other is as it was; the page still shows the one.
    const answered = turn(half, asksAbout, "on", "2027-03-02");
    check(answered.turnedOn[asksAbout] === "2027-03-02" && answered.settings[onByDefault] === "on" && answered.turnedOn[onByDefault] === null, "where one check is on by default, turning the other on does not write its date, or touches the first");
    const after = question(answered).switches;
    check(after.length === 1 && after[0].name === asksAbout && after[0].state === "on", "where one check is on by default, the page drops the other's switch once it is turned on, or shows it in another state than the profile has");
    // The person turns the check that was on by default off, and on again: from then it is on by their act, and has its date.
    const offAgain = turn(half, onByDefault, "off", "2027-03-05");
    const onAgain = turn(offAgain, onByDefault, "on", "2027-03-06");
    check(offAgain.settings[onByDefault] === "off" && offAgain.turnedOn[onByDefault] === null, "a check that was on by default cannot be turned off, or has a date when it is off");
    check(onAgain.settings[onByDefault] === "on" && onAgain.turnedOn[onByDefault] === "2027-03-06", "a check that was on by default, turned off and on again by its person, has no date");
    // A later release turns nothing on again that the person turned off (UO2), whatever its defaults.
    for (const later of [NONE_YET, BOTH_YES, UPDATES_ONLY, LISTS_ONLY, BOTH_NO]) {
      check(same(openedByLaterRelease(offAgain, later), offAgain), "a later release turns a check on again that its person turned off");
    }
  }
  check(question(newProfile(mode, BOTH_YES)).switches.length === 0, "the welcome page asks about a check, though both are on by default");
  // A copy that someone else updates has no switch for updates (UO8): its question is about the lists alone.
  check(question(newProfile(mode, NONE_YET), true).switches.map((entry) => entry.name).join() === "blocking.update_lists", "in a copy that someone else updates, the question is not about the lists alone");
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

section("Section 10.4: the question on the welcome page");
console.log(frame());
console.log(line("... the welcome page of #78, and its own words ..."));
console.log(line(""));
question(newProfile(MODES[0], NONE_YET)).switches.forEach((entry, i) => {
  if (i > 0) console.log(line(""));
  console.log(line(`  ${entry.label}`, `[ ${entry.state} ]`));
  wrap(entry.note, WIDTH - 8, "    ").forEach((l) => console.log(line(l)));
  if (entry.name === "blocking.update_lists") console.log(line(`    ${text("lists_date").replace("{date}", "2 March 2027")}`));
  if (entry.state === "off") wrap(text(entry.name === "updates.automatic" ? "updates_off" : "lists_off").replace("{date}", "2 March 2027"), WIDTH - 8, "    ").forEach((l) => console.log(line(l)));
});
console.log(line(""));
wrap("... a line of #78's that says both are off until they are turned on, and where in Settings they are found again ...", WIDTH - 4, "  ").forEach((l) => console.log(line(l)));
console.log(frame());

// ---------------------------------------------------------------------------
section("Section 11.1: the facts");
const RULES = new Set([
  ...["UR1", "UR2", "UR3", "UR4", "UR5", "UR6", "UR7"],
  ...["UC1", "UC2", "UC3", "UC4", "UC5", "UC6", "UC7", "UC8", "UC9"],
  ...["UV1", "UV2", "UV3", "UV4", "UV5", "UV6", "UV7", "UV8"],
  ...["UW1", "UW2", "UW3", "UW4", "UW5", "UW6", "UW7", "UW8"],
  ...["UL1", "UL2", "UL3", "UL4"],
  ...["UO1", "UO2", "UO3", "UO4", "UO5", "UO6", "UO7", "UO8"],
  ...["UN1", "UN2", "UN3", "UN4", "UN5"],
]);
const TESTS = new Set(["UT1", "UT2", "UT3", "UT4", "UT5", "UT6", "UT7", "UT8", "UT9", "UT10"]);
const FACTS = [
  ["The browser makes three kinds of request on its own, all to one host of its makers: for the index, for the lists file and for a newer version. It makes no other request that neither a page nor the person asked for", "UR1, UR3", "UT1, UT7"],
  ["While a check is on, the browser asks for the index about once a day while it is running, at a moment drawn at random and never at the moment it starts. After a check that worked it does not ask again for 24 hours, unless the person presses \"Check now\". A check that failed is tried again, with at most four tries of its own in 24 hours", "UW2, UW3, UW5, UW6", "UT6"],
  ["The requests for the index and for the lists file are the same from every copy of the browser. The request for a newer version is the same from every copy on the same kind of computer. None holds an identifier, the version that is running, a language, a date, a setting, or anything else read from the profile", "UC1, UC2, UC3", "UT1, UT2"],
  ["No cookie is sent or kept. Nothing the host sends is kept, except the files themselves once they have been checked", "UC4, UC6, UV2, UV5", "UT3, UT4"],
  ["The host sees the internet (IP) address that each request comes from, and the time, as every server does", "Section 8.1", "none: it is how the network works"],
  ["Who runs the host, what it records of a request, and for how long: **to be supplied by the owner when the host is set up**. Rule UL1 says what it may record: no address, and of the requests it answers no more than totals for each day and each file", "UL1, UL4", "UT10"],
  ["The download of a newer version shows the host which kind of computer it is for, and nothing else about the computer. No request says which version was running", "UC1, UC5", "UT2"],
  ["From the number of requests, the makers can tell roughly how many copies of the browser are in use. The count says nothing about any one of them. It is a count of requests: addresses are never counted", "UL2", "UT10"],
  ["Each of the two checks can be switched off in Settings. With both off, the browser contacts its makers' host only when the person presses \"Check now\"", "UO1, UO4, UW6", "UT5"],
  [
    "Whether a check is on in a new profile is set for each release, for each of the two checks by itself, and is the same in both protection modes. A check that is on by default is on from the first start until the person switches it off. A check that is off by default stays off until the person turns it on, on the welcome page or in Settings; \"Check now\" looks for a newer version whatever the switches say (N9). Until a qualified lawyer has answered question 1 of section 15 in writing, a release goes out with both checks off",
    "UO2, UO7, UN3",
    "UT5",
  ],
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
section("Section 15: the questions for the lawyer");
const QUESTIONS = [
  [
    "May the two checks be on from the first start without the person having been asked, given what a request holds (section 5), what the host can learn (section 8) and that each can be switched off (section 9)?",
    "For a qualified lawyer",
    "Until the written answer exists, a release goes out with both checks off and the question of UO7 on the welcome page (UO2). The answer is asked for each check by itself, and is kept with the comparison (point 5 of section 11.4)",
  ],
  [
    "If not: is the course of UO7 enough, and does turning a switch on in Settings, or choosing it on the welcome page, count as having been asked?",
    "Answered",
    "UO7 and its conditions; the date on which a switch was turned on, in section 14",
  ],
  [
    "May the sentence \"neither sends anything about you to the makers of this browser\", and the row \"Sent to the makers of this browser: Nothing\", stand beside a daily request from which the host sees the address? If not, which changes: the sentence, or the notice beside it?",
    "Answered",
    "UN4 and UN5",
  ],
  ["Which of the facts of section 11.1 does the short notice on step 1 have to say, and which may be left to the full text?", "Answered", "UN4 names them"],
  ["What may the host record, and for how long (N6)? Does the count of requests (N8) need saying?", "Answered", "UL1 and UL2. N6 can be supplied only when there is a host"],
  [
    "If a hosting company runs the host: what has to be agreed with it, and what does the notice say about it?",
    "Answered. The hosting agreement goes to a qualified lawyer when a hosting company is chosen",
    "UL4, and the list of UT10",
  ],
  ["Do the lookup of the host's name and the system's own checking of its certificate (N14) belong in the notice?", "Answered", "No rule is changed. UT10 gains a note on the host's certificate"],
];
head("#", "Question", "Status", "In this document");
QUESTIONS.forEach(([asks, status, here], i) => row(i + 1, asks, status, here));
// While question 1 is with a qualified lawyer there is no written answer, and so no check is on by default.
const open = QUESTIONS[0][1] === "For a qualified lawyer";
check(open === SWITCHES.some((name) => ANSWER[name] === null), "the status of question 1 and the written answer the model holds do not agree");
if (open) for (const mode of MODES) check(SWITCHES.every((name) => defaults(mode)[name] === "off"), "question 1 is still with a qualified lawyer, and a check is on by default");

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
console.log(`own requests: ${KINDS.length}; header fields in each: ${HEADERS.length}, and no User-Agent among them; host: ${HOST}`);
console.log(`things that are never in a request: ${NEVER.length}; found by the checker when put in on purpose: ${caught}`);
console.log(`answers and files worked: ${answers.length + files.length}; worked days: ${days.length}; cases of a start and a draw tried: ${draws}; of a waking or a switch in a copy that has never checked: ${neverChecked}`);
console.log(`cases of a browser started again after failed tries: ${restarts}; runs of three days with the host out of reach: ${downRuns}, with ${downTries} unasked tries in all`);
console.log(`switches: ${combinations} combinations of mode, switches and situation, the same in both modes`);
console.log(`defaults of a new profile today: ${SWITCHES.map((name) => `${name} ${defaults(MODES[0])[name]}`).join(", ")}; moments at which such a profile makes no check: ${quiet}`);
console.log(`releases worked: ${releases.length}; steps of the question worked: ${asked}; requests that reach the host: ${arrivals.length}, kept as ${totals.length} totals; questions for the lawyer: ${QUESTIONS.length}`);
console.log(`strings: ${STRINGS.length}; facts for the notice: ${FACTS.length}; copies compared: ${copies.length}`);
if (problems.length > 0) {
  console.log(`FAILED: ${problems.length} problem(s)`);
  for (const problem of problems) console.log(`- ${problem}`);
  process.exit(1);
}
console.log("all checks passed");
