// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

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
  ["UC2: a fourth header field", '  ["Connection", "close"],\n];', '  ["Connection", "close"],\n  ["Accept", "*/*"],\n];'],
  ["UC2: the application's name in a User-Agent field", '  ["Host", HOST],\n  ["Accept-Encoding", "identity"],', '  ["Host", HOST],\n  ["User-Agent", "Browser"],\n  ["Accept-Encoding", "identity"],'],
  ["UC3: the version in a User-Agent field", '  ["Host", HOST],\n  ["Accept-Encoding", "identity"],', '  ["Host", HOST],\n  ["User-Agent", "Browser/1.4.1"],\n  ["Accept-Encoding", "identity"],'],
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
  ["UO2: a default that differs by mode", "  return releaseDefaults(answer);\n}", '  return mode === "privacy-first" ? { ...releaseDefaults(answer), "updates.automatic": "on" } : releaseDefaults(answer);\n}'],
  ["UO2: both checks on by default, with no written answer", 'out[name] = wanted[name] === "on" && answer[name] === "yes" ? "on" : "off";', "out[name] = wanted[name];"],
  ["UO2: a written answer of no is taken as leave", 'wanted[name] === "on" && answer[name] === "yes" ? "on" : "off";', 'wanted[name] === "on" && answer[name] !== null ? "on" : "off";'],
  ["UO2, UO7: one default cannot change without the other", "  return out;\n}\n\n/** The defaults of a new profile", '  if (SWITCHES.some((name) => out[name] === "off")) for (const name of SWITCHES) out[name] = "off";\n  return out;\n}\n\n/** The defaults of a new profile'],
  ["UO2: a release with a check on by default may go out without a written answer", '    if (chosen[name] !== "on") continue;\n', "    continue;\n"],
  ["UN4: the short notice need not say that the server sees the address", 'export const STEP_1_STATES = ["N1", "N2", "N3", "N5", "N9", "N10"];', 'export const STEP_1_STATES = ["N1", "N2", "N3", "N9", "N10"];'],
  ["UN4: a release with one check on by default needs no short notice", 'const anyOn = SWITCHES.some((name) => chosen[name] === "on");', 'const anyOn = SWITCHES.every((name) => chosen[name] === "on");'],
  ["UO7: a check that is off by default is not asked about on the welcome page", '    welcomeAsks: SWITCHES.filter((name) => chosen[name] === "off"),\n  };', "    welcomeAsks: [],\n  };"],
  ["UO7: a switch of the question is turned on for the person", "      state: profile.settings[name],", '      state: "on",'],
  ["UO7: the question stands without its notes", "      note: text(NOTE[name]),", '      note: "",'],
  ["UO7: the welcome page cannot be left without an answer", "export function leave(profile) {\n  return profile;\n}", 'export function leave(profile) {\n  if (!SWITCHES.some((name) => profile.settings[name] === "on")) throw new Error("answer first");\n  return profile;\n}'],
  ["UO7: leaving the welcome page turns off what the person turned on", "export function leave(profile) {\n  return profile;\n}", 'export function leave(profile) {\n  return { ...profile, settings: { "updates.automatic": "off", "blocking.update_lists": "off" }, turnedOn: { "updates.automatic": null, "blocking.update_lists": null } };\n}'],
  ["UO7: the two switches of the question have each other's words", 'const LABEL = { "updates.automatic": "updates_switch", "blocking.update_lists": "lists_switch" };', 'const LABEL = { "updates.automatic": "lists_switch", "blocking.update_lists": "updates_switch" };'],
  ["UO7: the question always asks about the lists, also where they are on by default", '    switches: SWITCHES.filter((name) => profile.madeWith[name] === "off" && !(packaged', '    switches: SWITCHES.filter((name) => (name === "blocking.update_lists" || profile.madeWith[name] === "off") && !(packaged'],
  ["UO7: a switch leaves the welcome page once it is turned on", 'profile.madeWith[name] === "off" && !(packaged', 'profile.settings[name] === "off" && !(packaged'],
  ["UO8: a copy that someone else updates is asked about updates", ' && !(packaged && name === "updates.automatic")).map(', ").map("],
  ["UO7: turning on a switch that is on writes a new date", "  if (profile.settings[name] === to) return profile;\n", ""],
  ["UO7: a check that is on by default carries a date, in one mode", "  for (const name of SWITCHES) turnedOn[name] = null;\n  const madeWith = defaults(mode, answer);\n", '  const madeWith = defaults(mode, answer);\n  for (const name of SWITCHES) turnedOn[name] = mode === "privacy-first" && madeWith[name] === "on" ? "2027-01-01" : null;\n'],
  ["UO2: a later release turns a check on in a profile that exists", "  void answer;\n  return profile;\n}", "  return { ...profile, settings: releaseDefaults(answer) };\n}"],
  ["UO2: the makers cannot keep a check off that could be on", 'out[name] = wanted[name] === "on" && answer[name] === "yes" ? "on" : "off";', 'out[name] = answer[name] === "yes" ? "on" : "off";'],
  ["UO2: the lists may be on by default without leave where updates are off", "    else if (answer[name] !== \"yes\") problems.push(", '    else if (answer[name] !== "yes" && !(name === "blocking.update_lists" && chosen["updates.automatic"] === "off")) problems.push('],
  ["UC2: a field is said to be needed that is not", 'export const NEEDED_BY = { Host: "the message", "Accept-Encoding": "the file", Connection: "the message" };', 'export const NEEDED_BY = { Host: "the message", "Accept-Encoding": "the file", Connection: "the message", "User-Agent": "the message" };'],
  ["UN4: all of N2 is asked of the short notice, and not \"about once a day\"", 'N2: "\\"about once a day\\" (N2)"', 'N2: "all of N2"'],
  ["UW1: a copy with the lists alone switched on makes no check", '  if (state.settings["updates.automatic"] !== "on" && state.settings["blocking.update_lists"] !== "on") {', '  if (state.settings["updates.automatic"] !== "on") {'],
  ["UO4: a check follows a failed \"Check now\" with both switches off", '  if (state.settings["updates.automatic"] !== "on" && state.settings["blocking.update_lists"] !== "on") {', '  if (event !== "failure" && state.settings["updates.automatic"] !== "on" && state.settings["blocking.update_lists"] !== "on") {'],
  ["UO4: a check follows a \"Check now\" that worked, with both switches off", '  if (state.settings["updates.automatic"] !== "on" && state.settings["blocking.update_lists"] !== "on") {', '  if (event !== "success" && state.settings["updates.automatic"] !== "on" && state.settings["blocking.update_lists"] !== "on") {'],
  ["UW4: the run of the first-run screen is forgotten where updates are off", 'const firstRun = event === "screen-finished" || state.firstRun === true;', 'const firstRun = event === "screen-finished" || (state.firstRun === true && state.settings["updates.automatic"] === "on");'],
  ["UL1: the host keeps a number worked out from each address", "  return [...totals].sort(", '  for (const { address } of arrivals) totals.set(`2027-03-02 ${address.length * 7919}`, 0);\n  return [...totals].sort('],
  ["UO7: leaving the welcome page turns the checks on", "export function leave(profile) {\n  return profile;\n}", 'export function leave(profile) {\n  return { ...profile, settings: { "updates.automatic": "on", "blocking.update_lists": "on" } };\n}'],
  ["UO7: no day is kept when a switch is turned on", '    turnedOn: { ...profile.turnedOn, [name]: to === "on" ? today : null },', "    turnedOn: profile.turnedOn,"],
  ["UO7: the day stays when the switch is turned off", '[name]: to === "on" ? today : null },', '[name]: to === "on" ? today : profile.turnedOn[name] },'],
  ["UO7: turning one switch on turns the other on as well", "    settings: { ...profile.settings, [name]: to },", '    settings: { "updates.automatic": to, "blocking.update_lists": to },'],
  ["UL1: the host keeps how many addresses asked", ".map(([key, count]) => ({ day: key.slice(0, 10), file: key.slice(11), requests: count }));", ".map(([key, count]) => ({ day: key.slice(0, 10), file: key.slice(11), requests: count, addresses: new Set(arrivals.map((arrival) => arrival.address)).size }));"],
  ["UL1: the host keeps the time of each request", "    const key = `${moment.slice(0, 10)} ${file}`;", "    const key = `${moment} ${file}`;"],
  ["UL2: addresses are counted, and not requests", "  for (const { moment, file } of arrivals) {\n    const key = `${moment.slice(0, 10)} ${file}`;\n", "  const seen = new Set();\n  for (const { address, moment, file } of arrivals) {\n    const key = `${moment.slice(0, 10)} ${file}`;\n    if (seen.has(`${key} ${address}`)) continue;\n    seen.add(`${key} ${address}`);\n"],
  ["UO4: \"Check now\" fetches lists that are switched off", 'const lists = settings["blocking.update_lists"] === "on";', 'const lists = settings["blocking.update_lists"] === "on" || asked;'],
  ["UO8: a copy that someone else updates fetches a package", '(settings["updates.automatic"] === "on" || asked) && !packaged;', '(settings["updates.automatic"] === "on" || asked);'],
  ["UO2: a later release turns a check on again that its person turned off", "  void answer;\n  return profile;\n}", '  const now = releaseDefaults(answer);\n  const settings = { ...profile.settings };\n  for (const name of SWITCHES) if (profile.madeWith[name] === "on" && now[name] === "on") settings[name] = "on";\n  return { ...profile, settings };\n}'],
  ["UO2: the default for the lists follows the answer for updates where the makers keep updates off", 'out[name] = wanted[name] === "on" && answer[name] === "yes" ? "on" : "off";', 'out[name] = wanted[name] === "on" && (answer[name] === "yes" || (name === "blocking.update_lists" && wanted["updates.automatic"] === "off" && answer["updates.automatic"] === "yes")) ? "on" : "off";'],
  ["UO7: no date for a check that was on by default and that its person turned off and on again", '[name]: to === "on" ? today : null },', '[name]: to === "on" && profile.madeWith[name] === "off" ? today : null },'],
  ["UO7: where one check is on by default, the other starts on as well", "  return { settings: { ...madeWith }, madeWith, turnedOn };", '  const anyOn = SWITCHES.some((name) => madeWith[name] === "on");\n  return { settings: anyOn ? { "updates.automatic": "on", "blocking.update_lists": "on" } : { ...madeWith }, madeWith, turnedOn };'],
  ["UO7: where one check is on by default, leaving the welcome page turns the other on", "export function leave(profile) {\n  return profile;\n}", 'export function leave(profile) {\n  if (SWITCHES.some((name) => profile.madeWith[name] === "on")) return { ...profile, settings: { "updates.automatic": "on", "blocking.update_lists": "on" } };\n  return profile;\n}'],
  ["UO7: where one check is on by default, the other's switch leaves the page once it is on", 'profile.madeWith[name] === "off" && !(packaged', 'profile.madeWith[name] === "off" && !(profile.settings[name] === "on" && SWITCHES.some((other) => profile.madeWith[other] === "on")) && !(packaged'],
  ["UO7: where one check is on by default, the other's switch is shown as on", "      state: profile.settings[name],", '      state: SWITCHES.some((other) => profile.madeWith[other] === "on") ? "on" : profile.settings[name],'],
  ["UO7: the welcome page may ask about a check that is on by default", "  for (const name of welcomeAsks) if (chosen[name] === \"on\") problems.push(`${CHECK_NAME[name]} is on by default, and the welcome page asks about it all the same (UO7)`);\n", ""],
  ["UN4: with both checks on by default, the short notice need not state N10", "    step1: anyOn ? [...STEP_1_STATES] : [],", '    step1: anyOn ? (SWITCHES.every((name) => chosen[name] === "on") ? STEP_1_STATES.filter((fact) => fact !== "N10") : [...STEP_1_STATES]) : [],'],
  ["UC2: the request for the lists asks for a packed answer", "...HEADERS.map(([name, value]) => `${name}: ${value}`)", '...HEADERS.map(([name, value]) => `${name}: ${kind === "lists" && name === "Accept-Encoding" ? "gzip" : value}`)'],
  ["UC2: the request for the package keeps the connection open", "...HEADERS.map(([name, value]) => `${name}: ${value}`)", '...HEADERS.map(([name, value]) => `${name}: ${kind === "package" && name === "Connection" ? "keep-alive" : value}`)'],
  ["UW1: a copy with the lists alone checks at once when the screen is finished", 'const overdue = last === null ? (event === "wake" || event === "switched-on") && !firstRun :', 'const overdue = last === null ? ((event === "wake" || event === "switched-on") && !firstRun) || (event === "screen-finished" && state.settings["updates.automatic"] !== "on") :'],
  ["UO4: a check follows the second failed \"Check now\" with both switches off", '  if (state.settings["updates.automatic"] !== "on" && state.settings["blocking.update_lists"] !== "on") {', '  if (!(event === "failure" && state.tries.length > 1) && state.settings["updates.automatic"] !== "on" && state.settings["blocking.update_lists"] !== "on") {'],
  ["UO8: a copy that someone else updates asks for the index with its one switch off", "  if (!updates && !lists) return [];", '  if (!updates && !lists) return packaged ? ["O1"] : [];'],
  ["UL2: addresses are counted for each hour, and not requests", "  for (const { moment, file } of arrivals) {\n    const key = `${moment.slice(0, 10)} ${file}`;\n", "  const seen = new Set();\n  for (const { address, moment, file } of arrivals) {\n    const key = `${moment.slice(0, 10)} ${file}`;\n    if (seen.has(`${key} ${moment.slice(11, 13)} ${address}`)) continue;\n    seen.add(`${key} ${moment.slice(11, 13)} ${address}`);\n"],
  ["UO3: the note of the lists does not say that the request says nothing about the person", "The request is the same from every copy of this browser and says nothing about you.", "The request is the same from every copy of this browser."],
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
