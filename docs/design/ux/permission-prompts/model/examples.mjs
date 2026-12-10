// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Works the examples of ../../permission-prompts.md through model.mjs and
// prints them as the drawings and tables of that document. Run it as
// README.md says, and compare with expected.txt.

import {
  DEFAULTS,
  DISMISSALS,
  ENGINE_KINDS,
  GESTURE_MS,
  GUARD_MS,
  KINDS,
  KIND_ORDER,
  MODES,
  MODE_NAME,
  STRINGS,
  STRING_USE,
  TAKE_BACK_WEEKS,
  answer,
  beside,
  bringToFront,
  click,
  closeTab,
  days,
  defaultFor,
  dismiss,
  fill,
  isQuiet,
  navigate,
  newWorld,
  openTab,
  question,
  reload,
  remove,
  request,
  restart,
  rows,
  run,
  start,
  stop,
  tabName,
  wait,
} from "./model.mjs";

const row = (cells) => `| ${cells.join(" | ")} |`;
const code = (text) => `\`${text}\``;
const section = (name) => console.log(`\n== ${name} ==`);
const problems = [];
const check = (ok, what) => {
  if (!ok) problems.push(what);
};
const counts = {};
const counted = (name) => {
  counts[name] = (counts[name] ?? 0) + 1;
};
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const longDate = (date) => {
  const [year, month, day] = date.split("-").map(Number);
  return `${day} ${MONTHS[month - 1]} ${year}`;
};

// ---------- Drawings (section 3.1) ----------

const WIDTH = 56;

function wrap(text, width) {
  const lines = [];
  let line = "";
  for (const word of text.split(" ")) {
    if (line && `${line} ${word}`.length > width) {
      lines.push(line);
      line = word;
    } else {
      line = line ? `${line} ${word}` : word;
    }
  }
  if (line) lines.push(line);
  return lines;
}

const pad = (text) => `  | ${text.padEnd(WIDTH)} |`;
const edge = `  +${"-".repeat(WIDTH + 2)}+`;

function drawing(kinds, host, address, options = {}, before = "(S)") {
  const q = question(kinds, host, options);
  const buttons = q.answers.map((name) => `[ ${name} ]`);
  const gap = " ".repeat(Math.floor((WIDTH - buttons.join("").length) / 2));
  const lines = [` ${before} ${q.label}   ${address}`, edge];
  for (const line of q.lines) lines.push(...wrap(line, WIDTH).map(pad));
  lines.push(pad(""), pad(buttons.join(gap)), pad(""));
  lines.push(...wrap(q.change, WIDTH).map(pad), edge);
  return lines.join("\n");
}

section("Drawing 3.1a");
console.log(drawing(["location"], "example.org", "example.org/guide/start"));

section("Drawing 3.1b");
console.log(drawing(["notifications"], "mail.example.org", "mail.example.org/inbox", { privateWindow: true }, "(S) 4"));

section("Drawing 3.1c");
console.log(
  drawing(["camera", "microphone"], "meet.example.net", "meet.example.net/room/blue", { takenBack: true }),
);

// ---------- Section 3.3: the kinds ----------

section("Table 3.3");
console.log(row(["Kind", "Label beside the site button", "First line", "Second line", "Row in the panel", "Can be \"in use\""]));
console.log(row(["---", "---", "---", "---", "---", "---"]));
const forms = [
  ["location", ["location"]],
  ["camera", ["camera"]],
  ["microphone", ["microphone"]],
  ["camera and microphone, asked for together", ["camera", "microphone"]],
  ["notifications", ["notifications"]],
  ["clipboard, reading", ["clipboard"]],
];
for (const [name, kinds] of forms) {
  const q = question(kinds, "example.org");
  const panelRows = kinds.map((kind) => STRINGS[`row_${kind}`]).join("; ");
  console.log(
    row([
      name,
      q.label,
      q.lines[0],
      q.lines[1] ?? "",
      panelRows,
      kinds.every((kind) => KINDS[kind].inUse) ? "yes" : "no",
    ]),
  );
  counted("kinds");
  check(q.lines[0].split(" ").length <= 12, `the first line for ${name} is longer than 12 words`);
  check(q.label.endsWith("?"), `the label for ${name} is not a question`);
}

