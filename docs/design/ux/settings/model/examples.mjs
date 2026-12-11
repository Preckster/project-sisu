// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Prints the drawings and the tables of ../../settings.md, and checks the model.
// Run it with: node examples.mjs

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as M from "./model.mjs";

const { STRINGS, STRING_USE, ITEMS, CATEGORIES, CATEGORY_NAME, MODES, MODE_NAME, ADDRESS_FIELD, ENGINE } = M;
const here = dirname(fileURLToPath(import.meta.url));
const problems = [];
const counts = {};
const count = (what, n = 1) => (counts[what] = (counts[what] ?? 0) + n);
const straight = (words) => words.replace(/[“”]/g, '"');
const out = [];
const print = (line = "") => out.push(straight(line));
const section = (name) => print(`== ${name} ==`);
const cell = (words) => String(words).replace(/\|/g, "\\|");
function table(head, rows) {
  print(`| ${head.join(" | ")} |`);
  print(`| ${head.map(() => "---").join(" | ")} |`);
  for (const row of rows) print(`| ${row.map(cell).join(" | ")} |`);
}
const code = (name) => `\`${name}\``;
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// Made-up facts for the drawings.
const FACTS = {
  folder: "C:\\Users\\ana\\Downloads",
  version: "1.4.2",
  lines: {
    "default browser": [STRINGS.default_no, `[ ${STRINGS.default_button} ]`],
    "the version": [M.ownText("about_newest"), M.fill(M.ownText("about_last"), { when: "today, 09:40" })],
    "blocking.update_lists": [M.fill(M.ownText("lists_date"), { date: "2 March 2027" })],
  },
  date: "2 March 2027",
};
// The defaults of the two checks in a release made today, written here a second time (rule UO2 of
// own requests: off until a qualified lawyer's written answer exists), and in three releases that
// such an answer would allow.
const TODAY = { "updates.automatic": "off", "blocking.update_lists": "off" };
const BOTH_ON = { "updates.automatic": "on", "blocking.update_lists": "on" };
const UPDATES_ON = { "updates.automatic": "on", "blocking.update_lists": "off" };
const LISTS_ON = { "updates.automatic": "off", "blocking.update_lists": "on" };
const answers = [
  { host: "meet.example.net", what: "Use your camera", state: "always allowed" },
  { host: "news.example.org", what: "Show notifications", state: "blocked" },
];

// ---------- Section 3.1: the page ----------

section("Section 3.1: the page");
{
  const p = M.profile();
  const right = M.drawView(p, { cat: "general", facts: FACTS });
  const left = [...CATEGORIES.map(([id, name]) => `${id === "general" ? ">" : " "} ${name}`), "", `[ ${STRINGS.reset_button} ]`];
  const head = [`${STRINGS.title}`, `[ ${STRINGS.search_label}${" ".repeat(34)}]`, `[ ${STRINGS.filter_leaves} ]`, ""];
  const rows = Math.max(left.length, right.length);
  const body = [];
  for (let i = 0; i < rows; i += 1) body.push(`${(left[i] ?? "").padEnd(27)}| ${right[i] ?? ""}`);
  for (const line of M.box([...head, ...body], 104)) print(line);
}

// ---------- Section 3.3: the tree ----------

section("Section 3.3: the tree");
for (const [cat, name] of CATEGORIES) {
  print(name);
  let group = null;
  for (const entry of ITEMS.filter((e) => e.cat === cat)) {
    if (entry.group && entry.group !== group) print(`  ${entry.group}`);
    group = entry.group;
    const what = entry.kind === "setting" ? `${entry.control}, ${code(entry.id)}` : entry.kind === "list" ? `list, ${entry.id.includes(".") ? code(entry.id) : entry.id}` : entry.kind;
    const name2 = entry.hidden ? `(Not shown: ${entry.hidden})` : M.fill(entry.name, { engine: ENGINE });
    print(`${entry.group ? "    " : "  "}${name2}  [${what}]`);
    count(entry.hidden ? "things of the tree that no build shows yet" : "things of the tree that are shown");
  }
}
print(STRINGS.reset_button + "  [button, under the list of categories]");

// ---------- Section 4.3: what can leave ----------

section("Section 4.3: what can leave");
table(
  ["Category", "Setting or button", "Kind", "What leaves the computer because of it"],
  M.shownItems()
    .filter(M.canLeave)
    .map((entry) => [CATEGORY_NAME[entry.cat], M.fill(entry.name, { engine: ENGINE }), M.sentByBrowser(entry) ? "The browser sends" : "A site gets or can find out", entry.leaves]),
);
count("things that can make something leave", M.shownItems().filter(M.canLeave).length);

// ---------- Sections 5.1 to 5.7: every setting ----------

const SAYS = {
  "protection.mode": "The two paragraphs of the first-run screen, from the same strings (`uf_1` to `pf_warning`)",
  "blocking.update_lists": "The note `lists_note` of own requests, three sentences, as it stands there",
  "updates.automatic": "The note `updates_note` of own requests, four sentences, as it stands there",
  "the version": "None: the line states a fact. Under it, when they apply: `about_newest`, `about_waiting`, `about_last` and `about_failed` of own requests",
  "check now": "None of its own: the note of the switch under it says what a check sends",
};
const usualCell = (entry, mode) => {
  if (entry.kind !== "setting") return entry.def ?? "";
  if (entry.noUsual) return mode === "user-friendly" ? "none: the person chose it" : "none: the person chose it";
  const value = M.usual(entry, mode);
  if (entry.hidden) return code(value);
  return entry.free && entry.id !== "search.engine" ? value : `${code(value)}: ${M.wordsOfValue(entry, value)}`;
};
const NUMBER = { general: "5.1", privacy: "5.2", search: "5.3", appearance: "5.4", keyboard: "5.5", accessibility: "5.6", about: "5.7" };
for (const [cat, name] of CATEGORIES) {
  section(`Section ${NUMBER[cat]}: ${name}`);
  table(
    ["Name", "On the page", "Its sentence", `Usual value in ${MODE_NAME["user-friendly"]}`, `In ${MODE_NAME["privacy-first"]}`, "What leaves the computer", "Asked for by"],
    ITEMS.filter((e) => e.cat === cat).map((entry) => [
      entry.id.includes(".") ? code(entry.id) : entry.id,
      entry.hidden ? `Not shown: ${entry.hidden}` : `${M.fill(entry.name, { engine: ENGINE })} (${entry.control})`,
      entry.hidden ? "" : (SAYS[entry.id] ?? M.fill(entry.says, { engine: ENGINE })),
      usualCell(entry, "user-friendly"),
      usualCell(entry, "privacy-first"),
      entry.leaves,
      entry.asked + (entry.when ? `. Shown ${entry.when}` : ""),
    ]),
  );
}

section("Section 5.2: the page of Privacy and protection");
const worked = M.profile({
  mode: "privacy-first",
  own: { "site_data.clear_on_close": "off" },
  lists: { "site_data.keep_for_sites": ["example.org"], "blocking.off_for_sites": ["example.net"], "the answers": answers },
});
for (const line of M.box(M.drawView(worked, { cat: "privacy", facts: FACTS, only: ["protection.mode", "cookies.third_party", "site_data.clear_on_close", "connections.https_only", "site_data.keep_for_sites", "blocking.enabled", "blocking.off_for_sites", "blocking.update_lists", "the answers"] }))) print(line);

section("Section 5.2: the question before a switch");
{
  const asked = M.chooseMode(M.profile({ own: { "connections.https_only": "on" } }), "privacy-first");
  const lines = [asked.heading, ...asked.lines.flatMap((line) => M.wrap(line, 72, ""))];
  const buttons = `[ ${STRINGS.cancel} ]   [ ${asked.yes} ]`;
  lines.push(" ".repeat(74 - buttons.length) + buttons);
  for (const line of M.box(lines)) print(line);
  if (!asked.asks || asked.lines.length !== 2) problems.push("the question before a switch does not have its two parts");
}

section("Section 5.7: the page of About");
for (const line of M.box(M.drawView(M.profile(), { cat: "about", facts: FACTS }))) print(line);

// ---------- Section 5.5: keys, worked ----------

