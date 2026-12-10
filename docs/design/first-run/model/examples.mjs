// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Works the examples of ../../first-run.md through model.mjs and prints them
// as the drawings and tables of that document. Run it as README.md says, and
// compare with expected.txt.

import {
  CONTROL_NAME,
  LEGAL,
  MODES,
  MODE_NAME,
  SAME,
  SETTINGS,
  STRINGS,
  STRING_USE,
  atClose,
  begin,
  changed,
  controls,
  effective,
  firstStart,
  press,
  run,
  switchMode,
} from "./model.mjs";

const row = (cells) => `| ${cells.join(" | ")} |`;
const code = (text) => `\`${text}\``;
const section = (name) => console.log(`\n== ${name} ==`);
const problems = [];
const check = (ok, what) => {
  if (!ok) problems.push(what);
};

// ---------- Drawings ----------

const WIDTH = 74;

function wrap(text, width) {
  const lines = [];
  let line = "";
  for (const word of text.split(" ")) {
    if (line && (line + " " + word).length > width) {
      lines.push(line);
      line = word;
    } else {
      line = line ? `${line} ${word}` : word;
    }
  }
  if (line) lines.push(line);
  return lines;
}

const pad = (text) => `| ${text.padEnd(WIDTH)} |`;
const edge = `+${"-".repeat(WIDTH + 2)}+`;
const para = (text, indent = 0) => wrap(text, WIDTH - indent).map((line) => pad(" ".repeat(indent) + line));
const ends = (left, right) => pad(left + " ".repeat(WIDTH - left.length - right.length) + right);
const button = (id) => `[ ${STRINGS[id]} ]`;
const step = (n) => STRINGS.step.replace("{n}", n).replace("{total}", 2);
const box = (lines) => [edge, ...lines.flat(), edge].join("\n");

section("Section 5.1: step 1");
console.log(
  box([
    ends(STRINGS.s1_heading, step(1)),
    pad(""),
    pad(STRINGS.s1_privacy_heading),
    para(STRINGS.s1_privacy_short, 2),
    pad(`  ${button("s1_read_privacy")}`),
    pad(""),
    pad(STRINGS.s1_terms_heading),
    para(STRINGS.s1_terms_short, 2),
    pad(`  ${button("s1_read_terms")}`),
    pad(""),
    para(STRINGS.s1_accept_meaning),
    pad(""),
    para(STRINGS.quit_note),
    pad(""),
    ends(button("quit"), button("accept")),
  ]),
);

section("Section 5.3: a full text");
console.log(
  box([
    pad(STRINGS.full_terms_heading),
    pad(STRINGS.full_version.replace("{id}", "terms-0000")),
    pad(""),
    para(STRINGS.full_terms_text, 2),
    pad("  ."),
    pad("  .                                              (the text scrolls here)"),
    pad("  ."),
    pad(""),
    para(STRINGS.full_address.replace("{address}", "https://example.org/terms/terms-0000")),
    pad(""),
    ends(button("back"), button("copy_address")),
  ]),
);

section("Section 6.1: step 2");
console.log(
  box([
    ends(STRINGS.s2_heading, step(2)),
    para(STRINGS.s2_intro),
    pad(""),
    pad(`( ) ${STRINGS.mode_uf}`),
    para(`${STRINGS.uf_1} ${STRINGS.uf_2} ${STRINGS.uf_3}`, 4),
    pad(""),
    pad(`( ) ${STRINGS.mode_pf}`),
    para(`${STRINGS.pf_1} ${STRINGS.pf_2} ${STRINGS.pf_3}`, 4),
    para(STRINGS.pf_warning, 4),
    pad(""),
    pad(button("compare")),
    pad(""),
    para(STRINGS.quit_note),
    pad(""),
    ends(`${button("quit")}  ${button("back")}`, button("start")),
  ]),
);