// ---------- Section 3.4: the engine's list ----------

section("Table 3.4");
console.log(row(["In the engine's list", "What the component does"]));
console.log(row(["---", "---"]));
for (const [name, what] of ENGINE_KINDS) {
  console.log(row([code(name), what]));
  counted("engine kinds");
}
check(ENGINE_KINDS.length === 13, "the engine's list has thirteen kinds, and the table has another number");
for (const kind of KIND_ORDER) {
  const engine = KINDS[kind].engine;
  if (engine)
    check(
      ENGINE_KINDS.some(([name, , what]) => name === engine && what === "question"),
      `${kind} has a question and is not asked in the table of the engine's kinds`,
    );
}

// ---------- Section 4.3: the answers, worked ----------

section("Table 4.3");
console.log(row(["#", "What happens", "Result", "The row for the location in that tab's panel"]));
console.log(row(["---", "---", "---", "---"]));
{
  const world = newWorld();
  let number = 0;
  const locationRow = (id) => {
    const found = rows(world, id).find(([what]) => what === STRINGS.row_location);
    return found ? `${found[1]} [${found[2]}]` : "no row";
  };
  const step = (what, id, act, expect) => {
    const result = act();
    const text = typeof result === "string" ? result : result.text;
    console.log(row([++number, what, text, locationRow(id)]));
    counted("answers");
    if (expect) check(text === expect || result.code === expect, `section 4.3, row ${number}: expected ${expect}, got ${text}`);
  };
  const ask = (id) => request(world, id, ["location"]);
  const clickAndAsk = (id) => {
    click(world, id);
    wait(world, 1000);
    return ask(id);
  };

  openTab(world, 1, { host: "example.org" });
  step("Tab 1 shows `example.org`. The person clicks \"Find a shop near me\", and the page asks", 1, () => clickAndAsk(1), "question");
  step("The person chooses \"Allow this time\"", 1, () => (answer(world, 1, "once"), "Allowed, in tab 1"));
  step("Ten minutes later the page asks again, with no click", 1, () => (wait(world, 600000), ask(1)), "allowed");
  openTab(world, 2, { host: "example.org" });
  step("Tab 2 opens the same site. A click, and the page asks", 2, () => clickAndAsk(2), "question");
  step("The person presses F6 and then Escape", 2, () => (dismiss(world, 2), "Closed without an answer"));
  step("A click in tab 2, and the page asks again", 2, () => clickAndAsk(2), "closed-here");
  step("Tab 1 is reloaded, and the page asks with no click", 1, () => (bringToFront(world, 1), reload(world, 1), ask(1)), "allowed");
  step(
    "Tab 1 goes to `example.net` and comes back to `example.org`. A click, and the page asks",
    1,
    () => (navigate(world, 1, "example.net"), navigate(world, 1, "example.org"), clickAndAsk(1)),
    "question",
  );
  step("The person chooses \"Always allow\"", 1, () => (answer(world, 1, "always"), "Allowed, in every tab"));
  step("Tab 2 is reloaded, and the page asks with no click", 2, () => (bringToFront(world, 2), reload(world, 2), ask(2)), "allowed");
  step(
    "The browser is closed and started again. A tab opens `example.org`, and the page asks with no click",
    3,
    () => (restart(world), openTab(world, 3, { host: "example.org" }), ask(3)),
    "allowed",
  );
  openTab(world, 4, { host: "example.org", isPrivate: true });
  step("A private window opens `example.org`. The page asks with no click", 4, () => ask(4), "no-gesture");
  step("A click in the private window, and the page asks", 4, () => clickAndAsk(4), "question");
  step("The person chooses \"Block\" there", 4, () => (answer(world, 4, "block"), "Blocked, in private windows"));
  step("In the ordinary window, the page asks with no click", 3, () => ask(3), "allowed");
  step(
    "The last private window is closed. A new one opens `example.org`; a click, and the page asks",
    5,
    () => (closeTab(world, 4), openTab(world, 5, { host: "example.org", isPrivate: true }), clickAndAsk(5)),
    "question",
  );
  step("In the ordinary window, the person presses \"Remove\" in the panel", 3, () => (remove(world, 3, "location"), "Forgotten"));
  step("The page asks with no click", 3, () => ask(3), "no-gesture");
  step("A click, and the page asks", 3, () => clickAndAsk(3), "question");
  step("The person chooses \"Block\"", 3, () => (answer(world, 3, "block"), "Blocked, in every tab"));
  step(
    "Next week the person clicks \"Find a shop near me\" again",
    3,
    () => {
      days(world, 7);
      reload(world, 3);
      const result = clickAndAsk(3);
      check(result.label === "Location blocked", "section 4.3: a blocked request after a click shows no label");
      return `${result.text}. The label "${result.label}" stands beside the site button`;
    },
  );
}

