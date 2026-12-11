/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Breaks the model on purpose, one fault at a time, and expects examples.mjs to fail each time.
// A check that cannot fail checks nothing. Run it with: node faults.mjs
//
// The broken copies are written into this folder, because the model reads its
// neighbours by their place (the site button's model, own-requests.md), and are
// removed again whatever happens.

import { spawnSync } from "node:child_process";
import { readFileSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const model = readFileSync(join(here, "model.mjs"), "utf8");
const examples = readFileSync(join(here, "examples.mjs"), "utf8").replace('from "./model.mjs"', 'from "./fault-model.mjs"');

// Each fault: the rule it breaks, the text of model.mjs that is replaced, and what replaces it.
const FAULTS = [
  ["BL3: a list with no licence stated goes into the file", 'if (candidate.passOn !== "yes") {', 'if (candidate.passOn === "non-commercial") {'],
  ["BL3: a list that forbids commercial use goes into the file", 'if (candidate.passOn !== "yes") {', 'if (candidate.passOn === "not-stated") {'],
  ["BL4: a list that was not taken goes into the file", '  if (!candidate.wanted) return { in: false, why: "may be passed on; not taken (BL4)" };\n', ""],
  ["BL5: a list ships with its questions open", "  if (open.length > 0) {", "  if (open.length > 5) {"],
  ["BL5: a list that BL3 leaves out ships once questions are answered", "  if (!inFirstFile(candidate).in) return { may: false, why: inFirstFile(candidate).why };\n", ""],
  ["BL5: a list whose questions were not worked out ships", '  if (candidate.questions === null) return { may: false, why: "no: its questions were not worked out (BL5)" };\n', "  if (candidate.questions === null) return { may: true, why: \"yes\" };\n"],
  ["BL6: Privacy first reads one list more", "  return FIRST_FILE;\n}", '  return mode === "Privacy first" ? [...FIRST_FILE, "peter-lowe"] : FIRST_FILE;\n}'],
  ["BL7: the makers' own list may stop a real host", "    if (stops && !/^\\|\\|[a-z0-9.-]+\\.invalid\\^$/.test(line)) problems.push(`it stops a request to a real host: ${line}`);\n", ""],
  ["BL7: a rule of the makers' own list needs no issue", '    if (!stops && !/^! #[0-9]+/.test(lines[i - 1] ?? "")) problems.push(`no issue is named for: ${line}`);\n', ""],
  ["BL7: the makers' own list may withdraw a rule that lets go", '    if (withdraws && line.startsWith("@@")) problems.push(`it withdraws a rule that lets a request go: ${line}`);\n', ""],
  ["BK2: a rule that cannot be read is used", "    if (!readable) skipped.notRead += 1;", "    if (!readable) rules.push(rule);"],
  ["BK3: a rule that changes an address is used as a stop", 'name === "replace") used = false;', 'name === "replace") used = true;'],
  ["BK3: a rule that stops and names a copy does not stop", 'else if (name === "redirect") rule.standIn = value;', 'else if (name === "redirect") used = false;'],
  ["BK3: a rule that only names a copy stops", 'else if (name === "redirect") rule.standIn = value;', 'else if (name === "redirect" || name === "redirect-rule") rule.standIn = value;'],
  ["BK3: a rule that hides part of a page is read as a rule", "      skipped.notUsed += 1; // BK3: hiding, scripts, changes to a page's text\n      continue;", "      skipped.notRead += 1;\n      continue;"],
  ["BK4: a rule under a condition that does not hold is used", "    if (open.some((holds) => holds !== true)) {", "    if (open.length < 0) {"],
  ["BK4: a rule under a condition that cannot be read is used", "    if (open.some((holds) => holds !== true)) {", "    if (open.some((holds) => holds === false)) {"],
  ["BK4: a condition that cannot be read holds", "  if (!/^!?[a-z_0-9]+$/.test(text)) return null;", "  if (!/^!?[a-z_0-9]+$/.test(text)) return true;"],
  ["BK4: the other side of a condition that cannot be read is used", "      if (open.length > 0 && open[open.length - 1] !== null) open[open.length - 1] = !open[open.length - 1];", "      if (open.length > 0) open[open.length - 1] = !open[open.length - 1];"],
  ["BK4: `!#else` is taken for a comment", "      if (open.length > 0 && open[open.length - 1] !== null) open[open.length - 1] = !open[open.length - 1];\n", ""],
  ["BK5: a line that asks for another file is not told apart", "      skipped.includes += 1; // BK5: a list gives the browser nothing to fetch", "      skipped.comments += 1;"],
  ["A rule that lets go is not heeded", '      if (rules.some((rule) => rule.allow && matches(rule, question))) return "let go";\n', ""],
  ["A rule beyond exceptions is not", '      if (stops.some((rule) => rule.important)) return "stop";\n', ""],
  ["A rule for other sites only also stops the site's own request", "    if (rule.thirdParty && siteOf(url.hostname) === siteOf(new URL(question.page).hostname)) return false;\n", ""],
  ["A rule for scripts also stops images", "    if (rule.types.length > 0 && !rule.types.includes(question.for)) return false;\n", ""],
  ["A rule for the pages of one site stops on every site", "    if (rule.pages.length > 0 && !rule.pages.some(of)) return false;\n", ""],
  ["A withdrawn rule still stops", "  const rules = all.filter((rule) => !rule.bad && !withdrawn.has(rule.text));", "  const rules = all.filter((rule) => !rule.bad);"],
  ["BF3: the file holds a list with its hiding rules cut out", 'const bodies = lists.map((list) => Buffer.from(list.text, "utf8"));', 'const bodies = lists.map((list) => Buffer.from(list.text.replace(/^##.*\\n/m, ""), "utf8"));'],
  ["BC1: the length is not compared", '  if (bytes.length !== named.length) return no("BC1", "its length is not the one the index names (BC1, UV5)");\n', ""],
  ["BC1: a file of any size is read", '  if (bytes.length > limits.file) return no("BC1", "it is larger than a lists file may be (BC1)");\n', ""],
  ["BC1: a file that the index names as too large is fetched", '  if (named.length > limits.file) return { fetch: false, why: "the index names it as larger than a lists file may be (BC1)" };\n', ""],
  ["BC2: the SHA-256 is not compared", '  if (sha256(bytes) !== named.sha256) return no("BC2", "its SHA-256 is not the one the index names (BC2, UV5)");\n', ""],
  ["BC3: unpacking has no limit", "gunzipSync(bytes, { maxOutputLength: limits.unpacked })", "gunzipSync(bytes)"],
  ["BC4: a form with another number is read", '  if (first !== FIRST_LINE) return no("BC4", "it is in a form that this version does not know (BC4)");\n', ""],
  ["BC5: any number of lists is read", "  if (contents.lists.length < 1 || contents.lists.length > limits.lists || contents.examples.length > limits.examples) {", "  if (contents.lists.length < 1) {"],
  ["BC5: an example that cannot be tried is let through", "!isWebAddress(example.address) || !isWebAddress(example.page) ||", "!isWebAddress(example.address) ||"],
  ["BC5: the date is not compared with the index", '  if (contents.date !== named.date) return no("BC5", "its date is not the one the index names (BC5)");\n', ""],
  ["BC5: a list's SHA-256 is not compared", "    if (sha256(body) !== list.sha256) return no(", "    if (false) return no("],
  ["BC5: lengths that stop short of the end are accepted", "  if (at !== unpacked.length) return lengths;\n", ""],
  ["BC6: a list without a licence is used", "    if (SHOWN_FIELDS.some(", "    if ([].some("],
  ["BC6: a list that is not text is used", 'new TextDecoder("utf-8", { fatal: true })', 'new TextDecoder("utf-8", { fatal: false })'],
  ["BC7: older lists replace newer ones", '  if (inUse && contents.date < inUse) return no("BC7", "it is older than the lists in use (BC7, UV3)");\n', ""],
  ["BC7: a file that the index names as older is fetched", '  if (named.date < held.date) return { fetch: false, why: "the index names it as older than the lists in use (BC7)" };\n', ""],
  ["BC8: the examples are not tried", "    if (answer !== example.answer) {", "    if (answer === null) {"],
  ["BC8: a file with no examples is used", '  if (!answers.has("stop") || !answers.has("let go")) return no("BC8", "it has no example of each answer (BC8)");\n', ""],
  ["BC8: a file with no rule is said to have a wrong example", '  if (blocker.rules === 0) return no("BC8", "no rule in it could be read (BC8)");\n', ""],
  ["BC9: the older of two good files is read", "good.sort((a, b) => (a.date < b.date ? 1 : a.date > b.date ? -1 : 0));", "good.sort((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0));"],
  ["BC9: a file in the profile that fails is read", "  if (profile && profile.passes) good.push(", "  if (profile) good.push("],
  ["BC9: a file inside the browser that fails is read", "  if (builtIn && builtIn.passes) good.push(", "  if (builtIn) good.push("],
  ["BC10: a file that could not be used is fetched again", '  if (unusable.has(named.sha256)) return { fetch: false, why: "it arrived once as the index names it, and this version could not use it (BC10)" };\n', ""],
  ["BJ2: a row that is not cleared is fetched for the published file", "    if (!row.cleared && !forTests) {", "    if (!row.cleared && forTests) {"],
  ["BJ2: the file for test builds is handed on for the index", '    else if (forTests) publish = { new: true, why: "a file for test builds, which goes to no host and into no release (BJ2)" };\n', ""],
  ["BJ3: a list that could not be fetched empties the file", '    if (!got || got.failed) hold("it could not be fetched (BJ3)");', '    if (!got || got.failed) out.push({ id: row.id, from: "nothing", text: null, why: "" });'],
  ["BJ3: a list that came without encryption is taken", '    else if (!got.https) hold("it did not come over an encrypted connection (BJ3)");\n', ""],
  ["BJ4: another list's title is taken", '    else if (got.title !== row.name) hold("its header names another list (BJ4)");\n', ""],
  ["BJ4: a changed licence line is not noticed", '    else if (got.licenceLine !== row.licenceLine) hold("the licence line in its header has changed (BJ4)");\n', ""],
  ["BJ4: a changed licence page is not noticed", '    else if (got.stated !== row.stated) hold("what stands at the address where its licence is stated has changed (BJ4)");\n', ""],
  ["BJ5: a list that lost most of its rules is taken", "  shrink: 0.5,", "  shrink: 0.3,"],
  ["BJ5: a list three times as long is taken", "  grow: 2,", "  grow: 4,"],
  ["BJ6: the job's own requests are not tried on a new copy", '      if (entry.from !== "today" || keeps(base(entry))) continue;', '      if (entry.from !== "today" || entry.text !== null) continue;'],
  ["BJ6: the last good copies are not tried first", "  if (base(null).length > 0 && !keeps(base(null))) {", "  if (base(null).length < 0) {"],
  ["BJ6: a file is published although the job's requests come out wrong", "    else if (!keeps(texts)) publish = {", "    else if (texts === null) publish = {"],
  ["BJ7: a held list is nobody's decision for a month", "  heldDays: 14,", "  heldDays: 30,"],
  ["BJ8: a file is published although nothing changed", "    else if (whole === previous.sha256) publish = {", "    else if (whole === null) publish = {"],
  ["BJ8: a corrected row does not reach the file", "JSON.stringify([shown, texts])", "JSON.stringify([texts])"],
  ["BQ2: the icon is fetched without a question", '    asked: "own",\n    as: "an image",', '    asked: "never",\n    as: "an image",'],
  ["BQ2: a row of section 3.5 of own requests is missing", '    id: "report",\n    ownRequestsRow: "A report that', '    id: "report",\n    ownRequestsRow: "A report which'],
  ["BQ3: a stop while reading ahead is counted", '    counted: "later",', '    counted: "tab",'],
  ["BQ4: a preflight goes out for a stopped request", '    const stopped = step.answer === "stop";', '    const stopped = step.answer === "stop";\n    if (stopped && step.needsPreflight) sent += 1;'],
  ["BQ4: a preflight is a question of its own", '    asked: "with",', '    asked: "own",'],
  ["BQ5: the tab's own document is stopped and counted", '    if (step.request === "document") {', '    if (step.request === "no such thing") {'],
  ["BQ6: a stopped refresh is counted", '    counted: "never",\n    today: "Asked again', '    counted: "tab",\n    today: "Asked again'],
  ["BQ8: a stopped request still goes out", "    if (!stopped && !step.fromKept) sent +=", "    if (!step.fromKept) sent +="],
  ["BQ10: a service worker's stop is counted in a tab", '    counted: "total",', '    counted: "tab",'],
  ["SE4: the blocker is asked although blocking is off for the site", "      if (!step.fromKept) sent += 1 + (step.needsPreflight ? 1 : 0); // SE4: the blocker is not asked\n      continue;", "      asked += 1;\n      continue;"],
];

let missed = 0;
const modelPath = join(here, "fault-model.mjs");
const examplesPath = join(here, "fault-examples.mjs");
try {
  writeFileSync(examplesPath, examples);
  for (const [name, from, to] of FAULTS) {
    const count = model.split(from).length - 1;
    if (count !== 1) {
      console.log(`CANNOT BREAK (found ${count} times): ${name}`);
      missed += 1;
      continue;
    }
    writeFileSync(modelPath, model.replace(from, to));
    const run = spawnSync(process.execPath, [examplesPath], { cwd: here, encoding: "utf8" });
    if (run.status === 0) {
      console.log(`NOT NOTICED: ${name}`);
      missed += 1;
    } else {
      const problem = /PROBLEM: (.*)/.exec(run.stdout);
      console.log(`noticed: ${name}  [${problem ? problem[1].slice(0, 90) : "the model stopped"}]`);
    }
  }
} finally {
  for (const path of [modelPath, examplesPath]) {
    try {
      unlinkSync(path);
    } catch {
      // it was never written
    }
  }
}
console.log(`${FAULTS.length} faults, ${FAULTS.length - missed} noticed.`);
process.exitCode = missed === 0 ? 0 : 1;