section("Section 6.4: the comparison");
console.log(row([STRINGS.cmp_col_what, STRINGS.mode_uf, STRINGS.mode_pf]));
console.log(row(["---", "---", "---"]));
console.log(row([STRINGS.cmp_embedded, STRINGS.cmp_embedded_uf, STRINGS.cmp_embedded_pf]));
console.log(row([STRINGS.cmp_close, STRINGS.cmp_close_uf, STRINGS.cmp_close_pf]));
console.log(row([STRINGS.cmp_http, STRINGS.cmp_http_uf, STRINGS.cmp_http_pf]));
console.log(row([STRINGS.cmp_blocking, STRINGS.cmp_blocking_both, STRINGS.cmp_blocking_both]));
console.log(row([STRINGS.cmp_makers, STRINGS.cmp_makers_both, STRINGS.cmp_makers_both]));

// ---------- Section 3.3: when the screen is shown ----------

const shipped = { terms_id: "terms-0001", privacy_id: "privacy-0001" };
const answered = { account: "ana", mode: "privacy-first", ...shipped };
const done = { done: true, mode: "user-friendly", ...shipped, accepted_on: "2026-12-10", asked_by: "browser" };
const starts = [
  ["A zip, or a Linux package: there is no installer", {}],
  ["The Windows installer, run with its screens; the same account starts the browser", { handover: answered }],
  ["The Windows installer, run without its screens (a silent install)", {}],
  ["The installer asked Ana; Ben, who has another account on the computer, starts the browser", { account: "ben", handover: answered }],
  ["The installer asked, and the browser was replaced by a newer one, with newer texts, before its first start", { handover: { ...answered, terms_id: "terms-0000" } }],
  ["The installer's hand-over holds the texts and no mode", { handover: { account: "ana", ...shipped } }],
  ["The installer's hand-over cannot be read", { handover: { account: "ana" } }],
  ["The person quit at step 1 last time", {}, "Quitting wrote nothing (FR5)"],
  ["The person pressed \"Accept and continue\" last time and quit at step 2", {}, "Quitting wrote nothing, the acceptance included (FR5)"],
  ["The screen was finished on an earlier start", { record: done }],
  ["The person deleted the profile folder", {}, "The record went with the folder (FR1)"],
  ["The window's self-check (`--check`), in its throwaway profile", { selfCheck: true }],
];
const stepName = { terms: "step 1", mode: "step 2" };

section("Section 3.3: when the screen is shown");
console.log(row(["#", "The start", "The screen shows", "Then the welcome page", "Why"]));
console.log(row(["---", "---", "---", "---", "---"]));
starts.forEach(([what, given, why], index) => {
  const result = firstStart({ shipped, ...given });
  const shows = result.steps.length === 0 ? "nothing" : result.steps.map((s) => stepName[s]).join(" and ");
  console.log(row([index + 1, what, shows, result.welcome ? "yes" : "no", why ?? result.why]));
});
check(firstStart({ shipped, handover: answered }).steps.length === 0, "a full hand-over still shows a step");
check(firstStart({ shipped }).steps.join() === "terms,mode", "no hand-over does not show both steps");

// ---------- Section 7: what each mode sets ----------

section("Section 7.1: what each mode sets");
console.log(row(["Setting", "What it decides", MODE_NAME[MODES[0]], MODE_NAME[MODES[1]], `Leaves the computer in ${MODE_NAME[MODES[0]]}`, `Leaves the computer in ${MODE_NAME[MODES[1]]}`]));
console.log(row(["---", "---", "---", "---", "---", "---"]));
for (const s of SETTINGS) {
  const cell = (mode) => `**${s.values[mode]}**: ${s.means[mode]}`;
  console.log(row([code(s.key) + (s.reserved ? " (reserved, FP6)" : ""), s.what, cell(MODES[0]), cell(MODES[1]), s.leaves[MODES[0]], s.leaves[MODES[1]]]));
}

section("Section 7.2: the same in both modes");
console.log(row(["Setting", "In both modes", "What leaves the computer", "Specified in"]));
console.log(row(["---", "---", "---", "---"]));
for (const line of SAME) console.log(row(line));