// ---------- Section 5.2: requests, worked ----------

section("Table 5.2");
console.log(row(["#", "What happens", "What the person sees", "Why"]));
console.log(row(["---", "---", "---", "---"]));
{
  let number = 0;
  const sees = (result) => {
    if (result.code === "question") return `The question "${result.question.label}", naming ${code(result.question.lines[0].split(" ")[0])}`;
    if (result.code === "allowed") return "No question. It is allowed";
    if (result.code === "blocked") return result.label ? `No question. The label "${result.label}"` : "No question";
    if (result.code === "waits") return "The first question stays; the second waits behind it";
    if (isQuiet(result.code)) return "No question. A row in the panel: \"asked, not answered\"";
    return "No question";
  };
  const show = (what, result, expect) => {
    console.log(row([++number, what, sees(result), result.text]));
    counted("requests");
    check(result.code === expect, `section 5.2, row ${number}: expected ${expect}, got ${result.code}`);
  };
  const fresh = (options = {}) => {
    const world = newWorld();
    openTab(world, 1, { host: "example.org", ...options });
    return world;
  };

  let world = fresh();
  click(world, 1);
  wait(world, 1000);
  show("The person clicks a button on the page. One second later the page asks for the location", request(world, 1, ["location"]), "question");

  world = fresh();
  show("The page asks for the location while it is loading. Nobody has clicked", request(world, 1, ["location"]), "no-gesture");

  world = fresh();
  click(world, 1);
  wait(world, 6000);
  show("The person clicks. Six seconds later the page asks to show notifications", request(world, 1, ["notifications"]), "no-gesture");

  world = fresh();
  click(world, 1);
  wait(world, 2000);
  show("The person presses a key in a field of the page. Two seconds later the page asks for the microphone", request(world, 1, ["microphone"]), "question");

  world = fresh();
  click(world, 1);
  openTab(world, 2, { host: "example.com" });
  wait(world, 1000);
  show("The person clicks, and at once goes to another tab. The page, now behind, asks for the location", request(world, 1, ["location"]), "background");

  world = fresh({ host: "meet.example.net" });
  click(world, 1);
  wait(world, 500);
  show("The person clicks \"Join\". The page asks for the camera and the microphone in one request", request(world, 1, ["camera", "microphone"]), "question");

  world = fresh();
  click(world, 1);
  wait(world, 500);
  request(world, 1, ["location"]);
  show("A question for the location is open. The page also asks to show notifications", request(world, 1, ["notifications"]), "waits");
  answer(world, 1, "once");
  check(world.tabs.get(1).open?.kinds[0] === "notifications", "section 5.2: the question that waited is not shown after the first was answered");

  world = fresh({ host: "example.com", address: "http://example.com/login" });
  click(world, 1);
  show("A page loaded without encryption (`http://example.com/login`) asks for the location after a click", request(world, 1, ["location"]), "not-secure");

  world = fresh({ host: "localhost:3000", address: "http://localhost:3000/" });
  click(world, 1);
  show("A page from this computer (`http://localhost:3000/`) asks for the camera after a click", request(world, 1, ["camera"]), "question");

  world = fresh({ host: "", address: "file:///home/ana/notes/draft.html" });
  click(world, 1);
  show("A file on this computer asks for the microphone after a click", request(world, 1, ["microphone"]), "not-a-site");

  world = fresh();
  click(world, 1);
  wait(world, 500);
  show(
    "A map from `maps.example.net`, shown inside a page of `example.org` that passes the location on to it, asks after a click on the map",
    request(world, 1, ["location"]),
    "question",
  );

  world = fresh();
  for (let time = 0; time < DISMISSALS; time += 1) {
    reload(world, 1);
    click(world, 1);
    request(world, 1, ["notifications"]);
    dismiss(world, 1);
  }
  reload(world, 1);
  click(world, 1);
  show(
    `The question about notifications was closed without an answer on ${DISMISSALS} visits to the page today. On the fourth, after a click, the page asks again`,
    request(world, 1, ["notifications"]),
    "closed-often",
  );

  world = fresh({ host: "meet.example.net" });
  click(world, 1);
  request(world, 1, ["camera"]);
  answer(world, 1, "always");
  openTab(world, 2, { host: "example.com" });
  show("The camera is always allowed. The page tries to start it while its tab is behind another", start(world, 1, ["camera"]), "allowed-background");

  world = fresh();
  click(world, 1);
  request(world, 1, ["clipboard"]);
  answer(world, 1, "always");
  wait(world, 60000);
  show("Reading the clipboard is always allowed. A minute after the last click, the page reads it", request(world, 1, ["clipboard"]), "allowed-no-gesture");
  click(world, 1);
  show("The person clicks \"Paste\" on the page, and the page reads the clipboard", request(world, 1, ["clipboard"]), "allowed");

  world = fresh({ host: "meet.example.net" });
  click(world, 1);
  request(world, 1, ["camera"]);
  answer(world, 1, "always");
  start(world, 1, ["camera"]);
  stop(world, 1);
  wait(world, 2000);
  show("The camera is always allowed and in use. The person presses \"Stop\". Two seconds later the page starts it again", start(world, 1, ["camera"]), "allowed-stopped");
  click(world, 1);
  show("The person clicks \"Turn camera on\" on the page", start(world, 1, ["camera"]), "allowed");

  world = fresh();
  click(world, 1);
  show("The page asks for something this browser does not offer (MIDI devices)", request(world, 1, ["midi"]), "not-offered");
}

