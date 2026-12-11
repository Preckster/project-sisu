/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Breaks the model on purpose, one fault at a time, and expects examples.mjs to fail each time.
// A check that cannot fail checks nothing. Run it with: node faults.mjs

import { spawnSync } from "node:child_process";
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const model = readFileSync(join(here, "model.mjs"), "utf8");

// Each fault: the rule it breaks, the text of model.mjs that is replaced, and what replaces it.
const FAULTS = [
  ["UR1: a fourth request", "export const KINDS = [", 'export const KINDS = [\n  { id: "O4", kind: "news", name: "News", what: "", path: () => "/v1/news", when: "", needs: "" },'],
  ["UC2: a fifth header field", '  ["Connection", "close"],\n];', '  ["Connection", "close"],\n  ["Accept", "*/*"],\n];'],
  ["UC3: the version in the user agent", '["User-Agent", APPLICATION],', '["User-Agent", `${APPLICATION}/1.4.1`],'],
  ["UC3: a question mark in the address of the index", 'path: () => "/v1/index",', 'path: () => "/v1/index?v=1",'],
  ["UC4: a connection taken up again", "connection: { resumed: false, earlyData: false, clientCertificate: false, reused: false },\n  };\n}\n\n// ----", "connection: { resumed: true, earlyData: false, clientCertificate: false, reused: false },\n  };\n}\n\n// ----"],
  ["UR3: another host for downloads", "    host: HOST,\n    port: 443,\n    bytes: lines.join(\"\\r\\n\"),\n    connection: { resumed: false", "    host: kind === \"index\" ? HOST : \"downloads.example.net\",\n    port: 443,\n    bytes: lines.join(\"\\r\\n\"),\n    connection: { resumed: false"],
  ["UV2: an index that is not signed is used", '  if (!answer.signed) return { used: false, why: "the signature does not fit (UV2)" };\n', ""],
  ["UV3: an older index is used", '  if (answer.index.serial < held.serial) return { used: false, why: "it is older than the index already held (UV3)" };\n', ""],
  ["UV4: an index past its last day is used", '  if (answer.index.good_until < today) return { used: false, why: "its last day has passed (UV4)" };\n', ""],
  ["UC6: a redirect counts as an answer", "if (answer.status !== 200) return", "if (answer.status >= 400) return"],
  ["UV5: a file with the wrong SHA-256 is used", '  if (file.sha256 !== named.sha256) return { used: false, why: "its SHA-256 is not the one the index names (UV5)" };\n', ""],
  ["UW2: a check every 12 hours", "period: 24 * HOUR, // UW2", "period: 12 * HOUR, // UW2"],
  ["UW3: a check at the start", "startDelay: [10, 70], // UW3", "startDelay: [0, 70], // UW3"],
  ["UW4: an overdue check at the start", "overdueDelay: [1, 5], // UW4", "overdueDelay: [0, 5], // UW4"],
  ["UW5: forty tries a day", "triesInADay: 4, // UW5", "triesInADay: 40, // UW5"],
  ["UW5: a fifth try after a restart", "const free = countFrees(tries, draw);", 'const free = event === "failure" ? countFrees(tries, draw) : null;'],
  ["UW5: a browser left open waits by another rule than one started again", 'return { at: free, why: "The oldest of the last four', 'return { at: event === "failure" ? now + TIMING.period + between(TIMING.spread, draw) : free, why: "The oldest of the last four'],
  ["UW5: a start ends the pause after a failed try", "if (pause !== null && pause > planned) {", "if (false) {"],
  ["UW2: a try within 24 hours of a check that worked, after \"Check now\" failed", "  if (last !== null && planned < last + TIMING.period) {", "  if (false) {"],
  ["UW3: a check a minute after a start, when it may be made again just then", "if (day >= planned) {", "if (true) {"],
  ["UW4: a copy that has never checked is never overdue, not after a waking or a switch either", 'const overdue = last === null ? (event === "wake" || event === "switched-on") && !firstRun : now - last > TIMING.overdueAfter;', "const overdue = last !== null && now - last > TIMING.overdueAfter;"],
  ["UW4: a check a minute after the first-run screen", 'const overdue = last === null ? (event === "wake" || event === "switched-on") && !firstRun :', 'const overdue = last === null ? event === "screen-finished" || ((event === "wake" || event === "switched-on") && !firstRun) :'],
  ["UW4: a copy that has never checked makes a check 1 to 5 minutes after a later start", 'const overdue = last === null ? (event === "wake" || event === "switched-on") && !firstRun :', "const overdue = last === null ? !firstRun :"],
  ["UW4: a copy that has never checked, with a failed try kept, is long overdue after a start", 'const overdue = last === null ? (event === "wake" || event === "switched-on") && !firstRun :', 'const overdue = last === null ? ((event === "wake" || event === "switched-on") && !firstRun) || (tries.length > 0 && !firstRun) :'],
  ["UW4: a waking or a switch in the run of the first-run screen brings a check within 10 minutes", '(event === "wake" || event === "switched-on") && !firstRun :', '(event === "wake" || event === "switched-on") :'],
  ["UW4: the same, once a try has failed in that run", '(event === "wake" || event === "switched-on") && !firstRun :', '(event === "wake" || event === "switched-on") && (!firstRun || tries.length > 0) :'],
  ["UW8: a kept time of a check that lies later than the clock is believed", "lastSuccess: state.lastSuccess === null ? null : Math.min(state.lastSuccess, now),", "lastSuccess: state.lastSuccess,"],
  ["UW8: a kept time of a try that lies later than the clock is believed", ".map((t) => Math.min(t, now))", ".map((t) => t)"],
  ["UR5: a check while the first-run screen is open", '  if (!state.screenFinished) return { at: null, why: "The first-run screen is not finished: no request of any kind (UR5)" };\n', ""],
  ["UO4: a check with both switches off", 'if (state.settings["updates.automatic"] !== "on" && state.settings["blocking.update_lists"] !== "on") {\n    return { at: null', 'if (false) {\n    return { at: null'],
  ["UO2: the mode changes what a check asks for", "  void mode;\n", '  if (mode === "privacy-first") return [];\n'],
  ["UO2: a default that differs by mode", 'return { "updates.automatic": "on", "blocking.update_lists": "on" };', 'return { "updates.automatic": mode === "privacy-first" ? "off" : "on", "blocking.update_lists": "on" };'],
  ["UO4: \"Check now\" fetches lists that are switched off", 'const lists = settings["blocking.update_lists"] === "on";', 'const lists = settings["blocking.update_lists"] === "on" || asked;'],
  ["UO8: a copy that someone else updates fetches a package", '(settings["updates.automatic"] === "on" || asked) && !packaged;', '(settings["updates.automatic"] === "on" || asked);'],
  ["UO3: a note that does not say the address is seen", " The server sees the internet address it comes from, as every server does.\",\n    \"About: under the switch", "\",\n    \"About: under the switch"],
  ["UO3: a note that does not say what a download shows", " A download shows only which kind of computer it is for.", ""],
  ["UO3: a label that names a state", '"Keep the blocking lists up to date"', '"Updating the blocking lists is on"'],
];