section("Section 5.5: keys, worked");
{
  const base = M.profile();
  const cases = [
    ["Settings", "settings.open", "Ctrl+,", {}, true, "A command with no key gets one (EK2)"],
    ["Go to the address", "address.focus", "Ctrl+E", {}, true, "A command can have several keys; this is its third"],
    ["New tab", "tab.new", "Ctrl+L", {}, false, "The keys belong to another command: the row says whose, and asks (EK4)"],
    ["New tab", "tab.new", "Ctrl+L", { take: true }, true, "\"Use it here instead\": the other command loses the keys, so that no two share them"],
    ["Reload", "navigation.reload", "R", {}, false, "A letter alone would be typed into pages (EK3)"],
    ["Reload", "navigation.reload", "Shift+R", {}, false, "Shift alone does not make a letter a command (EK3)"],
    ["Reload", "navigation.reload", "F9", {}, true, "A function key needs nothing with it (EK3)"],
    ["Back", "navigation.back", "Alt+F4", {}, false, "The system closes the window with these keys (EK5)"],
    ["Go to the next control", "focus.next", "Ctrl+J", {}, false, "Settings itself is used with Tab (EK6)"],
    ["New tab", "tab.new", "Tab", {}, false, "Tab is not of a kind that can be used, and belongs to a command whose keys are fixed (EK3, EK6)"],
  ];
  table(
    ["#", "Command", "Keys pressed", "Taken", "The row then says", "Its keys afterwards", "Why"],
    cases.map(([label, name, keys, options, ok, why], index) => {
      const result = M.giveKey(base, name, keys, options);
      if (result.ok !== ok) problems.push(`keys, row ${index + 1}: taken is ${result.ok}`);
      if (M.sharedKeys(result.profile).length > 0) problems.push(`keys, row ${index + 1}: two commands share ${M.sharedKeys(result.profile)}`);
      if (!result.ok && !same(result.profile, base)) problems.push(`keys, row ${index + 1}: a refused change changed something`);
      count("worked key changes");
      return [index + 1, label + (options.take ? ", then \"Use it here instead\"" : ""), keys, result.ok ? "yes" : "no", result.line ?? "", M.keysOf(result.profile, name).join(", ") || STRINGS.key_none, why];
    }),
  );
  // A sweep: whatever is tried, in whatever order, no two commands ever share a key.
  let p = M.profile();
  const tries = ["Ctrl+L", "Ctrl+T", "F5", "F6", "Alt+Left", "Ctrl+R", "Alt+D", "Ctrl+,", "Tab", "Escape", "Space", "Alt+F4", "X", "F9"];
  let n = 0;
  for (let round = 0; round < 3; round += 1)
    for (const command of M.COMMANDS)
      for (const keys of tries) {
        const before = p;
        const result = M.giveKey(p, command.name, keys, { take: (n += 1) % 2 === 0 });
        p = result.profile;
        if (M.sharedKeys(p).length > 0) problems.push(`sweep of keys: ${M.sharedKeys(p)} shared after ${command.name} took ${keys}`);
        if (!result.ok && p !== before) problems.push("sweep of keys: a refused change changed something");
        for (const fixed of M.COMMANDS.filter((c) => c.fixed)) if (!same(M.keysOf(p, fixed.name), fixed.keys)) problems.push(`sweep of keys: the fixed keys of ${fixed.name} changed`);
        if (n % 7 === 0) p = M.removeKey(p, command.name, M.keysOf(p, command.name)[0] ?? "none").profile;
      }
  count("key changes tried in the sweep", n);
}

// ---------- Section 6: search ----------

const names = (found) => {
  const list = found.map((entry) => `${CATEGORY_NAME[entry.cat]}: ${M.fill(entry.name, { engine: ENGINE })}`);
  return list.length > 7 ? `${list.slice(0, 6).join("; ")}; and ${list.length - 6} more` : list.join("; ");
};
section("Section 6.3: searches, worked");
{
  const p = M.profile({ lists: { "site_data.keep_for_sites": ["example.org"], "blocking.off_for_sites": ["example.net"], "the answers": answers } });
  const fixed = M.profile({ fixed: { "updates.automatic": "off" } });
  const cases = [
    ["dark", p, 1, "A word of a value (EF3)"],
    ["friendly", p, 1, "Part of a name that is written with a hyphen"],
    ["third party", p, 2, "Other words: the page says \"a site shown inside another site\" (EF4). The licences are found by the same two words"],
    ["https", p, 1, "Another word for \"encryption\""],
    ["ip", p, 4, "Another word for \"the internet address\", and a word of what suggestions send"],
    ["qwant", p, 2, "The engine's name stands in the names and sentences where the engine is meant"],
    ["8 weeks", p, 1, "Two words, both found in one setting, in any order"],
    ["weeks 8", p, 1, "The same, the other way round"],
    ["ctrl l", p, 1, "The keys of a command (EK1)"],
    ["example.org", p, 2, "A site in a list (EF3): it is on the list of sites to keep, and one of its hosts has an answer"],
    ["meet", p, 1, "The beginning of a host in the list of answers"],
    ["shortcut", p, 1, "Another word for \"keys\""],
    ["reset", p, 0, "The button under the list of categories belongs to no category and is not among the results; it is shown under the line (EF8)"],
    ["cook", p, 5, "The beginning of a word is enough"],
    ["sent", p, 6, "A word of several sentences: the results stand in the order of the page"],
    ["administrator", fixed, 1, "A setting that the file fixes (EA6)"],
    ["administrator", p, 0, "Nothing is fixed in this copy"],
    ["language", p, 0, "No setting, and a sentence that says why (EF7)"],
    ["telemetry", p, 0, "The same"],
    ["crash", p, 1, "The sentence comes with the one setting whose words hold \"crash\""],
    ["protected video", p, 0, "The same; the switch of phase 4 is in no build yet (EF10)"],
    ["donate", p, 0, "Nothing, and no sentence: the browser does not mention donations"],
    ["xyzzy", p, 0, "Nothing"],
  ];
  table(
    ["#", "Typed", "Finds", "Said, and shown above the results", "Why"],
    cases.map(([text, state, expected, why], index) => {
      const result = M.search(text, state);
      if (result.button !== (text === "reset")) problems.push(`search ${index + 1}, "${text}": the button "${STRINGS.reset_button}" is ${result.button ? "shown" : "not shown"}`);
      if (result.found.length > 1 && !result.line.startsWith(`${result.found.length} settings match`)) problems.push(`search ${index + 1}, "${text}": the line does not count what was found`);
      if (expected !== null && result.found.length !== expected) problems.push(`search ${index + 1}, "${text}": found ${result.found.length}, the row expects ${expected}`);
      count("worked searches");
      const extra = [...result.none.map((name) => STRINGS[name]), ...(result.button ? [`(the button "${STRINGS.reset_button}" is shown under the line)`] : [])];
      return [index + 1, code(text), names(result.found) || "nothing", [result.line, ...extra].join(" "), why];
    }),
  );
}

section("Section 6.4: other words");
table(
  ["Setting", "Is also found by"],
  M.shownItems()
    .filter((entry) => entry.words?.length)
    .map((entry) => [M.fill(entry.name, { engine: ENGINE }), entry.words.join(", ")]),
);

section("Section 6.5: no setting");
table(
  ["Typed", "The sentence", "True because"],
  M.NO_SETTING.map(([name, phrases, because]) => [phrases.join(", "), STRINGS[name], because]),
);

section("Section 6.6: a search, drawn");
for (const line of M.box(M.drawView(M.profile(), { text: "ip", facts: FACTS }))) print(line);

// ---------- Section 7: putting back ----------

section("Section 7.2: the question");
const messy = M.profile({
  mode: "privacy-first",
  own: { "site_data.clear_on_close": "off", "search.engine": "Example Search", "updates.automatic": "on", "appearance.theme": "dark", "accessibility.zoom": "150" },
  keys: { "tab.new": ["Ctrl+L"], "address.focus": ["Alt+D"] },
  lists: { "site_data.keep_for_sites": ["example.org"] },
});
for (const line of M.box(M.drawPlan(messy))) print(line);