// ---------- Section 6.2: taking back, worked ----------

section("Table 6.2");
console.log(row(["#", "What was answered, and what happened since", "On", "Then"]));
console.log(row(["---", "---", "---", "---"]));
{
  let number = 0;
  const show = (what, on, then) => {
    console.log(row([++number, what, longDate(on), then]));
    counted("taking back");
  };
  const allow = (kind, host = "meet.example.net") => {
    const world = newWorld({ today: "2026-12-10" });
    openTab(world, 1, { host });
    click(world, 1);
    request(world, 1, [kind]);
    answer(world, 1, "always");
    start(world, 1, [kind]);
    return world;
  };
  const state = (world, kind, host = "meet.example.net") =>
    world.kept.has(`${host} ${kind}`) ? "Still allowed" : "Taken back";

  let world = allow("camera");
  days(world, TAKE_BACK_WEEKS * 7 - 1);
  show("\"Always allow\" for the camera on 10 December 2026, used that day and not since", world.today, state(world, "camera"));
  check(state(world, "camera") === "Still allowed", "section 6.2: taken back a day early");
  days(world, 1);
  show("The same, one day later", world.today, state(world, "camera"));
  check(state(world, "camera") === "Taken back", "section 6.2: not taken back on the day");

  world = allow("camera");
  days(world, 41);
  click(world, 1);
  start(world, 1, ["camera"]);
  const usedOn = world.today;
  days(world, TAKE_BACK_WEEKS * 7 - 1);
  const before = state(world, "camera");
  days(world, 1);
  show(`"Always allow" for the camera on 10 December 2026, used again on ${longDate(usedOn)}`, world.today, state(world, "camera"));
  check(before === "Still allowed" && state(world, "camera") === "Taken back", "section 6.2: the count does not start again with a use");

  world = allow("camera");
  for (let day = 0; day < TAKE_BACK_WEEKS * 7; day += 1) {
    days(world, 1);
    if (world.tabs.has(1)) reload(world, 1);
  }
  show("\"Always allow\" for the camera on 10 December 2026. The site is visited every day, and the camera is never used", world.today, state(world, "camera"));
  check(state(world, "camera") === "Taken back", "section 6.2: a visit counted as a use of the camera");

  world = allow("notifications", "mail.example.org");
  days(world, 22);
  reload(world, 1);
  const visited = world.today;
  days(world, TAKE_BACK_WEEKS * 7 - 1);
  const beforeN = state(world, "notifications", "mail.example.org");
  days(world, 1);
  show(`"Always allow" for notifications on 10 December 2026. A page of the site was last open on ${longDate(visited)}`, world.today, state(world, "notifications", "mail.example.org"));
  check(beforeN === "Still allowed" && state(world, "notifications", "mail.example.org") === "Taken back", "section 6.2: for notifications an open page does not count as use");

  world = newWorld({ today: "2026-12-10" });
  openTab(world, 1, { host: "example.org" });
  click(world, 1);
  request(world, 1, ["location"]);
  answer(world, 1, "block");
  days(world, 365);
  show("\"Block\" for the location on 10 December 2026", world.today, world.kept.has("example.org location") ? "Still blocked" : "Taken back");
  check(world.kept.has("example.org location"), "section 6.2: a block was taken back");

  world = allow("microphone");
  world.today = "2027-02-25";
  restart(world);
  show("\"Always allow\" for the microphone on 10 December 2026. The browser is not started for eleven weeks", world.today, `${state(world, "microphone")}, at the start, before any page is loaded`);
  check(state(world, "microphone") === "Taken back", "section 6.2: nothing taken back at the start");

  openTab(world, 2, { host: "meet.example.net" });
  const panelRow = rows(world, 2).find(([what]) => what === STRINGS.row_microphone);
  click(world, 2);
  const again = request(world, 2, ["microphone"]);
  show(
    "After that, the person opens the site and clicks \"Join\"",
    world.today,
    `The question, with the line "${again.question.lines[1]}" Until then the panel's row reads "${panelRow[1]}"`,
  );
  check(again.code === "question" && again.question.lines.length === 2, "section 6.2: the question after a taking back does not say so");
}

