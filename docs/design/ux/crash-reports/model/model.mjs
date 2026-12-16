// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A model of ../../crash-reports.md: what the browser keeps of a crash, what
// a crash report holds and never holds, when the person is asked, the page
// that shows the report, and what each act sends. It is a throwaway, written
// so that the rules can be run before anything is built. Each part names the
// rules it carries out. A build with a button that sends is not modelled:
// the document has rules for it (CH) and no screens.

// ---------- Made-up values (the document says so where they are shown) ----------

export const FORM_ADDRESS = "https://code.example/browser/reports/new"; // the public form of the broken-site flow (its rule NW2)
export const PRIVATE_FORM_ADDRESS = "https://code.example/browser/security/report"; // its private form
export const FORM_HOST = "code.example";
export const VERSION = "1.4.2";
export const PLATFORM = "windows-x86_64";

// ---------- Fixed numbers (each is a judgement; section 18 of the document) ----------

export const STEP_LIMIT = 60; // CR6
export const NAME_LIMIT = 300; // CR6: the longest name of a function that is shown
export const PATH_LIMIT = 200; // CR5: the longest path that is named
export const TEXT_LIMIT = 1000; // CP3

// ---------- Every word (section 13) ----------
// Each string is here once: its name, its words, where it stands and what it
// is: "heading", "text", "button", "label", "status", "report" (a line of a
// report) or "word" (filled into another string).

export const STRINGS = [
  // The crash line (CQ)
  ["ask_page", "A part of this browser stopped while it was showing a page in this tab.", "The crash line, in each tab whose page stopped", "text"],
  ["ask_browser", "Before this start, this browser stopped by itself.", "The crash line, at a start after the browser itself stopped", "text"],
  ["ask_look", "Do you want to see a report of the crash? Looking at it sends nothing.", "The crash line, after its first sentence", "text"],
  ["ask_see", "See the report", "Button of the crash line", "button"],
  ["ask_no", "No", "Button of the crash line", "button"],
  ["ask_no_name", "No, close this message", "That button's name for assistive tools, and its tooltip", "label"],
  // The crash report page (CP)
  ["page_title", "A report of a crash", "Heading of the crash report page", "heading"],
  ["page_intro", "Nothing on this page is sent anywhere. This is what this browser kept of the crash. You can copy it and post it yourself in a public form.", "First paragraph of the crash report page", "text"],
  ["page_holds", "The report names the part of this browser's own program that stopped. This browser puts no address into it, nothing of any page, and nothing that tells you or this computer from anyone else.", "Second paragraph", "text"],
  ["page_describe", "Say what you were doing, if you like", "Label of the text field", "label"],
  ["page_delete", "A post stays in the public form until it is deleted. If you want yours deleted, say so in a comment under it, and the makers delete it.", "Above the button that opens the public form, after the sentence taken from the broken-site flow", "text"],
  ["page_security", "If the crash comes back every time you open a certain page, it may be a security problem. Then do not post the report in the public form, where everyone can read it. Report it in the private form. That form is another page of {form_host}: it opens in a new tab, and it needs an account with it too.", "Above the button that opens the private form", "text"],
  ["page_none", "There is no crash to report here", "Heading of the page when it is opened by its address", "heading"],
  ["page_none_how", "After a crash, this browser asks whether you want to see a report of it. It keeps no list of crashes.", "Under that heading", "text"],
  // The lines of a report (CR, section 5)
  ["r_kind", "A crash of the browser", "A report: its first line", "report"],
  ["r_part", "What stopped: {part}", "A report", "report"],
  ["r_how", "How it stopped: {how}", "A report", "report"],
  ["r_description", "Description: {description}", "A report, if the person wrote one", "report"],
  ["r_browser", "Browser: version {version}, {platform}", "A report", "report"],
  ["r_thread", "Thread: {thread}", "A report, for a fault that the program found", "report"],
  ["r_where", "Where: {file}, line {line}", "A report, where the place is known", "report"],
  ["r_steps", "Steps before it: {count}", "A report, for a fault that the program found; the lines of the steps follow, set in, and the number is the number of those lines before any are left out", "report"],
  ["r_more", "and {n} more that are not listed", "A report, after the sixtieth line of steps", "report"],
  ["w_part_page", "the part that shows a page", "Filled into \"What stopped\"", "word"],
  ["w_part_browser", "the browser itself", "Filled into \"What stopped\"", "word"],
  ["w_how_fault", "by itself, at a fault it found", "Filled into \"How it stopped\"", "word"],
  ["w_how_lost", "it was ended or lost, and no more is known", "Filled into \"How it stopped\"", "word"],
  ["w_outside", "(outside this browser's own code)", "A step that is not in a file of the browser's package", "word"],
  ["w_unnamed", "(a step of this browser that has no name)", "A step in a file of the browser's package of which neither a name nor a place is known", "word"],
  ["w_no_file", "(a file outside the browser's source)", "A path that cannot be named", "word"],
  ["w_at", "({program}, at {number})", "A step in a build that holds no names", "word"],
  ["w_t_script", "script", "Kind of thread", "word"],
  ["w_t_style", "style", "Kind of thread", "word"],
  ["w_t_worker", "worker", "Kind of thread", "word"],
  ["w_t_network", "network", "Kind of thread", "word"],
  ["w_t_storage", "storage", "Kind of thread", "word"],
  ["w_t_painting", "painting", "Kind of thread", "word"],
  ["w_t_canvas", "canvas", "Kind of thread", "word"],
  ["w_t_fonts", "fonts", "Kind of thread", "word"],
  ["w_t_media", "media", "Kind of thread", "word"],
  ["w_t_tabs", "tabs and frames", "Kind of thread", "word"],
  ["w_t_window", "the window", "Kind of thread", "word"],
  ["w_t_another", "another", "Kind of thread, for every name that is not on the list", "word"],
];