let failedAsExpected = 0;
const problems = [];
for (const [name, find, replace] of FAULTS) {
  if (model.split(find).length !== 2) {
    problems.push(`${name}: the text to replace was found ${model.split(find).length - 1} times in model.mjs`);
    continue;
  }
  const folder = mkdtempSync(join(tmpdir(), "own-requests-fault-"));
  writeFileSync(join(folder, "model.mjs"), model.replace(find, replace));
  copyFileSync(join(here, "examples.mjs"), join(folder, "examples.mjs"));
  const run = spawnSync(process.execPath, ["examples.mjs"], { cwd: folder, encoding: "utf8" });
  rmSync(folder, { recursive: true, force: true }); // the copy that was just made, and nothing else
  const said = (run.stdout.split("\n").find((line) => line.startsWith("- ")) || run.stderr.split("\n").find((line) => line.trim()) || "").trim();
  if (run.status === 0) {
    problems.push(`${name}: examples.mjs passed although the model was broken`);
  } else {
    failedAsExpected += 1;
    console.log(`${name}: caught. ${said.replace(/^- /, "")}`);
  }
}
console.log(`\n${FAULTS.length} faults, ${failedAsExpected} caught`);
if (problems.length > 0) {
  for (const problem of problems) console.log(`NOT CAUGHT: ${problem}`);
  process.exit(1);
}