// ---------- Section 7.3: beside the site button, worked ----------

section("Table 7.3");
console.log(row(["#", "Page on screen", "In use", "Also", "Room in the field", "Beside the address", "Description of the site button", "Name of the tab"]));
console.log(row(["---", "---", "---", "---", "---", "---", "---", "---"]));
{
  const SHAPE = { "blocking on": "(S)", "blocking off": "(S/)", "not secure": "(!)", plain: "(p)" };
  const on = { blocker: "on", offSites: new Set() };
  const off = { blocker: "on", offSites: new Set(["example.net"]) };
  const guide = { address: "https://example.org/guide/start", tls: "secure", siteKey: "example.org", count: 11, title: "Example Domain" };
  const meet = { address: "https://meet.example.net/room/blue", tls: "secure", siteKey: "example.net", count: 0, title: "Blue room" };
  const local = { address: "http://localhost:3000/", tls: null, siteKey: "localhost", count: 0, title: "Test page" };
  const cases = [
    [guide, on, [], {}, "wide"],
    [guide, on, ["camera"], {}, "wide"],
    [meet, on, ["camera", "microphone"], {}, "wide"],
    [meet, on, ["camera", "microphone", "location"], {}, "wide"],
    [guide, on, ["location"], {}, "wide"],
    [meet, on, ["camera"], { question: ["microphone"] }, "wide"],
    [guide, on, [], { question: ["location"] }, "wide"],
    [guide, on, [], { blocked: ["location"] }, "wide"],
    [local, on, ["microphone"], {}, "wide"],
    [meet, off, ["camera"], {}, "wide"],
    [meet, on, ["camera"], { question: ["microphone"] }, "narrow"],
    [guide, on, [], { blocked: ["location"] }, "narrow"],
    [meet, on, ["camera", "microphone"], {}, "narrowest"],
  ];
  let number = 0;
  for (const [page, settings, inUse, also, width] of cases) {
    const result = beside({ page, settings, inUse, width, ...also });
    const alsoText = also.question
      ? `a question is open: ${question(also.question, "x").label}`
      : also.blocked
        ? "a blocked request followed a click"
        : "";
    console.log(
      row([
        ++number,
        code(page.address),
        inUse.join(", "),
        alsoText,
        width,
        code([SHAPE[result.shape], ...result.parts].join("  ")),
        result.description,
        tabName(page.title, inUse),
      ]),
    );
    counted("marks");
    // PI8: whatever the room, a use is never without its mark and its "Stop".
    if (inUse.length) check(result.parts.some((part) => part.includes(`[${STRINGS.stop}]`)), `section 7.3, row ${number}: a use without "Stop"`);
    check(result.shape !== undefined, `section 7.3, row ${number}: no shape`);
  }
}