section("Section 7.3: putting back, worked");
{
  const cases = [
    ["Nothing has been changed", M.profile(), {}],
    ["User-friendly; the search engine is Example Search, colours are dark", M.profile({ own: { "search.engine": "Example Search", "appearance.theme": "dark" } }), {}],
    ["Privacy first, with deleting at close turned off by hand", M.profile({ mode: "privacy-first", own: { "site_data.clear_on_close": "off" } }), {}],
    ["A profile of a release that has both checks on by default; both were turned off", M.profile({ made: BOTH_ON, own: { "updates.automatic": "off", "blocking.update_lists": "off" } }), {}],
    ["Zoom at 150%, a stronger focus outline, dark colours; the box is not ticked", M.profile({ own: { "accessibility.zoom": "150", "accessibility.strong_focus": "on", "appearance.theme": "dark" } }), {}],
    ["The same, with the box ticked", M.profile({ own: { "accessibility.zoom": "150", "accessibility.strong_focus": "on", "appearance.theme": "dark" } }), { box: true }],
    ["Only the text size was changed, to 150%; the box is not ticked", M.profile({ own: { "appearance.text_size": "150" } }), {}],
    ["A profile of such a release; the file fixes updates to off, and the person turned the lists' switch off", M.profile({ made: BOTH_ON, fixed: { "updates.automatic": "off" }, own: { "blocking.update_lists": "off" } }), {}],
    ["A profile that is older than the checks; the person turned updates on, and chose dark colours", M.profile({ older: true, own: { "updates.automatic": "on", "appearance.theme": "dark" } }), {}],
    ["Two commands have other keys", M.profile({ keys: { "tab.new": ["Ctrl+L"], "address.focus": ["Alt+D"] } }), {}],
    ["Three sites to keep, two sites where blocking is off, two answers; nothing else", M.profile({ lists: { "site_data.keep_for_sites": ["example.org", "example.net", "example.com"], "blocking.off_for_sites": ["example.org", "example.net"], "the answers": answers } }), {}],
    ["A profile that is older than the checks; the person turned updates on, and nothing else", M.profile({ older: true, own: { "updates.automatic": "on" } }), {}],
    ["A new profile of a release made today; the person turned both checks on, and chose dark colours", M.profile({ own: { "updates.automatic": "on", "blocking.update_lists": "on", "appearance.theme": "dark" } }), {}],
    ["The same; the person turned updates on, and nothing else", M.profile({ own: { "updates.automatic": "on" } }), {}],
  ];
  table(
    ["#", "The profile", "Asks", "The question lists", "And warns", "The box", "Afterwards"],
    cases.map(([words, p, options], index) => {
      const todo = M.plan(p, options);
      count("worked resets");
      const left = M.changedByYou(todo.after);
      return [
        index + 1, words, todo.asks ? "yes" : `no: "${todo.line}"`, todo.rows.join(" ") || "nothing", todo.warnings.join(" ") || "nothing",
        todo.boxShown ? (options.box ? "ticked" : "shown, not ticked") : "not shown",
        `${left.length === 0 ? "No setting carries the mark" : `Still changed: ${left.map(code).join(", ")}`}. The mode is ${MODE_NAME[todo.after.mode]}${Object.values(todo.after.lists).some((l) => l.length) ? "; the lists are as they were" : ""}`,
      ];
    }),
  );
  // A sweep over profiles: what the rules of section 7 promise holds for each.
  const OWN = [
    {}, { "search.engine": "Example Search" }, { "search.suggestions": "on" }, { "site_data.clear_on_close": "on" }, { "site_data.clear_on_close": "off" },
    { "cookies.third_party": "blocked" }, { "connections.https_only": "on" }, { "updates.automatic": "off" }, { "blocking.update_lists": "off" }, { "updates.automatic": "on" }, { "blocking.update_lists": "on" },
    { "appearance.theme": "dark" }, { "accessibility.zoom": "200" }, { "appearance.text_size": "200" }, { "permissions.camera": "block" }, { "startup.open": "last_tabs" },
    { "blocking.enabled": "off" }, { "accessibility.contrast": "high", "permissions.take_back_after_weeks": "4" },
  ];
  let swept = 0;
  for (const mode of MODES)
    for (const a of OWN)
      for (const b of OWN)
        for (const [older, made] of [[false, null], [false, BOTH_ON], [false, UPDATES_ON], [false, LISTS_ON], [true, null]])
          for (const fixed of [{}, { "updates.automatic": "off" }, { "updates.automatic": "on", "blocking.update_lists": "off" }, { "blocking.update_lists": "on" }])
            for (const box of [false, true])
              for (const keys of [{}, { "tab.new": ["Ctrl+L"] }]) {
                const lists = { "site_data.keep_for_sites": ["example.org"], "blocking.off_for_sites": ["example.net"], "the answers": answers };
                const p = M.profile({ mode, own: { ...a, ...b }, older, made, fixed, keys, lists });
                // Whether a check is off by default in this profile, worked out here and not asked of the model.
                const offByDefault = (id) => older || (made ?? TODAY)[id] === "off";
                const todo = M.plan(p, { box });
                const after = todo.after;
                swept += 1;
                const tag = `sweep of resets (${mode}, ${JSON.stringify({ ...a, ...b })}, older ${older}, made with ${JSON.stringify(made ?? TODAY)}, fixed ${JSON.stringify(fixed)}, box ${box})`;
                if (after.mode !== p.mode) problems.push(`${tag}: the mode changed`);
                if (!same(after.lists, p.lists)) problems.push(`${tag}: a list changed`);
                if (!same(after.fixed, p.fixed)) problems.push(`${tag}: what the file fixes changed`);
                for (const id of M.FIXABLE) if (id in p.fixed && M.inForce(after, id) !== p.fixed[id]) problems.push(`${tag}: a fixed setting changed`);
                for (const entry of M.SETTINGS.filter((e) => !e.hidden && !e.noUsual)) {
                  const exempt = entry.id in p.fixed || (entry.back === "checks" && offByDefault(entry.id)) || (entry.back === "access" && !box);
                  const was = M.inForce(p, entry.id);
                  const is = M.inForce(after, entry.id);
                  if (exempt && is !== was) problems.push(`${tag}: ${entry.id} was to be left alone, and changed`);
                  const usualHere = entry.back === "checks" ? (offByDefault(entry.id) ? "off" : "on") : M.usual(entry, mode);
                  if (!exempt && todo.rows.length > 0 && is !== usualHere) problems.push(`${tag}: ${entry.id} was not put back`);
                }
                const closes = M.inForce(p, "site_data.clear_on_close") !== "on" && M.inForce(after, "site_data.clear_on_close") === "on";
                if (closes !== todo.warnings.includes(STRINGS.reset_warn_close)) problems.push(`${tag}: the warning about deleting at close is ${closes ? "missing" : "shown for nothing"}`);
                for (const [id, warning] of [["updates.automatic", STRINGS.reset_warn_updates], ["blocking.update_lists", STRINGS.reset_warn_lists]]) {
                  const begins = M.inForce(p, id) !== "on" && M.inForce(after, id) === "on";
                  if (begins !== todo.warnings.includes(warning)) problems.push(`${tag}: the warning for ${id} is ${begins ? "missing" : "shown for nothing"}`);
                  if (offByDefault(id) && M.inForce(after, id) === "on" && M.inForce(p, id) !== "on") problems.push(`${tag}: putting back turned on a check that is off by default in this profile`);
                  // EA9, EU2: where a check is off by default, nothing but its person turns it on: not the file, and not its usual value.
                  if (offByDefault(id) && p.own[id] !== "on" && M.inForce(p, id) === "on") problems.push(`${tag}: ${id} is on, though it is off by default here and its person did not turn it on`);
                  if (!offByDefault(id) && fixed[id] === "on" && M.inForce(p, id) !== "on") problems.push(`${tag}: the file's "on" is not in force for ${id}, which is on by default here`);
                }
                if (todo.rows.length === 0 && after !== p) problems.push(`${tag}: something changed though the question lists nothing`);
                if (!todo.asks && M.changedByYou(p).length + Object.keys(p.keys).length > 0) problems.push(`${tag}: no question though something was changed`);
                if (todo.asks && M.changedByYou(p).length + Object.keys(p.keys).length === 0) problems.push(`${tag}: a question though no setting carries the mark`);
                if (todo.rows.length > 0 && Object.keys(after.keys).length > 0) problems.push(`${tag}: a command kept other keys`);
                if (todo.asks) {
                  // ER7, EA7, EU6: what the question says under its rows.
                  if (!(todo.notes[0] ?? "").includes(`(${MODE_NAME[mode]})`) || !/history, bookmarks, downloads, passwords/.test(todo.notes[0] ?? "")) problems.push(`${tag}: the question does not say what is not touched`);
                  if (Object.keys(p.fixed).length > 0 !== todo.notes.includes(STRINGS.reset_fixed)) problems.push(`${tag}: the line about fixed settings is ${Object.keys(p.fixed).length > 0 ? "missing" : "shown for nothing"}`);
                  const off = M.FIXABLE.filter((id) => offByDefault(id) && fixed[id] !== "off"); // a check that the file fixes is not counted
                  const expected = off.length === 2 ? STRINGS.reset_checks : off.length === 0 ? null : off[0] === "updates.automatic" ? STRINGS.reset_check_updates : STRINGS.reset_check_lists;
                  for (const line of [STRINGS.reset_checks, STRINGS.reset_check_updates, STRINGS.reset_check_lists]) {
                    if ((line === expected) !== todo.notes.includes(line)) problems.push(`${tag}: the line "${line}" is ${line === expected ? "missing" : "shown for nothing"}`);
                  }
                }
                const engineBack = M.inForce(p, "search.engine") !== M.inForce(after, "search.engine");
                if (engineBack !== todo.warnings.includes(M.fill(STRINGS.reset_warn_engine, { engine: "Qwant" }))) problems.push(`${tag}: the warning about the search engine is ${engineBack ? "missing" : "shown for nothing"}`);
                // ER8: "Undo" gives back exactly what was there.
                if (todo.rows.length > 0) {
                  let s = { ...M.open({ p }), focus: "put all back" };
                  s = M.run(s, ["Enter", ...(todo.boxShown ? ["Shift+Tab", ...(box ? ["Space"] : []), "Tab"] : []), "Tab", "Enter"]);
                  if (!same(s.p, after)) problems.push(`${tag}: the keys did not lead to what the plan says`);
                  s = M.run(s, ["Tab", "Enter"]);
                  if (!same(s.p, p)) problems.push(`${tag}: "Undo" did not give back what was there`);
                }
              }
  count("profiles in the sweep of resets", swept);
}