section("Section 6.3: each sentence and its setting");
console.log(row(["Setting", `Sentence of ${MODE_NAME[MODES[0]]}`, `Sentence of ${MODE_NAME[MODES[1]]}`]));
console.log(row(["---", "---", "---"]));
const usedSentences = [];
for (const s of SETTINGS) {
  const cell = (mode) => (s.sentence[mode] ? STRINGS[s.sentence[mode]] : "none, until there is a protection to describe (FP6)");
  console.log(row([code(s.key), cell(MODES[0]), cell(MODES[1])]));
  for (const mode of MODES) if (s.sentence[mode]) usedSentences.push(s.sentence[mode]);
  check(s.reserved || MODES.every((mode) => s.sentence[mode]), `${s.key} has no sentence in a description`);
}
check(usedSentences.sort().join() === ["pf_1", "pf_2", "pf_3", "uf_1", "uf_2", "uf_3"].join(), "a sentence of a description states no setting, or two");

// ---------- Section 8: switching and closing ----------

const ownOff = { "site_data.clear_on_close": "off" };
const ownHttps = { "connections.https_only": "on" };
const switches = [
  ["User-friendly, nothing changed by hand", { mode: "user-friendly" }, "privacy-first"],
  ["Privacy first, nothing changed by hand", { mode: "privacy-first" }, "user-friendly"],
  ["Privacy first, with deleting at close turned off by hand", { mode: "privacy-first", own: ownOff }, "user-friendly"],
  ["User-friendly, with `connections.https_only` turned on by hand", { mode: "user-friendly", own: ownHttps }, "privacy-first"],
  ["User-friendly, with `connections.https_only` turned on by hand and put back since", { mode: "user-friendly", own: { "connections.https_only": "off" } }, "privacy-first"],
];

section("Section 8.3: switching, worked");
console.log(row(["#", "Before", "Switched to", "Asks first", "Deleted at the switch", "Pages reloaded", "Settings afterwards", "At the next close"]));
console.log(row(["---", "---", "---", "---", "---", "---", "---", "---"]));
switches.forEach(([what, before, to], index) => {
  const result = switchMode(before, to);
  const values = SETTINGS.filter((s) => !s.reserved).map((s) => `${code(s.key)} ${result.values[s.key]}`).join(", ");
  const close = result.values["site_data.clear_on_close"] === "on" ? "Cookies and site data of every site not on the list to keep are deleted" : "Nothing is deleted";
  console.log(row([index + 1, what, MODE_NAME[to], result.asks ? `yes: ${result.reasons.join(", and ")}` : "no", result.deletedNow, result.reloaded, values, close]));
  check(changed(result.after.mode, result.after.own).length === 0, "a switch left a setting away from the mode's value");
});

const data = [
  { site: "example.org", what: "a sign-in" },
  { site: "example.net", what: "a basket" },
  { site: "tracker.example", inside: "example.org", what: "an identifier, set while shown inside example.org" },
];
const closes = [
  ["User-friendly", { mode: "user-friendly" }],
  ["Privacy first, nothing on the list of sites to keep", { mode: "privacy-first" }],
  ["Privacy first, `example.org` on the list", { mode: "privacy-first", keep: ["example.org"] }],
  ["Privacy first, with deleting at close turned off by hand", { mode: "privacy-first", own: ownOff }],
  ["User-friendly, switched to Privacy first an hour ago, `example.net` on the list", { mode: "privacy-first", keep: ["example.net"] }],
];

section("Section 8.4: closing, worked");
console.log(row(["#", "The browser is in", ...data.map((d) => `${code(d.site)}: ${d.what}`)]));
console.log(row(["---", "---", ...data.map(() => "---")]));
closes.forEach(([what, settings], index) => {
  const result = atClose(settings, data);
  console.log(row([index + 1, what, ...result.map((r) => (r.deleted ? "deleted" : "kept"))]));
});
check(atClose({ mode: "privacy-first", keep: ["example.org"] }, data)[2].deleted, "the list kept an embedded site's data");

// ---------- Section 10: keyboard ----------