// ---------- Section 9.1: the two modes ----------

section("Table 9.1");
console.log(row(["Default", "What it decides", ...MODES.map((mode) => MODE_NAME[mode])]));
console.log(row(["---", "---", ...MODES.map(() => "---")]));
for (const entry of DEFAULTS) {
  const values = MODES.map((mode) => defaultFor(entry, mode));
  console.log(row([entry[0], entry[1], ...values]));
  counted("defaults");
  check(new Set(values).size === 1, `a default differs between the modes: ${entry[0]}`);
}
check(MODES.length === 2 && MODE_NAME[MODES[0]] === "User-friendly" && MODE_NAME[MODES[1]] === "Privacy first", "the names of the modes are not those of the first-run screen");

// ---------- Section 11.3: the question from the keyboard, worked ----------

section("Table 11.3");
console.log(row(["#", "The person", "Keys and clicks", "The question", "Remembered", "Focus ends on", "The page received"]));
console.log(row(["---", "---", "---", "---", "---", "---", "---"]));
{
  const runs = [
    ["Goes on typing in the page", ["h", "e", "Enter"], { open: true, focus: "the page", got: 3 }],
    ["Presses Escape while focus is in the page", ["Escape"], { open: true, focus: "the page", got: 1 }],
    ["Goes to the question with F6 and reads it", ["F6"], { open: true, focus: "question: the sentence", got: 0 }],
    ["Blocks", ["F6", "Tab", "Enter"], { outcome: "answered: Block", focus: "the page", got: 0 }],
    ["Allows this time", ["F6", "Tab", "Tab", "Space"], { outcome: "answered: Allow this time", focus: "the page", got: 0 }],
    ["Allows always, going backwards with Shift+Tab", ["F6", "Shift+Tab", "Enter"], { outcome: "answered: Always allow", focus: "the page", got: 0 }],
    ["Goes round the three answers and back to the first", ["F6", "Tab", "Tab", "Tab", "Tab"], { open: true, focus: "question: Block", got: 0 }],
    ["Closes the question with Escape", ["F6", "Escape"], { outcome: "closed without an answer", focus: "the page", got: 0 }],
    ["Passes through the question to the toolbar and back to the page", ["F6", "F6", "F6"], { open: true, focus: "the page", got: 0 }],
    [
      "Comes from the address field: Shift+Tab to the site button, Enter, then blocks",
      ["Shift+Tab", "Enter", "Tab", "Enter"],
      { outcome: "answered: Block", focus: "the site button", got: 0 },
      { focus: "the address field" },
    ],
    ["Presses Enter on the sentence", ["F6", "Enter"], { open: true, focus: "question: the sentence", got: 0 }],
    [
      "Double-clicks on the page as the question appears, with the pointer where \"Allow this time\" comes up",
      [["click: Allow this time", 200]],
      { open: true, focus: "the page", got: 0, dropped: 1 },
    ],
    [
      "Clicks \"Allow this time\" twice in quick succession, then once more after a pause",
      [["click: Allow this time", 200], ["click: Allow this time", 300], ["click: Allow this time", 900]],
      { outcome: "answered: Allow this time", focus: "the page", got: 0, dropped: 2 },
    ],
    ["Clicks \"Block\" a fifth of a second after the question appears", [["click: Block", 200]], { outcome: "answered: Block", focus: "the page", got: 0 }],
    ["Clicks on the page two seconds after the question appears", [["click: the page", 2000]], { outcome: "closed without an answer", focus: "the page", got: 1 }],
    ["Clicks on the page a fifth of a second after the question appears", [["click: the page", 200]], { open: true, focus: "the page", got: 1 }],
    ["Clicks the label beside the site button, then presses Tab and Enter", ["click: the label", "Tab", "Enter"], { outcome: "answered: Block", focus: "the page", got: 0 }],
  ];
  let number = 0;
  for (const [who, steps, want, startAt] of runs) {
    const end = run(steps, startAt);
    const keys = steps.map((step) => (Array.isArray(step) ? `${step[0]} (after ${step[1] / 1000} s)` : step)).join(", ");
    const what = end.open ? "still open" : end.outcome;
    const got = end.pageGot.length ? end.pageGot.join(", ") : "nothing";
    console.log(row([++number, who, keys, end.dropped ? `${what}; ${end.dropped} ${end.dropped === 1 ? "click" : "clicks"} dropped` : what, end.remembered, end.focus, got]));
    counted("runs");
    // A run that ends somewhere else than was meant is a failure.
    if (want.open) check(end.open, `section 11.3, row ${number}: the question closed`);
    if (want.outcome) check(end.outcome === want.outcome, `section 11.3, row ${number}: ended as ${end.outcome}`);
    check(end.focus === want.focus, `section 11.3, row ${number}: focus ended on ${end.focus}`);
    check(end.pageGot.length === want.got, `section 11.3, row ${number}: the page received ${end.pageGot.length} keys or clicks`);
    check((end.dropped ?? 0) === (want.dropped ?? 0), `section 11.3, row ${number}: ${end.dropped} presses dropped`);
    // PK5: no answer without a deliberate press on an answer.
    if (end.remembered !== "nothing") check(/Enter|Space|click: (Block|Allow|Always)/.test(keys), `section 11.3, row ${number}: an answer without a press on it`);
  }
  // PK4: Tab visits the answers in the order in which they stand, and comes round.
  const order = ["F6", "Tab", "Tab", "Tab"].reduce((seen, step, index, all) => {
    const end = run(all.slice(0, index + 1));
    return [...seen, end.focus];
  }, []);
  check(
    order.join(" > ") === "question: the sentence > question: Block > question: Allow this time > question: Always allow",
    `Tab does not follow the order on the screen: ${order.join(" > ")}`,
  );
  const back = run(["F6", "Tab", "Shift+Tab"]).focus;
  check(back === "question: Always allow", "Shift+Tab from the first answer does not go to the last");
}