section("Section 7.4: what it does with each thing");
{
  const WORDS = {
    usual: "Put back to its usual value",
    mode: "Put back to the value of the mode that is on",
    access: "Left alone, unless the box is ticked; then put back to its usual value",
    checks: "Left alone where it is off by default, as it is in every profile made today (EU6), and where the file fixes it (EA7); put back to on where it is on by default",
    kept: "Left alone",
    none: "Nothing to put back",
  };
  table(["Thing", "\"Put all settings back\""], M.shownItems().map((entry) => [entry.id.includes(".") ? code(entry.id) : entry.id, entry.id === "protection.mode" ? "Left alone: the mode stays what it is" : WORDS[entry.back]]));
}

// ---------- Section 8: the file ----------

section("Section 8.2: the file, worked");
{
  // What each row has to fix, and what it must not read, written down apart from the model.
  const both = { "updates.automatic": "off", "blocking.update_lists": "off" };
  const FILE_EXPECT = [
    [{}, []], [{ "updates.automatic": "on" }, []], [{ "updates.automatic": "off" }, []], [{ "blocking.update_lists": "off" }, []], [both, []],
    [{}, ["updates.automatic", "search.suggestions"]], [{}, ["the whole file"]], [{}, ["updates.automatic"]],
    [{ "updates.automatic": "on" }, []],
  ];
  const cases = [
    ["No file", null, {}, false],
    ['{"updates.automatic": "on"}', '{"updates.automatic": "on"}', {}, false],
    ['{"updates.automatic": "off"}', '{"updates.automatic": "off"}', {}, false],
    ['{"blocking.update_lists": "off"}', '{"blocking.update_lists": "off"}', {}, false],
    ['{"updates.automatic": "off", "blocking.update_lists": "off"}', '{"updates.automatic": "off", "blocking.update_lists": "off"}', {}, false],
    ['{"updates.automatic": "never", "search.suggestions": "on"}', '{"updates.automatic": "never", "search.suggestions": "on"}', {}, false],
    ["A file that is not in this form", "updates = off", {}, false],
    ['{"updates.automatic": "on"}, in a copy that someone else updates', '{"updates.automatic": "on"}', {}, true],
    ['{"updates.automatic": "on"}', '{"updates.automatic": "on"}', { "updates.automatic": "off" }, false, BOTH_ON],
  ];
  table(
    ["#", "The file holds", "Fixed", "Not used", "About shows", "The switch for the lists", "One check by itself asks for", "\"Check now\" asks for"],
    cases.map(([words, content, set, packaged, made = null], index) => {
      const read = M.readFile(content, { packaged });
      if (!same(read.fixed, FILE_EXPECT[index][0]) || !same(read.unread, FILE_EXPECT[index][1])) problems.push(`file ${index + 1}: fixed ${JSON.stringify(read.fixed)}, not read ${JSON.stringify(read.unread)}`);
      const unreadLines = read.unread.map((name) => `the line "${name === "the whole file" ? STRINGS.fixed_unread_file : M.fill(STRINGS.fixed_unread, { name })}"`);
      const p = M.profile({ fixed: read.fixed, own: set, packaged, made });
      const view = M.checksView(p);
      // EA9: an "on" of the file is in force only for a check that is on by default in the profile.
      const said = Object.entries(read.fixed).map(([id, value]) => `${code(id)}: ${value}${id in p.fixed ? "" : ", not in force (EA9)"}`);
      for (const [id, value] of Object.entries(read.fixed)) {
        const expected = value === "off" || (made ?? TODAY)[id] === "on";
        if (id in p.fixed !== expected) problems.push(`file ${index + 1}: ${id}: ${value} is ${expected ? "not in force, and should be" : "in force, and should not be"}`);
        if (!expected && M.inForce(p, id) === "on") problems.push(`file ${index + 1}: the file turned on ${id}, which is off by default in this profile`);
      }
      count("worked files");
      for (const id of Object.keys(read.fixed)) if (!["updates.automatic", "blocking.update_lists"].includes(id)) problems.push(`file ${index + 1}: ${id} was fixed`);
      if (read.fixed["updates.automatic"] === "off" && read.fixed["blocking.update_lists"] === "off" && (view.byItself.length > 0 || view.whenAsked !== null)) problems.push(`file ${index + 1}: a request though both are fixed to off`);
      if (!packaged && read.fixed["updates.automatic"] === "on" && (made ?? TODAY)["updates.automatic"] === "on" && M.inForce(p, "updates.automatic") !== "on") problems.push(`file ${index + 1}: the person's own value won over the file`);
      return [
        index + 1, content === null ? words : code(content) + (packaged ? ", in a copy that someone else updates" : "") + (made ? ", in a profile of a release that has both checks on by default" : "") + (Object.keys(set).length ? "; the person had turned updates off" : ""),
        said.join(", ") || "nothing", read.unread.join(", ") || "nothing",
        [view.about, ...unreadLines].join("; "), view.lists, view.byItself.join(", ") || "no request", view.whenAsked === null ? "there is no such button" : view.whenAsked.join(", ") || "no request",
      ];
    }),
  );
}

// ---------- Section 9: a profile that is older than the checks ----------

section("Section 9.2: profiles, worked");
{
  const cases = [
    ["A new profile", M.profile(), {}],
    ["A profile made by a version without the checks; the first start of a version that has them", M.profile({ older: true }), {}],
    ["The same, started with an address", M.profile({ older: true }), { startedWithAddress: true }],
    ["The same profile, at a later start; the person closed the view without turning anything on", M.profile({ older: true }), { asked: true }],
    ["The same profile; the person turned updates on in the view", M.profile({ older: true, own: { "updates.automatic": "on" } }), { asked: true }],
    ["An older profile on a computer whose file says \"on\" for both switches, which is not in force in such a profile (EA9)", M.profile({ older: true, fixed: { "updates.automatic": "on", "blocking.update_lists": "on" } }), {}],
    ["An older profile; the file fixes updates to off and says nothing of the lists", M.profile({ older: true, fixed: { "updates.automatic": "off" } }), {}],
    ["An older profile; the file fixes both switches to off", M.profile({ older: true, fixed: { "updates.automatic": "off", "blocking.update_lists": "off" } }), {}],
  ];
  table(
    ["#", "The profile", "At this start", "Updates", "The lists", "Why"],
    cases.map(([words, p, options], index) => {
      const result = M.startWithChecks(p, options);
      count("worked profiles");
      for (const id of M.FIXABLE) if (p.older && p.own[id] !== "on" && M.inForce(p, id) === "on") problems.push(`profile ${index + 1}: ${id} is on, and its person did not turn it on`);
      const VIEW_EXPECT = ["none", "front", "behind", "none", "none", "front", "front", "none"];
      const view = result.view === "none" ? "none" : /behind/.test(result.view) ? "behind" : "front";
      if (view !== VIEW_EXPECT[index]) problems.push(`profile ${index + 1}: the view is ${view}, the row expects ${VIEW_EXPECT[index]}`);
      return [index + 1, words, result.view === "none" ? "nothing is shown" : result.view, M.inForce(p, "updates.automatic"), M.inForce(p, "blocking.update_lists"), result.why];
    }),
  );
}

// ---------- Section 10: the keyboard ----------

section("Section 10.2: focus order");
{
  const s = M.open();
  const NAMES = { "search field": "the search field", "filter button": `"${STRINGS.filter_leaves}"`, categories: "the list of categories (one stop; Up and Down move in it)", "put all back": `"${STRINGS.reset_button}"` };
  const order = M.stops(s).map((stop) => NAMES[stop] ?? `${M.fill(M.item(stop).name, { engine: ENGINE })}`);
  table(["View", "Tab goes through, in this order"], [
    [`${STRINGS.title}, with ${STRINGS.cat_general} shown`, order.join("; ") + "; then the first again"],
    ["A question", `the box, if the question has one; "${STRINGS.cancel}", where focus starts; the answer that acts; then round again, and not out of the question`],
  ]);
}