// Words that the crash report page takes from the broken-site flow, with the
// name each has there. The examples compare them with that document's model.
export const BORROWED = [
  ["rep_describe_note", "Leave out passwords, names and anything else that is private: the form is public.", "Under the text field", "text"],
  ["rep_text", "The report, in full", "Label of the report's text", "label"],
  ["rep_text_note", "This is everything. Nothing is added when you copy it, and this browser keeps no copy.", "Under the report's text", "text"],
  ["rep_copy", "Copy the report", "Button", "button"],
  ["rep_copied", "Copied. Nothing was sent.", "Said, and shown under the button, after it is pressed", "status"],
  ["rep_form_note", "This opens a page of {form_host} in a new tab, and sends it nothing of the report. To post there you need an account with it. What you post can be read by everyone, under your account's name.", "Above the button that opens the public form", "text"],
  ["rep_form", "Open the public form", "Button", "button"],
  ["rep_private", "Open the private form", "Button", "button"],
];

const ALL = [...STRINGS, ...BORROWED];

export const text = (id) => {
  const found = ALL.find(([name]) => name === id);
  if (!found) throw new Error(`no string named ${id}`);
  return found[1];
};

export const fill = (id, values = {}) =>
  text(id).replace(/\{([a-z_]+)\}/g, (whole, key) => {
    if (!(key in values)) throw new Error(`${id}: nothing to fill {${key}} with`);
    return String(values[key]);
  });

// ---------- What the browser takes from a crash (CR2 to CR7) ----------

// CR5: a path is named only where it begins at a place that the build knows,
// and then whole. Nothing is cut off the front of a path that merely runs
// through a folder with a familiar name: a program cannot tell which part of
// a strange path is a person's folder.
const ROOTS = ["components", "ports", "preck", "support", "third_party"];

// What this build is made from, as the build itself lists it (made up here):
// its packages by name and version, the repositories it fetched by the name
// of their folder, and the one compiler it was built with.
export const PACKAGES = ["tokio-1.38.0", "smallvec-1.13.2"];
export const FETCHED = ["boa-1a2b3c4d5e6f7a8b"];
export const COMPILER = "9fc6b43126469e3858e2fe86cafb4f0fd5068869";

// What is kept of a path is one run of visible characters, with no space in
// it, so that a path cannot bring a line of its own into a report.
const named = (parts) => {
  const path = parts.join("/");
  return path.length <= PATH_LIMIT && /^[\x21-\x7e]+$/.test(path) ? path : text("w_no_file");
};

export function cleanPath(path) {
  if (typeof path !== "string" || !path.trim()) return null;
  const whole = path.replace(/\\/g, "/");
  const parts = whole.split("/").filter((part) => part && part !== ".");
  if (parts.includes("..")) return text("w_no_file");
  const last = parts.length - 1; // the file itself is never the place a path is named from
  // The browser's own source: a path that begins with one of its folders, with no slash and no drive before it. It is named whole.
  if (!whole.startsWith("/") && last >= 1 && ROOTS.includes(parts[0])) return named(parts);
  // A package or a fetched repository that this build is made from, in the layout in which the build tool keeps it: the last one counts.
  let from = -1;
  for (let index = 0; index < last; index += 1) {
    const registry = index >= 3 && parts[index - 3] === "registry" && parts[index - 2] === "src" && PACKAGES.includes(parts[index]);
    const checkout = index >= 2 && index + 1 < last && parts[index - 2] === "git" && parts[index - 1] === "checkouts" && FETCHED.includes(parts[index]);
    if (registry || checkout) from = index;
  }
  if (from >= 0) return named(parts.slice(from));
  // The language's own library, as its makers' build writes it: at the very beginning of the path, under the compiler of this build.
  if (whole.startsWith("/") && last >= 3 && parts[0] === "rustc" && parts[1] === COMPILER && parts[2] === "library") return named(parts.slice(2));
  return text("w_no_file");
}