// ---------- Section 12: what a screen reader is given ----------

section("Table 12");
console.log(row(["Part", "Type", "Name", "Description"]));
console.log(row(["---", "---", "---", "---"]));
{
  const q = question(["location"], "example.org");
  const weeks = { weeks: TAKE_BACK_WEEKS, host: "example.org" };
  const parts = [
    ["The question", code("Dialog"), q.label, `${q.lines[0]} ${q.change}`],
    ["Its opening", code("Alert"), "", fill(STRINGS.said_question, { sentence: q.lines[0] })],
    ["The sentence, where focus lands", code("Group"), q.lines[0], ""],
    ["\"Block\"", code("Button"), STRINGS.answer_block, fill(STRINGS.tip_block, weeks)],
    ["\"Allow this time\"", code("Button"), STRINGS.answer_once, fill(STRINGS.tip_once, weeks)],
    ["\"Always allow\"", code("Button"), STRINGS.answer_always, fill(STRINGS.tip_always, weeks)],
    ["The label beside the site button", "none of its own: it is part of the question", "", ""],
    ["The mark", code("Group"), fill(STRINGS.mark_in_use, { what: "Camera" }), ""],
    ["\"Stop\" in the mark", code("Button"), fill(STRINGS.stop_name, { what: "camera" }), fill(STRINGS.mark_in_use, { what: "Camera" }) + "."],
    ["The label after a blocked request", code("Button"), fill(STRINGS.blocked_label, { what: "Location" }), "Opens Site information."],
    ["An answer given", code("Status"), "", fill(STRINGS.said_once, { host: "example.org", row: STRINGS.row_location })],
    ["A use beginning", code("Status"), "", fill(STRINGS.said_start, { host: "meet.example.net", what: "camera and microphone" })],
    ["A use ending", code("Status"), "", fill(STRINGS.said_end, { host: "meet.example.net", what: "camera and microphone" })],
    ["After \"Stop\"", code("Status"), "", fill(STRINGS.said_stopped, { host: "meet.example.net", what: "camera and microphone" })],
    ["A tab whose page is using something", code("Tab"), tabName("Blue room", ["camera", "microphone"]), ""],
  ];
  for (const part of parts) {
    console.log(row(part));
    counted("parts");
  }
}