section("Section 10.3: runs");
{
  const pf = M.profile({ mode: "privacy-first" });
  const uf = M.profile();
  const changed = M.profile({ own: { "appearance.theme": "dark", "search.suggestions": "on" } });
  const fixed = M.profile({ fixed: { "blocking.update_lists": "off" } });
  const at = (state, focus, on = null, cat = state.cat) => ({ ...state, focus, on, cat });
  const cases = [
    ["Settings opened from the menu, Privacy first", M.open({ p: pf }), ["Tab", "Tab", "Down", "Tab", "Tab"], { focus: "protection.mode", on: "privacy-first", cat: "privacy", mode: "privacy-first" }, "The search field, the button under it, the list of categories, the button under the list, the first setting. Focus lands on the mode that is on (EO4)"],
    ["On the mode, Privacy first", at(M.open({ p: pf, at: "Change mode" }), "protection.mode", "privacy-first"), ["Up"], { focus: "protection.mode", on: "user-friendly", mode: "privacy-first" }, "An arrow moves to the other mode and does not choose it (EO4)"],
    ["The same", at(M.open({ p: pf, at: "Change mode" }), "protection.mode", "privacy-first"), ["Up", "Space"], { focus: "protection.mode", on: "user-friendly", mode: "user-friendly", said: STRINGS.mode_uf_on }, "Space chooses. To User-friendly nothing is asked when no setting of the mode was changed by hand (EP2)"],
    ["Opened with \"Change mode\", User-friendly", M.open({ p: uf, at: "Change mode" }), ["Down", "Space"], { focus: "question: Cancel", mode: "user-friendly", question: true }, "To Privacy first a question comes first, with focus on \"Cancel\" (EP2, EO6)"],
    ["The same", M.open({ p: uf, at: "Change mode" }), ["Down", "Space", "Escape"], { focus: "protection.mode", on: "user-friendly", mode: "user-friendly" }, "Escape is \"Cancel\": nothing changed, and focus is back on the mode that is on"],
    ["The same", M.open({ p: uf, at: "Change mode" }), ["Down", "Space", "Tab", "Enter"], { focus: "protection.mode", mode: "privacy-first", said: STRINGS.mode_pf_on }, "The answer that switches"],
    ["Opened from the menu", M.open({ p: uf }), ["type:dark", "Tab", "Tab", "Tab", "Tab", "Space", "Down", "Down", "Enter"], { focus: "appearance.theme", on: "dark", theme: "dark" }, "A setting is changed where the search shows it (EF5). Space opens the list, the arrows move in it, Enter chooses (EO4)"],
    ["The same", M.open({ p: uf }), ["type:dark", "Tab", "Tab", "Tab", "Tab", "Escape"], { focus: "search field", text: "" }, "Escape clears the search, and focus goes to the field (EF9)"],
    ["Nothing has been changed", at(M.open({ p: uf }), "put all back"), ["Enter"], { focus: "put all back", said: STRINGS.reset_nothing }, "No question (ER7)"],
    ["Dark colours and suggestions were chosen", at(M.open({ p: changed }), "put all back"), ["Enter"], { focus: "question: Cancel", question: true, theme: "dark" }, "The question, with focus on \"Cancel\" (ER4)"],
    ["The same", at(M.open({ p: changed }), "put all back"), ["Enter", "Tab", "Enter"], { focus: "put all back", theme: "system", said: STRINGS.reset_done }, "Put back; focus is where the question was asked"],
    ["The same", at(M.open({ p: changed }), "put all back"), ["Enter", "Tab", "Enter", "Tab", "Enter"], { focus: "put all back", theme: "dark", said: STRINGS.reset_undone }, "\"Undo\" is the next stop, and gives back what was there (ER8)"],
    ["On \"Cookies and site data when you close the browser\", User-friendly", at(M.open({ p: uf, at: "Change mode" }), "site_data.clear_on_close", "off"), ["Space", "Down", "Enter"], { focus: "question: Cancel", question: true, mode: "user-friendly", close: "off" }, "Deleting at close, turned on by hand, asks first as the switch of the mode does (EP4)"],
    ["The same", at(M.open({ p: uf, at: "Change mode" }), "site_data.clear_on_close", "off"), ["Space", "Down", "Enter", "Tab", "Enter"], { focus: "site_data.clear_on_close", on: "on", mode: "user-friendly", close: "on" }, "The answer that turns it on; the setting then carries the mark \"Changed by you\""],
    ["Opened with \"Open settings\"; the file fixes the lists' switch", M.open({ p: fixed, at: "Open settings" }), ["Tab", "Tab", "Space"], { focus: "blocking.update_lists", said: STRINGS.fixed_line, lists: "off" }, "A fixed switch takes focus, does not change, and says why (EA4)"],
    ["Dark colours and suggestions were chosen", at(M.open({ p: changed }), "put all back"), ["Enter", "Escape"], { focus: "put all back", theme: "dark", undo: false }, "Escape in the question is \"Cancel\": nothing is put back, and there is nothing to undo (EO6)"],
    ["The same", at(M.open({ p: changed }), "put all back"), ["Enter", "Enter"], { focus: "put all back", theme: "dark", undo: false }, "Enter on \"Cancel\", where focus starts, does the same"],
    ["The same", at(M.open({ p: changed }), "put all back"), ["Enter", "Tab", "Enter", "Tab", "Tab", "Tab", "Tab", "Tab", "Space", "Shift+Tab", "Shift+Tab", "Shift+Tab", "Shift+Tab"], { focus: "put all back", theme: "system", undo: false }, "After the settings were put back, the switch of the new tab page is turned: \"Undo\" is gone, and Shift+Tab passes where it stood (ER8)"],
  ];
  table(
    ["#", "Starts", "Keys", "Ends on", "Then", "Why"],
    cases.map(([words, start, keys, ends, why], index) => {
      const s = M.run(start, keys);
      const tag = `run ${index + 1}`;
      if (s.focus !== ends.focus) problems.push(`${tag}: ends on ${s.focus}, the row says ${ends.focus}`);
      if (ends.on !== undefined && s.on !== ends.on) problems.push(`${tag}: focus is on the value ${s.on}, the row says ${ends.on}`);
      if (ends.cat && s.cat !== ends.cat) problems.push(`${tag}: shows ${s.cat}`);
      if (ends.mode && s.p.mode !== ends.mode) problems.push(`${tag}: the mode is ${s.p.mode}`);
      if (ends.theme && M.inForce(s.p, "appearance.theme") !== ends.theme) problems.push(`${tag}: colours are ${M.inForce(s.p, "appearance.theme")}`);
      if (ends.lists && M.inForce(s.p, "blocking.update_lists") !== ends.lists) problems.push(`${tag}: the switch changed`);
      if (ends.close && M.inForce(s.p, "site_data.clear_on_close") !== ends.close) problems.push(`${tag}: deleting at close is ${M.inForce(s.p, "site_data.clear_on_close")}`);
      if (ends.text !== undefined && s.text !== ends.text) problems.push(`${tag}: the search holds ${s.text}`);
      if (Boolean(ends.question) !== Boolean(s.question)) problems.push(`${tag}: a question is ${s.question ? "open" : "not open"}`);
      if (ends.said && !s.said.includes(ends.said)) problems.push(`${tag}: was not said: ${ends.said}`);
      if (ends.undo !== undefined && Boolean(s.undo) !== ends.undo) problems.push(`${tag}: "Undo" is ${s.undo ? "offered" : "not offered"}`);
      count("worked runs of keys");
      const NAMES = { "search field": "the search field", "put all back": `"${STRINGS.reset_button}"`, "question: Cancel": `"${STRINGS.cancel}", in the question` };
      const where = NAMES[s.focus] ?? `${M.fill(M.item(s.focus).name, { engine: ENGINE })}${s.on ? `, on "${M.wordsOfValue(M.item(s.focus), s.on)}"` : ""}`;
      const then = [`mode: ${MODE_NAME[s.p.mode]}`];
      if (ends.theme) then.push(`colours: ${M.wordsOfValue(M.item("appearance.theme"), M.inForce(s.p, "appearance.theme"))}`);
      if (s.said.length) then.push(`said: "${s.said[0]}"`);
      return [index + 1, words, keys.map((k) => (k.startsWith("type:") ? `type ${code(k.slice(5))}` : k)).join(", "), where, then.join("; "), why];
    }),
  );
}

