// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Breaks the model on purpose, one fault at a time, and expects examples.mjs to fail each time.
// A check that cannot fail checks nothing. Run it with: node faults.mjs
//
// The model leans on three other models by their places in the repository, so the broken copy
// is written into this folder, beside the real one, and removed again.

import { spawnSync } from "node:child_process";
import { readFileSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const model = readFileSync(join(here, "model.mjs"), "utf8");
const examples = readFileSync(join(here, "examples.mjs"), "utf8").replace('"./model.mjs"', '"./fault-model.mjs"');
if (!examples.includes('"./fault-model.mjs"')) throw new Error("examples.mjs does not import ./model.mjs as expected");

// Each fault: the rule it breaks, the text of model.mjs that is replaced, and what replaces it.
const FAULTS = [
  ["EL3: the categories in another order", '  ["general", STRINGS.cat_general],\n  ["privacy", STRINGS.cat_privacy],\n', '  ["privacy", STRINGS.cat_privacy],\n  ["general", STRINGS.cat_general],\n'],
  ["EE2: a description of two sentences", 'can keep cookies there.",', 'can keep cookies there. Most people never change this.",'],
  ["EE3: a sentence that does not say that something leaves", 'engine_says: "What you type in the address field that is not an address is sent to this search engine when you press Enter.",', 'engine_says: "Sets the search engine of the address field.",'],
  ["EE4: a usual value that differs between the modes, outside the mode's own settings", 'def: "new_tab",\n    leaves: "With', 'def: { "user-friendly": "last_tabs", "privacy-first": "new_tab" },\n    leaves: "With'],
  ["EE4: a usual value other than the one own requests gives", 'def: CHECKS_TODAY["blocking.update_lists"], check: true,', 'def: "on", check: true,'],
  ["EE7: a switch whose label names a state", 'blocking_name: "Block ads and trackers",', 'blocking_name: "Turn blocking on",'],
  ["EX4: a string that mentions donations", 'reset_done: "The settings were put back.",', 'reset_done: "The settings were put back. Donate to keep this browser going.",'],
  ["EX5: words of the address field, changed on the way", 'sugg_says: "Each letter you type', 'sugg_says: "Every letter you type'],
  ["EF3: only whole words are found", "const startsOneOf = (typed, words) => typed.every((t) => words.some((w) => w.startsWith(t)));", "const startsOneOf = (typed, words) => typed.every((t) => words.some((w) => w === t));"],
  ["EF3: words of fewer than three letters are passed over", "export const wordsOf = (words) => fold(words).split(/[^a-z0-9]+/).filter(Boolean);", "export const wordsOf = (words) => fold(words).split(/[^a-z0-9]+/).filter((w) => w.length > 2);"],
  ["EF3: the engine's name is not searched", '  return fill(parts.join(" "), { engine: ENGINE });\n}', '  return parts.join(" ");\n}'],
  ["EF5: the results in another order than the page's", "  const found = shownItems().filter((entry) => startsOneOf(typed, wordsOf(searchedText(entry, p))));", "  const found = shownItems().filter((entry) => startsOneOf(typed, wordsOf(searchedText(entry, p)))).reverse();"],
  ["EF10: a setting that no build shows is found", "  const found = shownItems().filter((entry) => startsOneOf(", "  const found = ITEMS.filter((entry) => startsOneOf("],
  ["EF7: a sentence about donations", "export const NO_SETTING = [\n", 'export const NO_SETTING = [\n  ["none_account", ["donate", "donation", "donations"], ""],\n'],
  ["EF7: a sentence that is not that of the UX direction", 'none_video: "This browser cannot play protected video yet.",', 'none_video: "Protected video is not supported.",'],
  ["EP2: no question before a switch to Privacy first", "    asks: result.asks,\n", "    asks: false,\n"],
  ["EP4: no question before deleting at close is turned on by hand", 'const asks = id === "site_data.clear_on_close" && value === "on" && inForce(p, id) !== "on";', "const asks = false;"],
  ["The address field, 6.2: suggestions stay on when the engine changes", '    delete after.own["search.suggestions"]; // the address field, section 6.2\n', ""],
  ["ER3, ER7: putting back changes the mode", "  const after = { ...p, own: { ...p.own }, keys: {} };", '  const after = { ...p, mode: "user-friendly", own: { ...p.own }, keys: {} };'],
  ["ER3, ER7: putting back empties the lists", "  const after = { ...p, own: { ...p.own }, keys: {} };", '  const after = { ...p, own: { ...p.own }, keys: {}, lists: { "site_data.keep_for_sites": [], "blocking.off_for_sites": [], "the answers": [] } };'],
  ["ER5: no warning when deleting at close comes back", '    if (id === "site_data.clear_on_close" && to === "on") warnings.push(STRINGS.reset_warn_close);\n', ""],
  ["ER5: no warning when a check comes back", '    if (id === "updates.automatic" && to === "on") warnings.push(STRINGS.reset_warn_updates);\n', ""],
  ["ER6: the settings under Accessibility are put back without the box", "      if (!box) continue;\n", ""],
  ["ER7: a question though nothing was changed", "  const asks = rows.length > 0 || boxShown || kept.length > 0;", "  const asks = true;"],
  ["ER8: \"Undo\" gives back something else", "      s.p = s.undo;\n", "      s.p = { ...s.undo, own: {} };\n"],
  ["EU2: a profile that is older than the checks starts with them on", 'const madeWith = older ? { "updates.automatic": "off", "blocking.update_lists": "off" } : {', 'const madeWith = older ? { "updates.automatic": "on", "blocking.update_lists": "on" } : {'],
  ["UO2 of own requests: a new profile has both checks on, whatever the release", "{ ...(made ?? checkDefaults(mode)) }", '{ "updates.automatic": "on", "blocking.update_lists": "on" }'],
  ["UO2 of own requests: a profile forgets the defaults it was made with", "{ ...(made ?? checkDefaults(mode)) }", "{ ...checkDefaults(mode) }"],
  ["EU6: putting back changes a check that is off by default", "    if (stays(id)) continue; // EU6\n", ""],
  ["EU6: putting back leaves a check alone only in a profile that is older than the checks", 'const stays = (id) => item(id).back === "checks" && usualIn(p, item(id)) === "off";', 'const stays = (id) => item(id).back === "checks" && p.older;'],
  ["EA9: the file turns a check on that is off by default in a new profile", 'value === "off" || madeWith[name] === "on"', 'value === "off" || !older'],
  ["EA9: the file's \"on\" is in force nowhere", 'value === "off" || madeWith[name] === "on"', 'value === "off"'],
  ["EB2: the line for \"off\" is not drawn under a check that is off", '  if (entry.back === "checks" && value === "off") {', "  if (false) {"],
  ["EA4: the line for \"off\" stands where the file fixes updates to off", 'const managed = entry.id === "updates.automatic" && p.fixed[entry.id] === "off";', "const managed = false;"],
  ["EU6: putting back turns off the lists' check that its person turned on", 'const stays = (id) => item(id).back === "checks" &&', 'const stays = (id) => id === "updates.automatic" &&'],
  ["EA9: the file turns the lists on in a new profile", 'value === "off" || madeWith[name] === "on"', 'value === "off" || madeWith[name] === "on" || (name === "blocking.update_lists" && !older)'],
  ["EU6: a copy that someone else updates is told of two checks", 'p.madeWith[id] === "off" && shownIn(p, item(id)) &&', 'p.madeWith[id] === "off" &&'],
  ["EU6: a check that the file fixes is said to stay as the person set it", ' && shownIn(p, item(id)) && !(id in p.fixed));', " && shownIn(p, item(id)));"],
  ["EE4: in a profile made with a check on, turning it off is forgotten", "  if (value === usualIn(p, entry)) delete after.own[id]; // EN2", "  if (value === usual(entry, p.mode)) delete after.own[id]; // EN2"],
  ["EP6: the line for \"off\" under the lists' switch while it is on", '  if (entry.back === "checks" && value === "off") {', '  if (entry.back === "checks" && (value === "off" || entry.id === "blocking.update_lists")) {'],
  ["EA4: the line of the switch for updates under the lists' switch", 'const managed = entry.id === "updates.automatic" && p.fixed[entry.id] === "off";', 'const managed = p.fixed[entry.id] === "off";'],
  ["EE9: no mark on a check that its person turned on where it is off by default", "p.own[entry.id] !== usualIn(p, entry)).map((entry) => entry.id);", 'p.own[entry.id] !== usualIn(p, entry) && !(entry.back === "checks" && usualIn(p, entry) === "off")).map((entry) => entry.id);'],
  ["EE10: a mark on the switch for updates in a copy that does not show it", "!entry.hidden && shownIn(p, entry) && !entry.noUsual", "!entry.hidden && !entry.noUsual"],
  ["EU1: a new profile of a release with a check on by default is shown the view of section 9", '  if (!p.older) return { view: "none", why: "A new profile', '  if (!p.older && !FIXABLE.some((id) => p.madeWith[id] === "on")) return { view: "none", why: "A new profile'],
  ["EA9: a switch says that it is fixed though the file's \"on\" is not in force", "  if (entry.id in p.fixed) out.push(...wrap(STRINGS.fixed_line", "  if (entry.id in p.file) out.push(...wrap(STRINGS.fixed_line"],
  ["EA9: About shows the switch as fixed though the file's \"on\" is not in force", '"updates.automatic" in p.fixed ? ", fixed"', '"updates.automatic" in p.file ? ", fixed"'],
  ["EA9: \"administrator\" finds a check though the file's \"on\" is not in force", '  if (entry.id in p.fixed) parts.push(STRINGS.fixed_line, "administrator"', '  if (entry.id in p.file) parts.push(STRINGS.fixed_line, "administrator"'],
  ["EU6: one sentence about the two checks, also where only one is off by default", "notes.push(offByDefault.length === 2 ? STRINGS.reset_checks : offByDefault[0] === \"updates.automatic\" ? STRINGS.reset_check_updates : STRINGS.reset_check_lists);", "notes.push(STRINGS.reset_checks);"],
  ["EA1: the file can fix a third setting", 'export const FIXABLE = ["updates.automatic", "blocking.update_lists"];', 'export const FIXABLE = ["updates.automatic", "blocking.update_lists", "search.suggestions"];'],
  ["EA3: the person's own value wins over the file", "  if (id in p.fixed) return p.fixed[id];\n", ""],
  ["EA4: a fixed switch can be changed", '  if (id in p.fixed) return { ok: false, asks: false, line: STRINGS.fixed_line, after: p };\n', ""],
  ["EA5: \"Check now\" stays where the file fixes updates to off", 'const managed = !p.packaged && p.fixed["updates.automatic"] === "off";', "const managed = false;"],
  ["EK3: a letter alone is taken as a key", "export const usableKey = (keys) => /^(Ctrl\\+|Alt\\+)/.test(keys) || /^(Shift\\+)?F([1-9]|1[0-2])$/.test(keys);", "export const usableKey = () => true;"],
  ["EK4: two commands share a key", "  if (holder) next.keys[holder.name] = keysOf(p, holder.name).filter((k) => k !== keys);\n", ""],
  ["EK4: keys are taken from another command without asking", "  if (holder && !take) return", "  if (false) return"],
  ["EK5: keys of the system are taken", "  if (SYSTEM_KEYS.includes(keys)) return { ok: false, line: fill(STRINGS.key_system, { keys }), profile: p };\n", ""],
  ["EK6: the keys of a fixed command are changed", "  if (command.fixed) return { ok: false, line: STRINGS.key_fixed, profile: p };\n  if (SYSTEM_KEYS", "  if (SYSTEM_KEYS"],
  ["EO4: an arrow chooses", "; // EO4: an arrow moves, and does not choose\n", ";\n      s.p = change(s.p, entry.id, s.on).after;\n"],
  ["EO4: focus lands on the first value, not on the one in force", "    s.on = next ? inForce(s.p, next.id) : null; // EO4: focus lands on the value in force\n", "    s.on = next ? next.values[0][0] : null;\n"],
  ["EO6: focus starts on the answer that acts", '        s.focus = "question: Cancel"; // EO6\n', "        s.focus = `question: ${STRINGS.reset_yes}`;\n"],
  ["EO6: Escape in a question answers yes", "      s.focus = s.question.from; // EO6: back to where the question was asked\n", "      s.focus = s.question.from;\n      if (s.question.after) s.p = s.question.after;\n"],
  ["EF9: Escape does not clear the search", '      s.text = ""; // EF9\n', ""],
  // Faults that a second reader tried and that the examples did not catch at first. Each has its check now.
  ["ER6: the text size is put back without the box", `"scale"], back: "access",`, `"scale"], back: "usual",`],
  ["EO6: Escape in the question of \"Put all settings back\" answers yes", `      s.on = s.question.on;\n      s.question = null;\n`, `      s.on = s.question.on;\n      if (s.question.reset) s.p = plan(s.p, { box: s.question.ticked }).after;\n      s.question = null;\n`],
  ["ER3, EK7: putting back leaves the keys that were changed", `  const after = { ...p, own: { ...p.own }, keys: {} };`, `  const after = { ...p, own: { ...p.own }, keys: { ...p.keys } };`],
  ["EE4: blocking is off unless it is turned on", `def: "on",\n    leaves: "On: nothing because of the setting;`, `def: "off",\n    leaves: "On: nothing because of the setting;`],
  ["EG1: the tabs of last time are the usual value", `def: "new_tab",\n    leaves: "With`, `def: "last_tabs",\n    leaves: "With`],
  ["ER7: the question does not say what is not touched", `  const notes = [fill(STRINGS.reset_untouched, { mode: MODE_NAME[p.mode] })];`, `  const notes = [];`],
  ["EA7: the question does not say that fixed settings stay", `  if (Object.keys(p.fixed).length > 0) notes.push(STRINGS.reset_fixed);\n`, ``],
  ["EU6: the question does not say that the two checks stay", `  if (offByDefault.length > 0) notes.push(`, `  if (false) notes.push(`],
  ["ER5: no warning when the search engine goes back", `    if (id === "search.engine") warnings.push(fill(STRINGS.reset_warn_engine, { engine: wordsOfValue(entry, to) }));\n`, ``],
  ["ER8: \"Undo\" is offered after \"Cancel\"", `      const asked = s.question;\n`, `      const asked = s.question;\n      if (!yes && asked.reset) s.undo = s.p;\n`],
  ["ER8: \"Undo\" stays after another setting was changed", `        if (JSON.stringify(result.after) !== JSON.stringify(s.p)) s.undo = null; // ER8: "Undo" stays until another setting is changed\n`, ``],
  ["EP3: the line about open pages is not said after a switch", `STRINGS.mode_uf_on, STRINGS.mode_pages],`, `STRINGS.mode_uf_on],`],
  ["EP4: the question before deleting at close has no words", `lines: asks ? [STRINGS.q_close_body] : [], said, after };`, `lines: [], said, after };`],
  ["EP5: \"Remove all\" under an empty list", '    if (rows.length > 0) buttons.push(`[ ${STRINGS.remove_all} ]`);', '    buttons.push(`[ ${STRINGS.remove_all} ]`);'],
  ["EP5: the line under the sites to keep is always shown", ` && inForce(p, "site_data.clear_on_close") !== "on") out.push(...wrap(STRINGS.keep_unused`, `) out.push(...wrap(STRINGS.keep_unused`],
  ["EA2: an entry that is not used is not reported", `    else unread.push(name);\n`, ``],
  ["EA4: a fixed setting does not say so on the page", `  if (entry.id in p.fixed) out.push(...wrap(STRINGS.fixed_line, WIDTH, "      "));\n`, ``],
  ["EA5: the file fixes updates in a copy that someone else updates", ` && !(packaged && name === "updates.automatic")) fixed[name] = value;`, `) fixed[name] = value;`],
  ["EA5, EF10: \"Check now\" is found where the file fixes updates to off", `!(entry.id === "check now" && (p.packaged || p.fixed["updates.automatic"] === "off"))`, `!(entry.id === "check now" && p.packaged)`],
  ["EA9: the file turns a check on in a profile that is older than the checks", `Object.fromEntries(Object.entries(fixed).filter(([name, value]) => value === "off" || madeWith[name] === "on"))`, `{ ...fixed }`],
  ["EU3: the view comes in front of a page that was asked for", `view: startedWithAddress ? "the view, in a tab behind the page that was asked for" : "the view, in a tab in front",`, `view: "the view, in a tab in front",`],
  ["EU5: the view is shown a second time", `  if (asked) return { view: "none", why: "The view was shown once, and is not shown again (EU5)", asked: true };\n`, ``],
  ["EU7: the view is shown though the file fixes both switches to off", `  if (FIXABLE.every((id) => p.fixed[id] === "off")) return { view: "none", why: "The file fixes both switches to off: there is nothing to turn on (EU7)", asked: true };\n`, ``],
  ["EF5: the line counts one too many", `{ n: found.length, text }`, `{ n: found.length + 1, text }`],
  ["EF8: the button is not brought by its words", `button: startsOneOf(typed, RESET_WORDS), line };`, `button: false, line };`],
  ["EF10: a thing that no build shows is found by a word of its own", `  const found = shownItems().filter((entry) => startsOneOf(`, `  const found = ITEMS.filter((entry) => (!entry.hidden || typed.includes("phase")) && startsOneOf(`],
  ["EE3: a sentence that does not say to whom", `is sent to this search engine when you press Enter.",`, `is sent when you press Enter.",`],
  ["EL7: \"Settings for all sites\" opens General", `"Settings for all sites": ["privacy", "protection.mode"],`, `"Settings for all sites": ["general", "startup.open"],`],
  ["EX4: praise in the words of a value", 'TEXT_SIZES.map((n) => [String(n), `${n}%`])', 'TEXT_SIZES.map((n) => [String(n), n === 100 ? `${n}% (recommended)` : `${n}%`])'],
];

let caught = 0;
const escaped = [];
for (const [rule, from, to] of FAULTS) {
  if (model.split(from).length !== 2) throw new Error(`the text to replace is found ${model.split(from).length - 1} times: ${rule}`);
  writeFileSync(join(here, "fault-model.mjs"), model.replace(from, () => to));
  writeFileSync(join(here, "fault-examples.mjs"), examples);
  const result = spawnSync(process.execPath, ["fault-examples.mjs"], { cwd: here, encoding: "utf8" });
  const first = (result.stdout.match(/^PROBLEM: .*$/m) ?? [result.stderr.split("\n").find((line) => /Error/.test(line)) ?? ""])[0];
  if (result.status === 0) escaped.push(rule);
  else caught += 1;
  console.log(`${result.status === 0 ? "NOT CAUGHT" : "caught"}  ${rule}${result.status === 0 ? "" : `\n          ${first.slice(0, 150)}`}`);
}
unlinkSync(join(here, "fault-model.mjs"));
unlinkSync(join(here, "fault-examples.mjs"));
console.log(`${caught} of ${FAULTS.length} faults caught`);
process.exit(escaped.length === 0 ? 0 : 1);