// ---------- Section 13: every word ----------

section("Table 13");
console.log(row(["Name", "Text", "Where"]));
console.log(row(["---", "---", "---"]));
for (const [name, text] of Object.entries(STRINGS)) {
  console.log(row([code(name), text, STRING_USE[name] ?? ""]));
  counted("strings");
  check(STRING_USE[name], `the string ${name} has no place in the table of section 13`);
  check(!/donat/i.test(text), `the string ${name} mentions donations`);
  check(!/\b(safe|secure site|trusted)\b/i.test(text), `the string ${name} calls something safe or trusted`);
}
for (const name of Object.keys(STRING_USE)) check(name in STRINGS, `the table of section 13 names a string that does not exist: ${name}`);
// The three answers are the words of section 5.7 of the UX direction.
check(
  [STRINGS.answer_block, STRINGS.answer_once, STRINGS.answer_always].join(", ") === "Block, Allow this time, Always allow",
  "the three answers are not the words of the UX direction",
);
check(STRINGS.q_label_location === "Use your location?" && STRINGS.q_sentence_location === "{host} wants to know your location.", "the question for the location is not that of the UX direction");
check(STRINGS.row_location === "Use your location", "the row for the location is not that of the site button's specification");
check(STRINGS.state_in_use === "in use now" && STRINGS.stop === "Stop" && STRINGS.btn_remove === "Remove", "the words of a row are not those of the site button's specification");

// ---------- Check ----------

section("Check");
const summary = Object.entries(counts)
  .map(([name, count]) => `${count} ${name}`)
  .join(", ");
console.log(`Worked: ${summary}.`);
console.log(`Numbers used: a click or key press counts for ${GESTURE_MS / 1000} seconds; the allowing answers wait ${GUARD_MS / 1000} second; ${TAKE_BACK_WEEKS} weeks without use; ${DISMISSALS} closings.`);
if (problems.length) {
  for (const problem of problems) console.log(`FAILED: ${problem}`);
  process.exitCode = 1;
} else {
  console.log("All the model's own checks passed.");
}