// CR4: a thread is named by its kind, from a fixed list, and never by the
// name the engine gave it: the name of a worker's thread holds the address
// of the worker's file. A name that is not on the list is "another". Only a
// worker's thread is told by how its name begins.
export const THREADS = [
  [/^Script#\d+$/, "w_t_script"],
  [/^StyleThread#\d+$/, "w_t_style"],
  [/^(WW:|SWW:)/, "w_t_worker"],
  [/^SharedWorkerManager$/, "w_t_worker"],
  [/^(ResourceManager|FetchThread)$/, "w_t_network"],
  [/^(WebStorageManager|IndexedDBManager|ClientStorageThread|CacheStorageThread)$/, "w_t_storage"],
  [/^(WRRenderBackend|WRSceneBuilder#\d+|WRWorker#\d+|PaintTimerThread)$/, "w_t_painting"],
  [/^(WebGL|Canvas)$/, "w_t_canvas"],
  [/^SystemFontService$/, "w_t_fonts"],
  [/^GStreamerBackend$/, "w_t_media"],
  [/^Constellation$/, "w_t_tabs"],
  [/^main$/, "w_t_window"],
];

export const threadKind = (name) => text((THREADS.find(([pattern]) => typeof name === "string" && pattern.test(name)) ?? [null, "w_t_another"])[1]);

// CR6: the files of the browser's own package. A step in any other file of
// the computer (the system's, another program's) is not named.
export const PACKAGED = ["preck-shell", "preck-shell.exe", "preck-content", "preck-content.exe"];
const programName = (file) => file.replace(/\.exe$/, "");

// A name of a function comes from the program. It is one line of visible
// characters that neither begins nor ends with a space, or it is not used.
// Nor is a name used that holds a slash, as a path does, or that could pass
// for one of the fixed lines of a report: one that begins with a bracket,
// or the line that says how many steps are not listed.
const NOT_LISTED = /^and \d+ more that are not listed$/;
const cleanName = (name) => (typeof name === "string" && name.length <= NAME_LIMIT && /^[\x21-\x7e]([\x20-\x7e]*[\x21-\x7e])?$/.test(name) && !/[\\/]/.test(name) && !name.startsWith("(") && !NOT_LISTED.test(name) ? name : null);

// A number that a report shows is a whole number from nought up that the program can hold exactly.
const count = (number) => Number.isSafeInteger(number) && number >= 0;

// CR6: one step of the trace, as a line of the report.
export function stepLine(frame) {
  if (!frame || !PACKAGED.includes(frame.module)) return text("w_outside");
  const name = cleanName(frame.name);
  if (!name) return count(frame.offset) ? fill("w_at", { program: programName(frame.module), number: frame.offset }) : text("w_unnamed");
  const file = cleanPath(frame.file);
  return file && file !== text("w_no_file") && count(frame.line) ? `${name} (${file}:${frame.line})` : name;
}

// CR6: the steps of a record. Steps outside the browser's code that follow
// each other become one line; no other lines are joined.
export function steps(frames) {
  const lines = [];
  for (const frame of frames ?? []) {
    const line = stepLine(frame);
    if (line === text("w_outside") && lines.at(-1) === line) continue;
    lines.push(line);
  }
  return lines;
}

// CR10: where no crash record is made at all.
export const NO_RECORD = ["first-run", "step-one-again", "self-check", "headless"];

// CV2: until a report has somewhere to go, the browser keeps nothing of a
// crash and asks nothing. Somewhere to go is the public form. A build that
// has no crash line keeps nothing either.
export const canAsk = (build) => Boolean(build) && Boolean(build.line) && build.publicForm === true;

// CR1 to CR8: the crash record. `known` is everything that the window or the
// stopping process could lay hands on at that moment. The record takes the
// part, how it stopped, the kind of thread, the place and the steps, and
// nothing else. The engine's words (`known.words`) are never read (CR3).
// `known.windows` are the kinds of window of the tabs whose page the part
// was showing.
export function makeRecord(known, build) {
  if (known.part !== "page" && known.part !== "browser") throw new Error(`no such part: ${known.part}`);
  if (!canAsk(build)) return null;
  if (known.during !== "use") return null; // CR10: only use by a person leaves a record
  if (known.part === "page") {
    if (!Array.isArray(known.windows) || known.windows.length === 0) return null; // a part that was showing no tab: the window is told of none
    if (!known.windows.every((kind) => kind === "ordinary")) return null; // CR8
    if (known.started === false) return null; // CR1: a part that could not be started has not stopped
  }
  const found = Array.isArray(known.frames) && known.frames.length > 0;
  if (known.part === "browser" && !found) return null; // CR1: the first process writes a record only at a fault it found
  const record = { part: known.part, how: found ? "fault" : "lost" };
  if (found) {
    record.thread = threadKind(known.thread);
    const file = known.place ? cleanPath(known.place.file) : null;
    if (file && file !== text("w_no_file") && count(known.place.line)) record.where = { file, line: known.place.line };
    const all = steps(known.frames);
    record.steps = all.slice(0, STEP_LIMIT); // CR6: a crash record keeps the lines that a report lists,
    record.more = all.length - record.steps.length; // and of the rest only how many there were
  }
  return record;
}

// ---------- The report (CR2, CP2, CP3; section 5) ----------

// CP3: what the person writes is one line, as rule NR7 of the broken-site
// flow has it for its description.
const TURNING = /[\u00ad\u061c\u200b\u200e\u200f\u202a-\u202e\u2060-\u206f\ufeff]/g;
const cut = (words) => Array.from(words).slice(0, TEXT_LIMIT).join("");
export const tidy = (written) => cut((written ?? "").replace(TURNING, "").replace(/[\u0000-\u001f\u007f-\u009f\u2028\u2029]+/g, " ").replace(/ {2,}/g, " ").trim()).trimEnd();

// The parts of a report, in their order (section 5.1).
export const PARTS = [
  { id: "kind", string: "r_kind", when: "always", from: "That the page was opened from a crash line" },
  { id: "part", string: "r_part", when: "always", from: "Which process stopped: the one that the engine named, or the first process itself" },
  { id: "how", string: "r_how", when: "always", from: "Whether the stopping process left a trace" },
  { id: "description", string: "r_description", when: "only if the person writes one", from: "What the person types, as one line of at most 1,000 characters" },
  { id: "browser", string: "r_browser", when: "always", from: "The running browser. The kind of computer is the one a download of an update names (own requests, request O3)" },
  { id: "thread", string: "r_thread", when: "only for a fault that the program found", from: "The kind of the thread that stopped, from the list of section 4.3" },
  { id: "where", string: "r_where", when: "only where the place is known and can be named", from: "The file and the line of the program's source at which it stopped, cleaned as section 4.2 shows" },
  { id: "steps", string: "r_steps", when: "only for a fault that the program found", from: "The functions of the program that were at work, the newest first, one line for each or for a run of them outside the browser's code: sixty lines at most, and then how many more there were" },
];

export function reportLines(record, description = "") {
  if (!record) throw new Error("no record, so no report");
  const lines = [text("r_kind")];
  lines.push(fill("r_part", { part: text(record.part === "page" ? "w_part_page" : "w_part_browser") }));
  lines.push(fill("r_how", { how: text(record.how === "fault" ? "w_how_fault" : "w_how_lost") }));
  const said = tidy(description);
  if (said) lines.push(fill("r_description", { description: said }));
  lines.push(fill("r_browser", { version: VERSION, platform: PLATFORM }));
  if (record.how === "fault") {
    lines.push(fill("r_thread", { thread: record.thread }));
    if (record.where) lines.push(fill("r_where", record.where));
    lines.push(fill("r_steps", { count: record.steps.length + record.more }));
    for (const step of record.steps.slice(0, STEP_LIMIT)) lines.push(`  ${step}`);
    if (record.more > 0) lines.push(`  ${fill("r_more", { n: record.more })}`);
  }
  return lines;
}

export const reportText = (record, description = "") => reportLines(record, description).join("\n");

// ---------- The browser, as far as crashes go (CR9 to CR11, CQ) ----------
// The state: whether the program runs, and in which way it was started; the
// tabs, each with its kind of window and the crash it asks about; the crash
// records held in memory; the one record that may be in the profile; the
// open crash report pages; and everything that was sent, which the examples
// watch. `owed` is the step of the first-run screen that the profile still
// owes: the whole screen, or its step 1 again. It stands for what the
// browser finds at a start: a profile with no record of the first-run
// screen owes the whole screen, and one whose record is older than a
// change that matters owes step 1 again (rules FR1 and FR11 of the
// first-run screen). So it outlives the program, and ends when the step
// is finished: `finishStep`. A profile for which an installer asked both
// steps owes nothing (its rule FR4), and the model has no installer.
// `asked` and `next` are the model's own book-keeping, so that the
// examples can see that one crash is asked about once: the browser keeps
// neither (CR11), and both start anew whenever the program ends.

export function newBrowser(build = { line: true, publicForm: true }, tabs = { a: "ordinary" }) {
  return { build, running: true, mode: "use", owed: null, tabs: Object.fromEntries(Object.entries(tabs).map(([id, kind]) => [id, { kind, asks: null }])), memory: {}, profile: null, pages: {}, sent: [], next: 1, asked: [] };
}

const copy = (state) => structuredClone(state);
const tabOf = (state, id) => (Object.hasOwn(state.tabs, id) ? state.tabs[id] : null);
const pageOf = (state, id) => (Object.hasOwn(state.pages, id) ? state.pages[id] : null);
const mustRun = (state, what) => {
  if (!state.running) throw new Error(`${what}: the browser does not run`);
};

// The program ends, in whatever way: everything in memory goes, and so does
// every private window.
const ended = (next) => {
  next.running = false;
  next.memory = {};
  next.pages = {};
  next.asked = [];
  next.next = 1;
  next.tabs = Object.fromEntries(Object.entries(next.tabs).filter(([, tab]) => tab.kind !== "private").map(([id, tab]) => [id, { ...tab, asks: null }]));
};

// A crash of the part that shows a page: `tabs` are the tabs whose page it
// was showing. A crash of the browser itself ends the program.
export function crash(state, known) {
  mustRun(state, "a crash");
  const next = copy(state);
  const tabs = (known.tabs ?? []).filter((id) => tabOf(next, id));
  const record = makeRecord({ ...known, during: next.mode, windows: tabs.map((id) => next.tabs[id].kind) }, next.build);
  if (known.part === "browser") {
    if (record) next.profile = record; // CR9: one file, and a newer one takes the older one's place
    ended(next);
    return next;
  }
  if (!record) return next;
  const id = `crash-${next.next++}`;
  next.memory[id] = record;
  for (const tab of tabs) {
    const before = next.tabs[tab].asks;
    next.tabs[tab].asks = id; // CQ6: the newer crash takes the older one's place in a tab
    if (before && !Object.values(next.tabs).some((other) => other.asks === before)) delete next.memory[before];
  }
  next.asked.push(id);
  return next;
}

// CR9, CQ1: the file in the profile is read, its crash line is shown, and
// the file is deleted. The model has no windows and no tab in front: it
// takes the first ordinary tab. A build whose reports have nowhere to go
// deletes the file unread (CV2).
const readFile = (next) => {
  if (!Object.values(next.tabs).some((tab) => tab.kind === "ordinary")) next.tabs.start = { kind: "ordinary", asks: null };
  if (!next.profile) return;
  const record = next.profile;
  next.profile = null;
  if (!canAsk(next.build)) return;
  const id = `crash-${next.next++}`;
  next.memory[id] = record;
  next.tabs[Object.keys(next.tabs).find((tab) => next.tabs[tab].kind === "ordinary")].asks = id;
  next.asked.push(id);
};

// The two starts that show a step of the first-run screen.
export const STEPS = ["first-run", "step-one-again"];

// A start. `during` says in which way: "use" by a person, or one of the
// ways of CR10. Only a start that is use by a person reads the file; any
// other leaves it where it is and shows no crash line.
// While the profile owes a step of the first-run screen, no start is use by
// a person: the person quit at the step, or the program ended there, and
// "The next start shows the step again" (rules FR5, FN10 and FR11 of the
// first-run screen). So a start that would be use by a person is that step
// again, and a start at the other of the two steps is none that can
// happen. The self-check and the headless program show no screen, so they
// finish no step (its rule FR10): they leave what is owed as it is.
export function start(state, how = null) {
  const during = how?.during ?? "use";
  if (state.running) throw new Error("a start: the browser runs already");
  if (during !== "use" && !NO_RECORD.includes(during)) throw new Error(`no such start: ${during}`);
  if (state.owed && STEPS.includes(during) && during !== state.owed) throw new Error(`a start: the profile owes ${state.owed}, not ${during}`);
  return started(state, during === "use" && state.owed ? state.owed : during);
}

function started(state, during) {
  const next = copy(state);
  next.running = true;
  if (STEPS.includes(during)) next.owed = during;
  next.mode = during;
  if (during === "use") readFile(next);
  return next;
}

// The first-run screen, or its step 1 shown again, is finished: from here on
// the start is use by a person, and the file is read (CR10). The profile
// owes no step any more.
export function finishStep(state) {
  mustRun(state, "finishing the step");
  if (state.mode !== "first-run" && state.mode !== "step-one-again") throw new Error("no step of the first-run screen is shown");
  const next = copy(state);
  next.owed = null;
  next.mode = "use";
  readFile(next);
  return next;
}

const dropCrash = (next, id) => {
  delete next.memory[id];
  for (const tab of Object.values(next.tabs)) if (tab.asks === id) tab.asks = null;
};

// CQ4, CQ6: an answer to the crash line, in one tab, answers for the crash.
export function answer(state, tab, what) {
  mustRun(state, "an answer");
  if (what !== "see" && what !== "no") throw new Error(`no such answer: ${what}`);
  const next = copy(state);
  const id = tabOf(next, tab)?.asks;
  if (!id) return next;
  const record = next.memory[id];
  dropCrash(next, id);
  if (what === "see") next.pages[`page-${next.next++}`] = { record, description: "", copied: false, from: tab };
  return next;
}

// CQ7: the crash line stays when its tab is reloaded or sent elsewhere.
export function reload(state) {
  mustRun(state, "\"Try again\"");
  return copy(state);
}

export function closeTab(state, tab) {
  mustRun(state, "closing a tab");
  const next = copy(state);
  const id = tabOf(next, tab)?.asks;
  if (tabOf(next, tab)) delete next.tabs[tab];
  if (id && !Object.values(next.tabs).some((other) => other.asks === id)) dropCrash(next, id);
  return next;
}

// CP6: closing the page ends that one report, and no other.
export function closePage(state, page) {
  mustRun(state, "closing a page");
  const next = copy(state);
  if (pageOf(next, page)) delete next.pages[page];
  return next;
}

// CR9: closing the browser ends every record that is held in memory. The
// file in the profile is not touched.
export function closeBrowser(state) {
  mustRun(state, "closing the browser");
  const next = copy(state);
  ended(next);
  return next;
}

export const lineIn = (state, tab) => {
  const id = tabOf(state, tab)?.asks;
  if (!id) return null;
  const record = state.memory[id];
  return { sentence: `${text(record.part === "page" ? "ask_page" : "ask_browser")} ${text("ask_look")}`, buttons: ["ask_see", "ask_no"] };
};

// ---------- What each act sends (CW1 to CW3) ----------

// The acts of the crash report page. Each gives the new state; what was sent
// is added to `sent`.
export function act(state, page, what, { value = "" } = {}) {
  mustRun(state, "an act of the page");
  const next = copy(state);
  const open = pageOf(next, page);
  if (!open) throw new Error(`no such page: ${page}`);
  switch (what) {
    case "describe":
      open.copied = open.copied && tidy(value) === tidy(open.description); // once the report's text has changed, "Copied" is no longer said of it
      open.description = value;
      return next;
    case "copy":
      next.clipboard = reportText(open.record, open.description);
      open.copied = true;
      return next;
    case "form":
      next.sent.push({ method: "GET", address: FORM_ADDRESS, fields: [], body: "" });
      return next;
    case "private":
      next.sent.push({ method: "GET", address: PRIVATE_FORM_ADDRESS, fields: [], body: "" });
      return next;
    default:
      throw new Error(`no such act: ${what}`);
  }
}

// The table of section 8.2: every act, and whether it causes a request.
export const ACTS = [
  { id: "crash", act: "A part of the browser stops", sends: null, note: "The crash record is made and kept as section 4 says" },
  { id: "line", act: "The crash line is shown", sends: null },
  { id: "no", act: "Press \"No\"", sends: null, note: "The crash record is dropped" },
  { id: "see", act: "Press \"See the report\"", sends: null, note: "The crash report page opens in a new tab" },
  { id: "describe", act: "Write what you were doing", sends: null },
  { id: "select", act: "Select text of the report", sends: null },
  { id: "copy", act: "Press \"Copy the report\"", sends: null, note: "The report's text is put on the clipboard of this computer" },
  { id: "form", act: "Press \"Open the public form\"", sends: { to: FORM_HOST, address: FORM_ADDRESS, holds: "nothing" } },
  { id: "private", act: "Press \"Open the private form\"", sends: { to: FORM_HOST, address: PRIVATE_FORM_ADDRESS, holds: "nothing" } },
  { id: "close", act: "Close the crash report page", sends: null, note: "Nothing of the crash is kept" },
  { id: "start", act: "Start the browser after it stopped by itself", sends: null, note: "At a start that is use by a person the crash line is shown, if a crash record was kept; any other start shows none and leaves the file" },
  { id: "check", act: "The next check for updates or for the blocker's lists", sends: "as ever", note: "The same requests as before the crash: a crash changes no byte of them and sets off none" },
];

// ---------- A release (CV1, CV2, CT8) ----------
// What a build is said to have. A thing that is asked for counts only when
// it is plainly so: `true`, or the one value written here.

export const SYSTEM_TRIED = "tried, and holds";

export function releaseProblems(build) {
  const problems = [];
  if (build.line) {
    if (build.publicForm !== true) problems.push("the crash line is shown, and a report has nowhere to go (CV2)");
    if (build.privateForm !== true) problems.push("the page names a private form, and there is none (CV1)");
    if (build.deleterNamed !== true) problems.push("the page says that the makers delete a post, and nobody is named who does (CW5)");
    if (build.engineWordsOnPage !== false) problems.push("the page for a stopped tab shows the engine's words, or it was not looked at (CR3)");
    if (build.cleaningTested !== true) problems.push("tests CT1 and CT2 have not passed (CV1)");
    if (build.privateWindows !== false && build.privateTested !== true) problems.push("the build has private windows, and test CT3 has not passed (CR8)");
    if (build.systemImage !== SYSTEM_TRIED) problems.push("it has not been tried on each system that the system keeps no image of memory (CR12)");
  }
  if (build.setting) problems.push("a setting for crash reports (CQ2)");
  if (build.remembersAnswer) problems.push("an answer is remembered (CQ5)");
  if (build.sendButton) problems.push("a button that sends: that is a change to the document first (CH1)");
  return problems;
}

// ---------- Drawings ----------

const WIDTH = 78;

function wrap(sentence, width) {
  const lines = [];
  let line = "";
  const words = sentence.split(" ").flatMap((word) => word.match(new RegExp(`.{1,${width}}`, "g")) ?? [""]);
  for (const word of words) {
    if (line && (line + " " + word).length > width) {
      lines.push(line);
      line = word;
    } else {
      line = line ? line + " " + word : word;
    }
  }
  if (line) lines.push(line);
  return lines;
}

const frame = (rows) => {
  const edge = `+${"-".repeat(WIDTH)}+`;
  return [edge, ...rows.map((row) => `| ${row.padEnd(WIDTH - 2)} |`), edge].join("\n");
};

const button = (id) => `[ ${text(id)} ]`;
const setIn = (sentence) => wrap(sentence, WIDTH - 4).map((row) => `  ${row}`);

// CQ3: the crash line. Its sentence wraps and is never cut, and its two
// buttons stand at the end of its first row.
export function drawLine(line) {
  const controls = line.buttons.map((id) => button(id)).join(" ");
  const room = WIDTH - 4 - controls.length;
  const [first, ...rest] = wrap(line.sentence, room);
  return frame([`${first.padEnd(room)}  ${controls}`, ...rest]);
}

// What the crash report page shows, as a list of items. The drawing, the
// stops of Tab and the checks of the table for a screen reader are all made
// from it.
export function pageItems(state, page) {
  const open = pageOf(state, page);
  if (!open) return [{ heading: "page_none" }, { text: "page_none_how" }];
  const items = [{ heading: "page_title" }, { text: "page_intro" }, { text: "page_holds" }, { gap: true }];
  items.push({ field: "page_describe", value: tidy(open.description) }, { text: "rep_describe_note", setIn: true }, { gap: true });
  items.push({ report: "rep_text", lines: reportLines(open.record, open.description) }, { text: "rep_text_note", setIn: true });
  items.push({ button: "rep_copy" });
  if (open.copied) items.push({ status: "rep_copied", setIn: true });
  items.push({ text: "rep_form_note", values: { form_host: FORM_HOST }, setIn: true }, { text: "page_delete", setIn: true }, { button: "rep_form" });
  items.push({ text: "page_security", values: { form_host: FORM_HOST }, setIn: true }, { button: "rep_private" });
  return items;
}

export function drawPage(state, page) {
  const rows = [];
  for (const item of pageItems(state, page)) {
    if (item.gap) rows.push("");
    else if (item.heading) rows.push(text(item.heading), "");
    else if (item.text || item.status) {
      const words = fill(item.text ?? item.status, item.values ?? {});
      rows.push(...(item.setIn ? setIn(words) : wrap(words, WIDTH - 2)));
    } else if (item.field) rows.push(text(item.field), ...(wrap(item.value, WIDTH - 8).length ? wrap(item.value, WIDTH - 8) : [""]).map((row) => `  [ ${row.padEnd(WIDTH - 8)} ]`));
    else if (item.report) {
      rows.push(text(item.report));
      for (const line of item.lines) rows.push(...wrap(line.trimStart(), WIDTH - 6 - (line.length - line.trimStart().length)).map((row) => `  : ${" ".repeat(line.length - line.trimStart().length)}${row}`));
    } else if (item.button) rows.push(button(item.button));
  }
  return frame(rows);
}

// ---------- Keyboard (CK) ----------

// Where Tab stops on a screen, in order. A stop is the name of a string.
export function stops(screen, state = null, page = null) {
  if (screen === "line") return ["ask_see", "ask_no"];
  if (screen !== "page") throw new Error(`no such screen: ${screen}`);
  return pageItems(state, page).flatMap((item) => (item.field ? [item.field] : item.report ? [item.report] : item.button ? [item.button] : []));
}

// Where focus is after a button was pressed (CK6).
export const AFTER = {
  ask_see: "the new tab: its first stop",
  ask_no: "the page of the tab",
  rep_copy: "rep_copy",
  rep_form: "rep_form",
  rep_private: "rep_private",
};

// A run of keys. On the crash line, focus starts outside it, in the page of
// the tab (CK2): F6 goes to its first button and, from either button, back.
// Only a press on a button of the line answers; Escape puts focus back in
// the page and leaves the line (CK3). On the crash report page focus
// starts on the first stop, or on the page itself where there is none.
// Enter and Space press a button and do nothing in a field (CK4). `focus` is
// where focus is at the end: a stop, a place named in AFTER, or null for the
// page of the tab or the page itself.
export function press(screen, keys, state = null, page = null) {
  const order = stops(screen, state, page);
  let at = screen === "line" || order.length === 0 ? -1 : 0;
  let pressed = null;
  for (const key of keys) {
    if (pressed) throw new Error("a key after a button was pressed");
    if (key === "F6") {
      if (screen !== "line") throw new Error("F6 is worked for the crash line only");
      at = at === -1 ? 0 : -1;
    } else if (key === "Tab" || key === "Shift+Tab") {
      if (at === -1) continue; // in the page of the tab, or on a page with no stop: the model does not follow it
      at = (at + (key === "Tab" ? 1 : order.length - 1)) % order.length;
    } else if (key === "Enter" || key === "Space") {
      if (at === -1) continue; // CQ4: a key in the page answers nothing
      const kind = ALL.find(([name]) => name === order[at])[3];
      if (kind === "button") pressed = order[at];
    } else if (key === "Escape") {
      if (screen === "line") at = -1; // CK3: Escape leaves the line, and answers nothing
    } else throw new Error(`no such key: ${key}`);
  }
  if (pressed) return { focus: AFTER[pressed] === "the page of the tab" ? null : AFTER[pressed], pressed };
  return { focus: at === -1 ? null : order[at], pressed };
}

// ---------- What a screen reader is given (CA) ----------
// Each row: the thing, its type, its name, and the strings that are its
// description or that are said.

export const SPOKEN = [
  { thing: "The crash line, when it appears", type: "Status", name: null, says: ["ask_page", "ask_look"], or: ["ask_browser", "ask_look"], note: "(the words of the line, whichever line it is; said once, and focus does not move)" },
  { thing: "\"See the report\"", type: "Button", name: "ask_see", says: ["ask_page", "ask_look"], or: ["ask_browser", "ask_look"], note: "(the words of its line, whichever line it is)" },
  { thing: "\"No\"", type: "Button", name: "ask_no_name", says: ["ask_page", "ask_look"], or: ["ask_browser", "ask_look"], also: ["ask_no"], note: "(the same words; its name is longer than its word)" },
  { thing: "The crash report page", type: "Document", name: "page_title", says: ["page_intro", "page_holds"] },
  { thing: "The text field", type: "TextInput", name: "page_describe", says: ["rep_describe_note"] },
  { thing: "The report's text", type: "MultilineTextInput", name: "rep_text", says: ["rep_text_note"], note: "(read-only; its value is the report, and it changes without being said)" },
  { thing: "\"Copy the report\"", type: "Button", name: "rep_copy", says: [] },
  { thing: "After it is pressed", type: "Status", name: null, says: ["rep_copied"] },
  { thing: "\"Open the public form\"", type: "Button", name: "rep_form", says: ["rep_form_note", "page_delete"] },
  { thing: "\"Open the private form\"", type: "Button", name: "rep_private", says: ["page_security"] },
  { thing: "The page, opened by its address", type: "Document", name: "page_none", says: ["page_none_how"] },
];