const fresh = (extra = {}) => begin({ shipped, today: "2026-12-10", ...extra });
const VIEW_NAME = { step1: "Step 1", privacy: "The full privacy notice", terms: "The full terms", step2: "Step 2", compare: "The comparison" };
const views = [
  ["step1", fresh()],
  ["privacy", run(fresh(), ["Tab", "Enter"])],
  ["terms", run(fresh(), ["Tab", "Tab", "Enter"])],
  ["step2", run(fresh(), ["Tab", "Tab", "Tab", "Tab", "Enter"])],
  ["compare", run(fresh(), ["Tab", "Tab", "Tab", "Tab", "Enter", "Tab", "Tab", "Enter"])],
];

section("Section 10.2: focus order");
console.log(row(["View", "Focus when it opens", "Tab goes to, in this order", "Then", "Escape"]));
console.log(row(["---", "---", "---", "---", "---"]));
for (const [view, state] of views) {
  check(state.view === view, `the keys did not reach ${view}`);
  const order = [];
  let s = state;
  for (let i = 0; i < controls(state).length; i += 1) {
    s = press(s, "Tab");
    order.push(CONTROL_NAME[s.focus]);
  }
  const again = press(s, "Tab");
  check(again.focus === controls(state)[0], `Tab does not come round in ${view}`);
  check(order.join() === controls(state).map((c) => CONTROL_NAME[c]).join(), `Tab order is not the order on screen in ${view}`);
  let back = state;
  const reverse = [];
  for (let i = 0; i < controls(state).length; i += 1) {
    back = press(back, "Shift+Tab");
    reverse.push(CONTROL_NAME[back.focus]);
  }
  check(reverse.reverse().join() === order.join(), `Shift+Tab is not Tab backwards in ${view}`);
  const escaped = press(state, "Escape");
  const escape = escaped.view === state.view ? "does nothing" : `back to ${VIEW_NAME[escaped.view].toLowerCase()}, with focus on ${CONTROL_NAME[escaped.focus]}`;
  console.log(row([VIEW_NAME[view], CONTROL_NAME[state.focus], order.join(", "), `${order[0]} again`, escape]));
}

const toStep2 = ["Tab", "Tab", "Tab", "Tab", "Enter"];
const runs = [
  ["Presses Enter as soon as the screen opens", ["Enter"], {}, "step1"],
  ["Presses Escape at step 1", ["Escape"], {}, "step1"],
  ["Quits at step 1", ["Tab", "Tab", "Tab", "Enter"], {}, "quit"],
  ["Closes the window at step 1", ["Close"], {}, "quit"],
  ["Reads the full terms, comes back with Escape, quits", ["Tab", "Tab", "Enter", "Tab", "Escape", "Tab", "Enter"], {}, "quit"],
  ["Accepts, then quits at step 2", [...toStep2, "Tab", "Tab", "Tab", "Enter"], {}, "quit"],
  ["Accepts, chooses Privacy first, then closes the window", [...toStep2, "Tab", "Down", "Close"], {}, "quit"],
  ["Accepts, and presses \"Start browsing\" with nothing chosen", [...toStep2, "Shift+Tab", "Enter"], {}, "step2"],
  ["Accepts, chooses User-friendly with Space, starts", [...toStep2, "Tab", "Space", "Tab", "Tab", "Tab", "Tab", "Enter"], {}, "done"],
  ["Accepts, chooses Privacy first with the Down key, starts", [...toStep2, "Tab", "Down", "Shift+Tab", "Enter"], {}, "done"],
  ["Accepts, chooses Privacy first, goes back to step 1, accepts again, starts", [...toStep2, "Tab", "Down", "Tab", "Tab", "Tab", "Enter", ...toStep2, "Shift+Tab", "Enter"], {}, "done"],
  ["Was started with an address, and finishes", [...toStep2, "Tab", "Space", "Shift+Tab", "Enter"], { address: "https://example.org/guide/start" }, "done"],
  ["Was started with an address, and quits", ["Tab", "Tab", "Tab", "Enter"], { address: "https://example.org/guide/start" }, "quit"],
  ["The installer asked for the mode only; accepts", ["Tab", "Tab", "Tab", "Tab", "Enter"], { steps: ["terms"], mode: "privacy-first" }, "done"],
];
const END = { quit: "The program has ended", done: "The browser's window is open", step1: "Still on step 1", step2: "Still on step 2" };