// ---------- Section 11.2: names ----------

section("Section 11.2: names");
table(
  ["Name", "Values", `Usual value in ${MODE_NAME["user-friendly"]}`, `In ${MODE_NAME["privacy-first"]}`, "The name comes from"],
  [...M.SETTINGS, ...ITEMS.filter((e) => e.kind === "list")].map((entry) => [
    entry.id.includes(".") ? code(entry.id) : entry.id,
    entry.kind === "list" ? "a list" : entry.open ?? (entry.free ? "a folder" : entry.values.map(([value]) => code(value)).join(", ")),
    entry.kind === "list" ? entry.def : entry.noUsual ? "none" : entry.free && entry.id !== "search.engine" ? M.usual(entry, "user-friendly") : code(M.usual(entry, "user-friendly")),
    entry.kind === "list" ? entry.def : entry.noUsual ? "none" : entry.free && entry.id !== "search.engine" ? M.usual(entry, "privacy-first") : code(M.usual(entry, "privacy-first")),
    entry.id === "protected video" ? "permission prompts, rule PV4, which gives it neither a name nor values: the row keeps a place for it" : /first-run/.test(entry.asked) && !/ux-direction\.md#5[^9]/.test(entry.asked) ? "the first-run screen, section 15" : /own-requests/.test(entry.asked) ? "own requests, section 14" : /site-button/.test(entry.asked) ? "the site button, section 13" : /permission-prompts/.test(entry.asked) ? "permission prompts, section 16" : /address-field/.test(entry.asked) ? "the address field, section 10" : "this document",
  ]),
);

// ---------- Section 12: every word ----------

section("Section 12.1: the words of this document");
table(["Name", "Text", "Where"], Object.entries(STRINGS).map(([name, words]) => [code(name), words, STRING_USE[name] ?? "MISSING"]));
count("strings of this document", Object.keys(STRINGS).length);

section("Section 12.2: words taken from the other specifications");
{
  const rows = [];
  for (const name of ["mode_group", "mode_uf", "uf_1", "uf_2", "uf_3", "mode_pf", "pf_1", "pf_2", "pf_3", "pf_warning", "cmp_embedded", "cmp_embedded_uf", "cmp_embedded_pf", "cmp_close", "cmp_close_uf", "cmp_close_pf", "cmp_http", "cmp_http_uf", "cmp_http_pf", "cmp_blocking", "s1_terms_heading", "s1_privacy_heading", "full_version"])
    rows.push([code(name), M.FIRST_RUN[name], "The first-run screen, section 12"]);
  for (const name of ["about_version", "about_newest", "about_waiting", "about_last", "about_failed", "updates_switch", "updates_note", "updates_off", "check_now", "packaged_note", "lists_switch", "lists_note", "lists_date", "lists_off"])
    rows.push([code(name), M.ownText(name), "Own requests, section 10.3"]);
  for (const kind of ["location", "camera", "microphone", "notifications", "clipboard"]) rows.push([code(`row_${kind}`), M.PROMPTS[`row_${kind}`], "Permission prompts, section 13"]);
  for (const name of ["state_always", "state_block", "btn_remove"]) rows.push([code(name), M.PROMPTS[name], "Permission prompts, section 13"]);
  for (const [name, words] of Object.entries(ADDRESS_FIELD)) rows.push([`(${name})`, words, "The address field, section 6.2; it gives its words no names"]);
  table(["Name there", "Text", "From"], rows);
  count("strings taken from the other specifications", rows.length);
}

// ---------- Checks that have no table ----------

