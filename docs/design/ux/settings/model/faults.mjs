/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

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
  ["EE4: a usual value other than the one own requests gives", 'def: "on", check: true,\n    leaves: "On: about once a day, a request for the index and, when there are newer lists', 'def: "off", check: true,\n    leaves: "On: about once a day, a request for the index and, when there are newer lists'],
  ["EE7: a switch whose label names a state", 'blocking_name: "Block ads and trackers",', 'blocking_name: "Turn blocking on",'],
  ["EX4: a string that mentions donations", 'reset_done: "All settings were put back.",', 'reset_done: "All settings were put back. Donate to keep this browser going.",'],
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
  ["ER7: a question though nothing was changed", "  return { asks: rows.length > 0 || boxShown, rows,", "  return { asks: true, rows,"],
  ["ER8: \"Undo\" gives back something else", "      s.p = s.undo;\n", "      s.p = { ...s.undo, own: {} };\n"],
  ["EU2: a profile that is older than the checks starts with them on", 'export const usualIn = (p, entry) => (entry.back === "checks" && p.older ? "off" : usual(entry, p.mode));', "export const usualIn = (p, entry) => usual(entry, p.mode);"],
  ["EU6: putting back turns a check on in such a profile", '    if (entry.back === "checks" && p.older) continue; // EU6\n', ""],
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