section("Section 10.3: the screen from the keyboard, worked");
console.log(row(["#", "The person", "Keys", "Ends", "Written to the profile", "Sent", "Opened"]));
console.log(row(["---", "---", "---", "---", "---", "---", "---"]));
runs.forEach(([what, keys, extra, expected], index) => {
  const state = run(fresh(extra), keys);
  check(state.view === expected, `run ${index + 1} ended on ${state.view}, not on ${expected}`);
  const written = state.record ? `the record: mode ${state.record.mode}, texts ${state.record.terms_id} and ${state.record.privacy_id}, ${state.record.accepted_on}` : "nothing";
  const opened = state.opened ? state.opened.map((o) => (o.startsWith("http") ? code(o) : o)).join(", then ") : "nothing";
  let end = END[state.view] ?? state.view;
  if (state.message) end += `; the message "${state.message}"; focus on ${CONTROL_NAME[state.focus]}`;
  console.log(row([index + 1, what, keys.join(", "), end, written, state.sent.length === 0 ? "nothing" : state.sent.join(", "), opened]));
  check(state.sent.length === 0, `run ${index + 1} sent something`);
  check(state.view === "done" || state.record === null, `run ${index + 1} wrote before the end`);
  check(state.view !== "done" || MODES.includes(state.record.mode), `run ${index + 1} ended without a mode`);
  check(state.view !== "quit" || state.held === null, `run ${index + 1} kept the address after quitting`);
});

// ---------- Section 12: every word ----------

section("Section 12: every word of the screen");
console.log(row(["Name", "Text", "Where"]));
console.log(row(["---", "---", "---"]));
for (const [key, text] of Object.entries(STRINGS)) console.log(row([code(key), text, STRING_USE[key]]));

// ---------- Check ----------

const all = Object.values(STRINGS).join("\n");
check(Object.keys(STRINGS).join() === Object.keys(STRING_USE).join(), "a string has no place, or a place no string");
check(!/donat/i.test(all), "a string mentions donations");
check(!/preck|sisu|mettle|servo/i.test(all), "a string holds a name");
for (const [key, text] of Object.entries(STRINGS)) {
  check(LEGAL.includes(key) === text.includes("PLACEHOLDER"), `${key}: legal wording and the placeholder mark do not agree`);
}
const words = (keys) => keys.map((k) => STRINGS[k]).join(" ").split(/\s+/).length;
const longest = Math.max(...["uf_1", "uf_2", "uf_3", "pf_1", "pf_2", "pf_3", "pf_warning", "quit_note", "no_choice"].map((k) => STRINGS[k].split(/\s+/).length));
check(longest <= 25, "a sentence of a description is longer than 25 words");

section("Check");
console.log(
  `${Object.keys(STRINGS).length} strings, ${LEGAL.length} of them placeholders; ` +
    `${MODE_NAME[MODES[0]]}: ${words(["uf_1", "uf_2", "uf_3"])} words, ${MODE_NAME[MODES[1]]}: ${words(["pf_1", "pf_2", "pf_3", "pf_warning"])} words, longest sentence ${longest} words; ` +
    `${SETTINGS.length} settings set by a mode, for ${SETTINGS.filter((s) => !s.built).length} of which the engine cannot carry out both values today; ` +
    `${starts.length} starts, ${runs.length} runs, ${switches.length} switches, ${closes.length} closes; ` +
    `effective values with nothing changed: ${MODES.map((m) => Object.values(effective(m)).join("/")).join(" and ")}`,
);
console.log(problems.length === 0 ? "model checks: all passed" : `MODEL PROBLEMS: ${problems.join("; ")}`);
if (problems.length > 0) process.exitCode = 1;