// EX1: every string has a place, and every place a string.
for (const name of Object.keys(STRINGS)) if (!STRING_USE[name]) problems.push(`the string ${name} has no place`);
for (const name of Object.keys(STRING_USE)) if (!(name in STRINGS)) problems.push(`a place is given for ${name}, which is no string`);
// EX3, EX4: no name of a product or project, no mention of donations, no praise.
const everyWord = [...Object.entries(STRINGS), ...Object.entries(ADDRESS_FIELD), ...ITEMS.map((e) => [e.id, `${e.name} ${e.says} ${e.leaves} ${(e.values ?? []).map(([, words]) => words).join(" ")}`])];
for (const [name, words] of everyWord) {
  if (/donat/i.test(words)) problems.push(`${name}: mentions donations`);
  if (/preck|sisu|servo|firefox|chrome/i.test(words)) problems.push(`${name}: holds a name`);
  if (/recommended|\bbest\b|\bsafe(r|st)\b/i.test(words)) problems.push(`${name}: praises`);
  if (/PLACEHOLDER/.test(words)) problems.push(`${name}: a placeholder`);
  if (/[“”]/.test(words) && name in STRINGS) problems.push(`${name}: quotation marks of two kinds`);
}
// EE7: the label of a switch does not name a state.
for (const entry of M.shownItems().filter((e) => e.control === "switch")) if (/\b(on|off)\b/i.test(entry.name)) problems.push(`${entry.id}: the label of a switch names a state`);
// EL3: seven categories, in the order of the UX direction.
{
  const direction = readFileSync(join(here, "../../../ux-direction.md"), "utf8");
  const part = direction.slice(direction.indexOf("### 5.9 Settings"), direction.indexOf("### 5.10"));
  const order = [...part.matchAll(/^\d\. \*\*(.+?):\*\*/gm)].map((m) => m[1]);
  if (!same(order, CATEGORIES.map(([, name]) => name))) problems.push(`the categories are not those of the UX direction, in its order: ${order.join(", ")}`);
  count("categories", CATEGORIES.length);
}
// EL4, EE2 to EE4.
const sentences = (words) => words.split(/[.?!](?=\s|$)/).filter((part) => part.trim().length > 0).length;
for (const entry of M.shownItems()) {
  if (!entry.asked) problems.push(`${entry.id}: nobody asks for it`);
  if (!entry.leaves) problems.push(`${entry.id}: does not say what leaves the computer`);
  if (!CATEGORY_NAME[entry.cat]) problems.push(`${entry.id}: in no category`);
  if (entry.kind === "setting") {
    count("settings that are shown");
    if (!entry.borrowed && sentences(entry.says) !== 1) problems.push(`${entry.id}: its description is ${sentences(entry.says)} sentences`);
    if (entry.borrowed && !entry.says) problems.push(`${entry.id}: no description`);
    for (const mode of MODES) {
      const value = M.usual(entry, mode);
      if (value === undefined) problems.push(`${entry.id}: no usual value in ${mode}`);
      if (!entry.free && !entry.values.some(([stored]) => stored === value)) problems.push(`${entry.id}: its usual value in ${mode} is not one of its values`);
    }
    const differs = M.usual(entry, MODES[0]) !== M.usual(entry, MODES[1]);
    const ofMode = entry.id === "protection.mode" || M.MODE_KEYS.includes(entry.id);
    if (differs && !ofMode) problems.push(`${entry.id}: its usual value differs between the modes, and it is not a setting of the mode`);
  } else if (entry.says && !entry.borrowed && sentences(entry.says) !== 1) problems.push(`${entry.id}: its description is ${sentences(entry.says)} sentences`);
  // EE3: a thing that sends says so in its sentence.
  if ((entry.sent || ["appearance.theme", "accessibility.zoom", "startup.open"].includes(entry.id)) && entry.says && !/sent|asks|contacted|told|can work out/.test(entry.says)) problems.push(`${entry.id}: its sentence does not say that something leaves`);
  // EE3: and to whom. The report's own page says to whom a report goes (#77).
  if (M.sentByBrowser(entry) && !M.canLeave(entry)) problems.push(`${entry.id}: the browser sends because of it, and it is not among the things that can make something leave`);
  if (M.sentByBrowser(entry) && entry.says && !["report a problem", "clear data"].includes(entry.id) && !/(to|asks) (this search engine|\{engine\}|its makers' server)|sites are contacted|advertising and tracking services/.test(entry.says)) problems.push(`${entry.id}: its sentence does not say to whom`);
  if (entry.sent && !M.canLeave(entry)) problems.push(`${entry.id}: sends, and is not among the things that can make something leave`);
}
// The address field, section 6.2: changing the engine turns suggestions off, and says so.
{
  const before = M.profile({ own: { "search.suggestions": "on" } });
  const result = M.change(before, "search.engine", "Example Search");
  if (M.inForce(result.after, "search.suggestions") !== "off") problems.push("suggestions stayed on when the engine changed");
  if (!result.said.includes(ADDRESS_FIELD.sugg_changed)) problems.push("nothing was said when the engine changed and suggestions were turned off");
  if (M.changedByYou(M.change(M.profile(), "appearance.theme", "dark").after)[0] !== "appearance.theme") problems.push("a changed setting carries no mark");
  if (M.changedByYou(M.change(M.profile({ own: { "appearance.theme": "dark" } }), "appearance.theme", "system").after).length !== 0) problems.push("a setting that was put back by hand still carries the mark");
}
// The usual values agree with the specifications they come from.
for (const mode of MODES) {
  const theirs = M.checkDefaults(mode);
  for (const id of Object.keys(theirs)) if (M.usual(M.item(id), mode) !== theirs[id]) problems.push(`${id}: its usual value is not that of own requests`);
  for (const [name, , value] of M.PROMPT_DEFAULTS.filter(([n]) => n.startsWith("`permissions."))) {
    const id = name.replace(/`/g, "");
    if (`\`${M.usual(M.item(id), mode)}\`` !== value) problems.push(`${id}: its usual value is not that of permission prompts`);
  }
}
// EF3: any word of a name or a description finds its setting; so does every other word.
{
  let words = 0;
  for (const entry of M.shownItems()) {
    const text = M.fill([entry.name, entry.says, ...(entry.words ?? [])].join(" "), { engine: ENGINE });
    for (const word of M.wordsOf(text)) {
      words += 1;
      if (!M.search(word).found.includes(entry)) problems.push(`"${word}" does not find ${entry.id}`);
    }
    const found = M.search(M.fill(entry.name, { engine: ENGINE })).found;
    if (found[0] === undefined || !found.includes(entry)) problems.push(`its own name does not find ${entry.id}`);
  }
  count("words of names, descriptions and other words tried, one by one", words);
  // EF5: the order of the page.
  const all = M.search("the").found.map((entry) => ITEMS.indexOf(entry));
  if (!all.every((n, i) => i === 0 || all[i - 1] < n)) problems.push("the results are not in the order of the page");
  // EF10: what no build shows is not found.
  for (const entry of ITEMS.filter((e) => e.hidden)) if (M.search(CATEGORY_NAME[entry.cat]).found.includes(entry)) problems.push(`${entry.id} is found, and is not shown`);
  for (const word of ["donate", "donation", "donations"]) if (M.search(word).found.length + M.search(word).none.length > 0) problems.push(`"${word}" finds something`);
  for (const [name, phrases] of M.NO_SETTING) for (const phrase of phrases) if (!M.search(phrase).none.includes(name)) problems.push(`"${phrase}" does not bring its sentence`);
}
// The words taken from documents whose models do not hold them are there, word for word.
{
  const flat = (words) => words.replace(/\*\*/g, "").replace(/\s+/g, " ");
  const field = flat(readFileSync(join(here, "../../address-field.md"), "utf8"));
  for (const [name, words] of Object.entries(ADDRESS_FIELD)) {
    const engine = name === "sugg_none" ? "Example Search" : "Qwant";
    const wanted = M.fill(words, { engine });
    if (!field.includes(name === "sugg_sent" ? wanted : M.fill(words, { engine }))) problems.push(`${name}: not in the address field's specification as it stands here`);
  }
  const first = flat(readFileSync(join(here, "../../../first-run.md"), "utf8"));
  for (const name of ["mode_uf_on", "mode_pages", "q_pf_heading", "q_pf_yes"]) if (!first.includes(STRINGS[name])) problems.push(`${name}: not the words that the first-run screen proposes`);
  if (!first.includes(flat(STRINGS.q_close_body).replace(/"/g, '"'))) problems.push("q_close_body: not the words that the first-run screen proposes");
  const button = flat(readFileSync(join(here, "../../site-button.md"), "utf8"));
  for (const words of ['"Change mode"', '"Settings for all sites"', '"Open settings"']) if (!button.includes(words)) problems.push(`${words}: not in the site button's specification`);
  const direction = flat(readFileSync(join(here, "../../../ux-direction.md"), "utf8"));
  if (!direction.includes(STRINGS.none_video)) problems.push("none_video: not the sentence of the UX direction");
}

// ---------- More checks that have no table (added after a second reading) ----------

// EL7: where the three buttons of the site button's panel lead.
for (const [button, cat, focus] of [["Change mode", "privacy", "protection.mode"], ["Settings for all sites", "privacy", "protection.mode"], ["Open settings", "privacy", "blocking.enabled"]]) {
  const s = M.open({ at: button });
  if (s.cat !== cat || s.focus !== focus) problems.push(`"${button}" opens ${s.cat} at ${s.focus}`);
}
// EE4: the usual values, written down a second time, so that a slip in the tree shows.
const USUAL = {
  "startup.open": "new_tab", "new_tab.blocked_count": "on", "blocking.enabled": "on", "blocking.update_lists": "off", "search.engine": "qwant", "search.suggestions": "off",
  "appearance.theme": "system", "appearance.text_size": "100", "appearance.bookmarks_bar": "new_tab", "accessibility.motion": "system", "accessibility.strong_focus": "off",
  "accessibility.contrast": "system", "accessibility.zoom": "100", "updates.automatic": "off", "permissions.take_back_after_weeks": "8",
};
// The two checks: a new profile has them as a release made today has them, and a profile of another release as that release had them.
for (const mode of MODES) {
  for (const id of M.FIXABLE) {
    if (M.inForce(M.profile({ mode }), id) !== TODAY[id]) problems.push(`${id}: a new profile in ${mode} does not start with it as a release made today has it`);
    for (const made of [BOTH_ON, UPDATES_ON, LISTS_ON, TODAY]) {
      const p = M.profile({ mode, made });
      if (M.inForce(p, id) !== made[id] || M.usualIn(p, M.item(id)) !== made[id]) problems.push(`${id}: a profile does not hold the default of the release that made it`);
      if (M.changedByYou(p).length > 0) problems.push(`${id}: a profile in which nothing was changed carries a mark`);
    }
    if (M.usualIn(M.profile({ mode, older: true, made: BOTH_ON }), M.item(id)) !== "off") problems.push(`${id}: its usual value is not off in a profile that is older than the checks`);
  }
}
for (const [id, value] of Object.entries(USUAL)) for (const mode of MODES) if (M.usual(M.item(id), mode) !== value) problems.push(`${id}: its usual value in ${mode} is ${M.usual(M.item(id), mode)}, and this file says ${value}`);
// ER6: which settings wait for the box.
const UNDER_THE_BOX = ["appearance.text_size", "accessibility.motion", "accessibility.strong_focus", "accessibility.contrast", "accessibility.zoom"];
if (!same(M.SETTINGS.filter((e) => e.back === "access").map((e) => e.id), UNDER_THE_BOX)) problems.push("the settings that wait for the box are not the text size and those under Accessibility");
// EP3, EP4: what is said after a switch, and the words of the question before deleting at close.
{
  const switched = M.chooseMode(M.profile({ mode: "privacy-first" }), "user-friendly");
  if (!same(switched.said, [STRINGS.mode_uf_on, STRINGS.mode_pages])) problems.push("after a switch of the mode the two lines are not said");
  const asked = M.change(M.profile(), "site_data.clear_on_close", "on");
  if (!asked.asks || asked.heading !== STRINGS.q_close_heading || !same(asked.lines, [STRINGS.q_close_body])) problems.push("turning on deleting at close does not ask with its words");
}
// EA4, EP5: what a drawing shows.
{
  const drawn = (id, p) => M.drawItem(M.item(id), p).join(" ").replace(/\s+/g, " ");
  if (!drawn("blocking.update_lists", M.profile({ fixed: { "blocking.update_lists": "off" } })).includes(STRINGS.fixed_line)) problems.push("a fixed switch is drawn without its line");
  if (drawn("blocking.off_for_sites", M.profile()).includes(STRINGS.remove_all)) problems.push("\"Remove all\" is drawn under an empty list");
  const keep = (mode) => drawn("site_data.keep_for_sites", M.profile({ mode })).includes(STRINGS.keep_unused);
  if (!keep("user-friendly") || keep("privacy-first")) problems.push("the line under the sites to keep is not shown exactly while nothing is deleted at close");
}
// EE10, EF10: what a copy does not show is not found, and is no stop.
{
  const packaged = M.profile({ packaged: true });
  const managed = M.profile({ fixed: { "updates.automatic": "off" } });
  const ids = (p, text) => M.search(text, p).found.map((e) => e.id);
  if (ids(packaged, "update").includes("check now") || ids(packaged, "update").includes("updates.automatic")) problems.push("a copy that someone else updates finds the switch for updates or \"Check now\"");
  if (ids(managed, "update").includes("check now") || !ids(managed, "update").includes("updates.automatic")) problems.push("where the file fixes updates to off, \"Check now\" is found, or the switch is not");
  if (M.stops({ ...M.open({ p: managed }), cat: "about" }).includes("check now")) problems.push("\"Check now\" is a stop where the file fixes updates to off");
  if (!M.stops({ ...M.open(), cat: "about" }).includes("check now")) problems.push("\"Check now\" is no stop in an ordinary copy");
  for (const word of ["phase", "fingerprinting", "protected", "video", "reset", "strict"]) if (M.search(word).found.some((e) => e.hidden)) problems.push(`"${word}" finds a thing that no build shows`);
}
// EA9, in a new profile of a release made today: the file's "on" is not in force, its "off" is, and the person can still turn the check on.
{
  const p = M.profile({ fixed: { "updates.automatic": "on", "blocking.update_lists": "off" } });
  if (M.inForce(p, "updates.automatic") !== "off") problems.push("the file turned a check on that is off by default in a new profile");
  if (!("blocking.update_lists" in p.fixed) || "updates.automatic" in p.fixed) problems.push("in a new profile the file does not fix exactly what it sets to off");
  if (M.change(p, "updates.automatic", "on").ok === false) problems.push("in a new profile the person cannot turn on a check that the file says \"on\" for");
  const allowed = M.profile({ made: BOTH_ON, own: { "updates.automatic": "off" }, fixed: { "updates.automatic": "on" } });
  if (M.inForce(allowed, "updates.automatic") !== "on" || !("updates.automatic" in allowed.fixed)) problems.push("the file's \"on\" is not in force for a check that is on by default");
}
// The line for "off" stands under a check that is off, and not under one that is on; where the file fixes updates to off, its own line stands there.
{
  const lines = (id, p) => M.drawItem(M.item(id), p, FACTS).join("\n").replace(/\s+/g, " ");
  const flat = (words) => words.replace(/\s+/g, " ");
  if (!lines("updates.automatic", M.profile()).includes(flat(M.ownText("updates_off")))) problems.push("the line for \"off\" is not drawn under the switch for updates while it is off");
  if (!lines("blocking.update_lists", M.profile()).includes("Ads and trackers that are newer than 2 March 2027 may not be blocked.")) problems.push("the line for \"off\" is not drawn under the switch for the lists while it is off");
  if (lines("updates.automatic", M.profile({ own: { "updates.automatic": "on" } })).includes(flat(M.ownText("updates_off")))) problems.push("the line for \"off\" is drawn under a switch that is on");
  const managedDrawn = lines("updates.automatic", M.profile({ fixed: { "updates.automatic": "off" } }));
  if (!managedDrawn.includes(STRINGS.fixed_no_check) || managedDrawn.includes(flat(M.ownText("updates_off")))) problems.push("where the file fixes updates to off, the line of EA4 does not stand in the place of the line for \"off\"");
}
// What the sweeps do not reach, each with its expectation written here.
{
  // EE9, EU6: a check that its person turned on where it is off by default carries the mark, and only it.
  for (const id of M.FIXABLE) {
    const marks = M.changedByYou(M.profile({ own: { [id]: "on" } }));
    if (marks.length !== 1 || marks[0] !== id) problems.push(`${id}: turned on by its person in a new profile, and the marks are ${JSON.stringify(marks)}`);
  }
  // EE4, EE5: in a profile made with a check on, its person can turn it off, the mark comes, and turning it on again takes the mark away.
  for (const id of M.FIXABLE) {
    const turnedOff = M.change(M.profile({ made: BOTH_ON }), id, "off").after;
    if (M.inForce(turnedOff, id) !== "off" || !M.changedByYou(turnedOff).includes(id)) problems.push(`${id}: in a profile made with it on, turning it off does not turn it off, or leaves no mark`);
    const onAgain = M.change(turnedOff, id, "on").after;
    if (M.inForce(onAgain, id) !== "on" || M.changedByYou(onAgain).length !== 0) problems.push(`${id}: in a profile made with it on, turning it on again does not turn it on, or leaves a mark`);
    if (M.inForce(M.change(M.profile(), id, "on").after, id) !== "on") problems.push(`${id}: in a new profile, turning it on does not turn it on`);
  }
  // The line for "off" stands under each of the two only while it is off; the line of EA4 only under the switch for updates.
  const words = (id, p) => M.drawItem(M.item(id), p, FACTS).join("\n").replace(/\s+/g, " ");
  const LISTS_OFF_LINE = "Ads and trackers that are newer than 2 March 2027 may not be blocked.";
  if (words("blocking.update_lists", M.profile({ own: { "blocking.update_lists": "on" } })).includes(LISTS_OFF_LINE)) problems.push("the line for \"off\" is drawn under the lists' switch while it is on");
  const listsFixed = words("blocking.update_lists", M.profile({ fixed: { "blocking.update_lists": "off" } }));
  if (!listsFixed.includes(LISTS_OFF_LINE) || listsFixed.includes(STRINGS.fixed_no_check)) problems.push("where the file fixes the lists to off, their line for \"off\" is missing, or the line of the switch for updates stands there");
  // EA9: an entry "on" that is not in force shows nowhere: not under the switch, not under About, not in the search.
  const notInForce = M.profile({ fixed: BOTH_ON });
  for (const id of M.FIXABLE) if (words(id, notInForce).includes(STRINGS.fixed_line)) problems.push(`${id}: the file's "on" is not in force, and the switch says that it is fixed`);
  const shown = M.checksView(notInForce);
  if (/fixed/.test(shown.about) || /fixed/.test(shown.lists)) problems.push("the file's \"on\" is not in force, and About or the lists' switch is shown as fixed");
  if (M.search("administrator", notInForce).found.length !== 0) problems.push("the file's \"on\" is not in force, and \"administrator\" finds a setting");
  if (M.search("administrator", M.profile({ fixed: { "updates.automatic": "off" } })).found.map((entry) => entry.id).join() !== "updates.automatic") problems.push("\"administrator\" does not find the one setting that the file fixes");
  // Section 9: no profile but one that is older than the checks gets the view, whatever its release had.
  for (const made of [TODAY, BOTH_ON, UPDATES_ON, LISTS_ON]) if (M.startWithChecks(M.profile({ made })).view !== "none") problems.push("a new profile is shown the view of section 9");
  // A copy that someone else updates has one switch: the sentence of EU6 names the lists alone, and the switch it does not show carries no mark.
  const packagedPlan = M.plan(M.profile({ packaged: true, own: { "appearance.theme": "dark" } }));
  if (!packagedPlan.notes.includes(STRINGS.reset_check_lists) || packagedPlan.notes.includes(STRINGS.reset_checks)) problems.push("in a copy that someone else updates, the question speaks of two checks");
  if (M.changedByYou(M.profile({ packaged: true, own: { "updates.automatic": "on" } })).length !== 0) problems.push("in a copy that someone else updates, the switch for updates, which is not shown, carries a mark");
  // EU6: a check that the file fixes is not one that "stays as you set it".
  const THREE = [STRINGS.reset_checks, STRINGS.reset_check_updates, STRINGS.reset_check_lists];
  const bothFixed = M.plan(M.profile({ fixed: { "updates.automatic": "off", "blocking.update_lists": "off" }, own: { "appearance.theme": "dark" } }));
  if (THREE.some((line) => bothFixed.notes.includes(line))) problems.push("the file fixes both checks, and the question says that they stay as the person set them");
  const oneFixed = M.plan(M.profile({ fixed: { "updates.automatic": "off" }, own: { "appearance.theme": "dark" } }));
  if (!oneFixed.notes.includes(STRINGS.reset_check_lists) || oneFixed.notes.includes(STRINGS.reset_checks)) problems.push("the file fixes updates to off, and the question does not name the lists alone");
}
// EA9: in a profile that is older than the checks, the file's "on" is not in force, and its "off" is.
{
  const p = M.profile({ older: true, fixed: { "updates.automatic": "on", "blocking.update_lists": "off" } });
  if (M.inForce(p, "updates.automatic") !== "off") problems.push("the file turned a check on in a profile that is older than the checks");
  if (!("blocking.update_lists" in p.fixed) || "updates.automatic" in p.fixed) problems.push("in an older profile the file does not fix exactly what it sets to off");
  if (M.change(p, "updates.automatic", "on").ok === false) problems.push("in an older profile the person cannot turn on a check that the file says \"on\" for");
}

section("Check");
for (const [what, n] of Object.entries(counts)) print(`${n} ${what}`);
print(problems.length === 0 ? "all checks passed" : `${problems.length} PROBLEM(S)`);
for (const problem of problems.slice(0, 40)) print(`PROBLEM: ${problem}`);
process.stdout.write(out.join("\n") + "\n");
// Not process.exit(): through a pipe that would cut the output off after 64 KiB.
process.exitCode = problems.length === 0 ? 0 : 1;
