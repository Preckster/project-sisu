// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A throwaway model of the rules in ../../permission-prompts.md. It exists to
// work the examples of that document mechanically, and for nothing else: it
// is not part of the browser, and it goes when the unit tests of section 14.1
// exist.
//
// Each part is marked with the rules of the document that it carries out.
// What the site button itself shows (its shape, its number, the words "Not
// secure") is asked of the model of the site button, and the names of the two
// protection modes of the model of the first-run screen, so that the three
// documents cannot drift apart unnoticed.

import { button as siteButton, connectionKind } from "../../site-button/model/model.mjs";
import { MODES, MODE_NAME } from "../../../first-run/model/model.mjs";

export { MODES, MODE_NAME, connectionKind };

// ---------- The numbers (each is a judgement; section 19) ----------

export const GESTURE_MS = 5000; // PG2: how long a click or key press counts
export const GUARD_MS = 500; // PQ10: how long the allowing answers wait
export const TAKE_BACK_WEEKS = 8; // PU2
export const MIN_MARK_MS = 3000; // PI5
export const DISMISSALS = 3; // PG7

// ---------- PX1: every word ----------

export const STRINGS = {
  q_label_location: "Use your location?",
  q_label_camera: "Use your camera?",
  q_label_microphone: "Use your microphone?",
  q_label_camera_microphone: "Use your camera and microphone?",
  q_label_notifications: "Show notifications?",
  q_label_clipboard: "Read your clipboard?",
  q_sentence_location: "{host} wants to know your location.",
  q_sentence_camera: "{host} wants to use your camera.",
  q_sentence_microphone: "{host} wants to use your microphone.",
  q_sentence_camera_microphone: "{host} wants to use your camera and microphone.",
  q_sentence_notifications: "{host} wants to show you notifications.",
  q_sentence_clipboard: "{host} wants to read your clipboard.",
  q_more_notifications: "They can appear while you are looking at another tab.",
  q_more_clipboard: "The clipboard holds what you last copied, in any program.",
  q_taken_back: "You allowed this before. It was taken back after {weeks} weeks without use.",
  q_private: "In a private window, your answer is forgotten when the last private window is closed.",
  q_change: "You can change your answer later, in Site information.",
  answer_block: "Block",
  answer_once: "Allow this time",
  answer_always: "Always allow",
  tip_block: "Refuses this now and on later visits, until you change it.",
  tip_once: "Allows this in this tab, until you close the tab or leave {host}.",
  tip_always: "Allows this now and on later visits. It is taken back if it is not used for {weeks} weeks.",
  mark_in_use: "{what} in use",
  mark_short: "In use",
  stop: "Stop",
  stop_name: "Stop: {what}",
  blocked_label: "{what} blocked",
  blocked_short: "Blocked",
  row_location: "Use your location",
  row_camera: "Use your camera",
  row_microphone: "Use your microphone",
  row_notifications: "Show notifications",
  row_clipboard: "Read your clipboard",
  state_always: "always allowed",
  state_once: "allowed this time, in this tab",
  state_block: "blocked",
  state_in_use: "in use now",
  state_asked: "asked, not answered",
  state_taken_back: "taken back after {weeks} weeks without use",
  btn_remove: "Remove",
  btn_show: "Show the question",
  said_question: "{sentence} Press F6 to answer.",
  said_block: "Blocked for {host}: {row}.",
  said_once: "Allowed this time for {host}: {row}.",
  said_always: "Always allowed for {host}: {row}.",
  said_not_now: "Question closed for {host}. Nothing was remembered.",
  said_gone: "Question closed. The page changed.",
  said_start: "{host} is using your {what}.",
  said_end: "{host} has stopped using your {what}.",
  said_stopped: "Stopped for {host}: {what}.",
  tab_mark: "{title}, {mark}",
};

export const STRING_USE = {
  q_label_location: "The label beside the site button while the question is open, and the name of the question",
  q_label_camera: "The same, for the camera",
  q_label_microphone: "The same, for the microphone",
  q_label_camera_microphone: "The same, when a page asks for both at once",
  q_label_notifications: "The same, for notifications",
  q_label_clipboard: "The same, for reading the clipboard",
  q_sentence_location: "The question, first line",
  q_sentence_camera: "The question, first line",
  q_sentence_microphone: "The question, first line",
  q_sentence_camera_microphone: "The question, first line",
  q_sentence_notifications: "The question, first line",
  q_sentence_clipboard: "The question, first line",
  q_more_notifications: "The question, second line, for notifications only",
  q_more_clipboard: "The question, second line, for the clipboard only",
  q_taken_back: "The question, when an earlier \"Always allow\" was taken back (PU6)",
  q_private: "The question, in a private window (PA9)",
  q_change: "The question, last line",
  answer_block: "The question, first answer",
  answer_once: "The question, second answer",
  answer_always: "The question, third answer",
  tip_block: "Tooltip and description of \"Block\"",
  tip_once: "Tooltip and description of \"Allow this time\"",
  tip_always: "Tooltip and description of \"Always allow\"",
  mark_in_use: "The mark beside the site button (PI2); {what} is \"Camera\", \"Microphone\", \"Location\", or two or three of them joined",
  mark_short: "The mark, when the address field is too narrow for its words (PI8)",
  stop: "The button of the mark, and of a row that is in use",
  stop_name: "The name of that button for assistive tools",
  blocked_label: "The label beside the site button after a blocked request that followed a click or key press (PA6); {what} is \"Location\", \"Camera\", \"Microphone\", \"Camera and microphone\", \"Notifications\" or \"Clipboard\"",
  blocked_short: "That label, when the address field is narrow (PI8)",
  row_location: "The site button's panel, the row for the location",
  row_camera: "The panel, the row for the camera",
  row_microphone: "The panel, the row for the microphone",
  row_notifications: "The panel, the row for notifications",
  row_clipboard: "The panel, the row for the clipboard",
  state_always: "A row, after \"Always allow\"",
  state_once: "A row, after \"Allow this time\"",
  state_block: "A row, after \"Block\"",
  state_in_use: "A row, while the thing is in use",
  state_asked: "A row, when the page asked and no question was answered (PL4)",
  state_taken_back: "A row, after an allowance was taken back (PU6)",
  btn_remove: "A row's button (the word is the site button's)",
  btn_show: "A row's button, on \"asked, not answered\" and \"taken back\"",
  said_question: "Said when the question opens (PS1)",
  said_block: "Said after \"Block\"",
  said_once: "Said after \"Allow this time\"",
  said_always: "Said after \"Always allow\"",
  said_not_now: "Said when the question is closed without an answer",
  said_gone: "Said when the question closes because the page was left",
  said_start: "Said when the camera, the microphone or the location comes into use (PS5)",
  said_end: "Said when the page itself stops using it",
  said_stopped: "Said after \"Stop\"",
  tab_mark: "The name of a tab whose page is using something (PI3)",
};

export const fill = (text, values = {}) =>
  text.replace(/\{(\w+)\}/g, (whole, key) => (key in values ? String(values[key]) : whole));

// ---------- PQ3: the kinds ----------

// word      as it stands inside a sentence
// inUse     whether the thing has a state of being in use (PI1)
// always    whether the allowance still needs a click or key press each time
export const KINDS = {
  location: { word: "location", inUse: true, engine: "Geolocation", needsGestureEachTime: false },
  camera: { word: "camera", inUse: true, engine: "Camera", needsGestureEachTime: false },
  microphone: { word: "microphone", inUse: true, engine: "Microphone", needsGestureEachTime: false },
  notifications: { word: "notifications", inUse: false, engine: "Notifications", needsGestureEachTime: false },
  clipboard: { word: "clipboard", inUse: false, engine: null, needsGestureEachTime: true },
};

export const KIND_ORDER = ["location", "camera", "microphone", "notifications", "clipboard"];

// The form of a question: one kind, or camera and microphone together (PQ6).
export const formOf = (kinds) =>
  kinds.length === 2 && kinds.includes("camera") && kinds.includes("microphone") ? "camera_microphone" : kinds[0];

const FORM_WHAT = {
  location: "Location",
  camera: "Camera",
  microphone: "Microphone",
  camera_microphone: "Camera and microphone",
  notifications: "Notifications",
  clipboard: "Clipboard",
};

// "Camera", "Camera and microphone", "Camera, microphone and location".
export function joined(kinds, { capital = true } = {}) {
  const order = ["camera", "microphone", "location"];
  const words = order.filter((kind) => kinds.includes(kind));
  let text = words.length <= 1 ? (words[0] ?? "") : `${words.slice(0, -1).join(", ")} and ${words.at(-1)}`;
  if (capital && text) text = text[0].toUpperCase() + text.slice(1);
  return text;
}

// PQ4, PQ5: the lines of a question.
export function question(kinds, host, { privateWindow = false, takenBack = false } = {}) {
  const form = formOf(kinds);
  const lines = [fill(STRINGS[`q_sentence_${form}`], { host })];
  if (STRINGS[`q_more_${form}`]) lines.push(STRINGS[`q_more_${form}`]);
  if (takenBack) lines.push(fill(STRINGS.q_taken_back, { weeks: TAKE_BACK_WEEKS }));
  if (privateWindow) lines.push(STRINGS.q_private);
  return {
    form,
    label: STRINGS[`q_label_${form}`],
    lines,
    answers: [STRINGS.answer_block, STRINGS.answer_once, STRINGS.answer_always],
    change: STRINGS.q_change,
  };
}

// ---------- PQ12: what the engine can ask, and what is answered ----------

export const ENGINE_KINDS = [
  ["Geolocation", "The question for the location", "question"],
  ["Camera", "The question for the camera", "question"],
  ["Microphone", "The question for the microphone", "question"],
  ["Notifications", "The question for notifications", "question"],
  ["DeviceInfo", "No question of its own. The names of cameras and microphones are given only to a page that is allowed one of them", "follows"],
  ["ScreenWakeLock", "Allowed without a question, while the tab is in front. It keeps the screen from dimming and gives the page nothing", "allowed"],
  ["Push", "Refused without a question. Nothing in the roadmap delivers messages to a page that is not open", "refused"],
  ["BackgroundSync", "Refused without a question, for the same reason", "refused"],
  ["PersistentStorage", "Refused without a question. What a site stores is kept or deleted by the rules of the first-run screen's specification, and a site cannot ask to be exempt", "refused"],
  ["Midi", "Refused without a question. Not offered in the first version", "refused"],
  ["Speaker", "Refused without a question. Not offered in the first version", "refused"],
  ["Bluetooth", "Refused without a question. Not offered in the first version", "refused"],
  ["Gamepad", "Refused without a question, until the window passes gamepads on to pages at all", "refused"],
];

// ---------- A small world: tabs, answers, clocks ----------

const key = (...parts) => parts.join(" ");
const DAY = 24 * 60 * 60 * 1000;
const dayOf = (date) => Date.parse(`${date}T00:00:00Z`);
const dateOf = (ms) => new Date(ms).toISOString().slice(0, 10);

export function newWorld({ today = "2026-12-10" } = {}) {
  return {
    today,
    now: 0, // milliseconds, for clicks and key presses
    kept: new Map(), // the profile: "host kind" -> { answer, lastUse }
    takenBack: new Map(), // the profile: "host kind" -> the date
    privateKept: new Map(), // memory: answers given in private windows
    tabGrants: new Set(), // memory: "tab host kind", for "Allow this time"
    dismissals: new Map(), // memory: "sort host kind" -> how often closed without an answer
    tabs: new Map(),
    nextDoc: 1,
    said: [],
  };
}

const sortOf = (tab) => (tab.private ? "private" : "ordinary");
const storeOf = (world, tab) => (tab.private ? world.privateKept : world.kept);

function newDocument(world, tab) {
  tab.doc = world.nextDoc++;
  tab.gestureAt = null; // a new document has had no click or key press yet
  tab.closedHere = new Set(); // kinds whose question was closed without an answer in this document
  tab.asked = new Map(); // kind -> why no question was answered (PL4)
  tab.blockedLabel = null;
  tab.inUse = new Set();
  tab.stopped = new Set(); // kinds stopped by the person, waiting for a new click or key press
  tab.open = null; // the open question: { kinds }
  tab.waiting = [];
}

export function openTab(world, id, { host, address = null, tls = "secure", isPrivate = false, front = true } = {}) {
  const tab = { id, host, address: address ?? `https://${host}/`, tls, private: isPrivate, front };
  newDocument(world, tab);
  world.tabs.set(id, tab);
  if (front) for (const other of world.tabs.values()) if (other !== tab && other.private === isPrivate) other.front = false;
  visit(world, tab);
  return tab;
}

// PU3: for notifications, an open page of the host counts as use.
function visit(world, tab) {
  if (tab.private || !tab.front) return;
  const entry = world.kept.get(key(tab.host, "notifications"));
  if (entry?.answer === "always") entry.lastUse = world.today;
}

// PA4: leaving the host ends "Allow this time" in that tab. PI10: a new
// document ends every use.
export function navigate(world, id, host, { address = null, tls = "secure" } = {}) {
  const tab = world.tabs.get(id);
  if (host !== tab.host) for (const grant of [...world.tabGrants]) if (grant.startsWith(`${id} `)) world.tabGrants.delete(grant);
  tab.host = host;
  tab.address = address ?? `https://${host}/`;
  tab.tls = tls;
  newDocument(world, tab);
  visit(world, tab);
}

export const reload = (world, id) => navigate(world, id, world.tabs.get(id).host, world.tabs.get(id));

export function closeTab(world, id) {
  const tab = world.tabs.get(id);
  for (const grant of [...world.tabGrants]) if (grant.startsWith(`${id} `)) world.tabGrants.delete(grant);
  world.tabs.delete(id);
  // PA9: the last private window takes the private answers with it.
  if (tab.private && ![...world.tabs.values()].some((other) => other.private)) {
    world.privateKept.clear();
    for (const name of [...world.dismissals.keys()]) if (name.startsWith("private ")) world.dismissals.delete(name);
  }
}

// PA4, PG7: closing the browser ends everything that is kept in memory.
export function restart(world) {
  world.tabs.clear();
  world.tabGrants.clear();
  world.privateKept.clear();
  world.dismissals.clear();
  world.now = 0;
  takeBack(world);
}

export const wait = (world, ms) => {
  world.now += ms;
};

export function bringToFront(world, id) {
  const tab = world.tabs.get(id);
  for (const other of world.tabs.values()) if (other.private === tab.private) other.front = other === tab;
  visit(world, tab);
}

// PG1: a click or a key press on the page.
export function click(world, id) {
  const tab = world.tabs.get(id);
  tab.gestureAt = world.now;
  tab.stopped.clear(); // PI6: a new click or key press after "Stop"
}

const hasGesture = (world, tab) => tab.gestureAt !== null && world.now - tab.gestureAt < GESTURE_MS;

// What is remembered for one kind, as the page in this tab meets it.
export function remembered(world, tab, kind) {
  const entry = storeOf(world, tab).get(key(tab.host, kind));
  if (entry) return entry.answer; // "always" or "block"
  if (world.tabGrants.has(key(tab.id, tab.host, kind))) return "once";
  return null;
}

export const OUTCOME = {
  question: "The question is shown",
  joins: "Joins the question that is open",
  waits: "Waits: another question is open in this tab",
  allowed: "Allowed without a question",
  blocked: "Refused without a question: blocked",
  "not-offered": "Refused without a question: not offered",
  "not-secure": "Refused without a question: the connection is not secure",
  "not-a-site": "Refused without a question: the page is not from a site",
  "no-gesture": `Refused quietly: no click or key press on the page in the last ${GESTURE_MS / 1000} seconds`,
  background: "Refused quietly: the tab is not in front",
  "closed-here": "Refused quietly: this page's question was already closed without an answer",
  "closed-often": `Refused quietly: closed without an answer ${DISMISSALS} times since the browser was started`,
  "allowed-no-gesture": `Refused this once: a read needs a click or key press in the last ${GESTURE_MS / 1000} seconds, also when it is allowed`,
  "allowed-background": "Refused this once: a page can start only while its tab is in front",
  "allowed-stopped": "Refused this once: stopped by the person, and no click or key press since",
};

const QUIET = new Set(["no-gesture", "background", "closed-here", "closed-often"]);

// PQ2, PQ7, PG1 to PG7, PA5, PA6: what happens to one request.
// kinds is ["location"], or ["camera", "microphone"] for one request for both.
export function request(world, id, kinds) {
  const tab = world.tabs.get(id);
  const connection = connectionKind({ address: tab.address, tls: tab.tls });
  const result = (code, extra = {}) => ({ code, text: OUTCOME[code], kinds, ...extra });

  if (kinds.some((kind) => !KINDS[kind])) return result("not-offered");
  // PQ7: who may ask at all.
  if (["file", "browser", "data", "unknown-maker", "failed"].includes(connection)) return result("not-a-site");
  if (["not-encrypted", "unverified", "weak"].includes(connection)) return result("not-secure");

  const states = kinds.map((kind) => remembered(world, tab, kind));
  // PA6: one blocked kind refuses the whole request.
  if (states.includes("block")) {
    const blocked = kinds.filter((kind, index) => states[index] === "block");
    if (hasGesture(world, tab)) tab.blockedLabel = fill(STRINGS.blocked_label, { what: FORM_WHAT[formOf(blocked)] });
    return result("blocked", { label: tab.blockedLabel });
  }
  const open = kinds.filter((kind, index) => states[index] === null);
  if (open.length === 0) {
    // PA5: allowed, within the limits that hold for every allowance.
    if (kinds.some((kind) => KINDS[kind].needsGestureEachTime) && !hasGesture(world, tab)) return result("allowed-no-gesture");
    if (kinds.some((kind) => tab.stopped.has(kind))) return result("allowed-stopped");
    if (kinds.some((kind) => ["camera", "microphone"].includes(kind)) && !tab.front) return result("allowed-background");
    return result("allowed");
  }
  // From here on a question would be needed for the kinds in `open`.
  const quiet = (code) => {
    for (const kind of open) tab.asked.set(kind, code);
    return result(code);
  };
  if (!tab.front) return quiet("background");
  if (!hasGesture(world, tab)) return quiet("no-gesture");
  if (open.some((kind) => tab.closedHere.has(kind))) return quiet("closed-here");
  if (open.some((kind) => (world.dismissals.get(key(sortOf(tab), tab.host, kind)) ?? 0) >= DISMISSALS)) return quiet("closed-often");
  if (tab.open) {
    // PQ8: one question at a time.
    if (open.every((kind) => tab.open.kinds.includes(kind))) return result("joins");
    tab.waiting.push(open);
    return result("waits");
  }
  tab.open = { kinds: open };
  for (const kind of open) tab.asked.delete(kind); // the question itself now stands for the request
  const q = question(open, tab.host, {
    privateWindow: tab.private,
    takenBack: !tab.private && open.some((kind) => world.takenBack.has(key(tab.host, kind))),
  });
  world.said.push(fill(STRINGS.said_question, { sentence: q.lines[0] }));
  return result("question", { question: q });
}

export const isQuiet = (code) => QUIET.has(code);

function nextQuestion(world, tab) {
  tab.open = null;
  const next = tab.waiting.shift();
  if (next) {
    // A question that waited is shown although its click is older by now (PQ8).
    tab.open = { kinds: next };
  }
}

// PA1 to PA4: the three answers. which is "block", "once" or "always".
export function answer(world, id, which) {
  const tab = world.tabs.get(id);
  const { kinds } = tab.open;
  for (const kind of kinds) {
    tab.asked.delete(kind);
    if (which === "once") world.tabGrants.add(key(tab.id, tab.host, kind));
    else storeOf(world, tab).set(key(tab.host, kind), { answer: which, lastUse: world.today });
    if (!tab.private) world.takenBack.delete(key(tab.host, kind));
    world.dismissals.delete(key(sortOf(tab), tab.host, kind));
    world.said.push(fill(STRINGS[`said_${which}`], { host: tab.host, row: STRINGS[`row_${kind}`] }));
  }
  nextQuestion(world, tab);
}

// PA7: closing the question without an answer. Nothing is remembered but a
// count in memory (PG6, PG7).
export function dismiss(world, id) {
  const tab = world.tabs.get(id);
  for (const kind of tab.open.kinds) {
    tab.closedHere.add(kind);
    tab.asked.set(kind, "closed-here");
    const name = key(sortOf(tab), tab.host, kind);
    world.dismissals.set(name, (world.dismissals.get(name) ?? 0) + 1);
  }
  world.said.push(fill(STRINGS.said_not_now, { host: tab.host }));
  nextQuestion(world, tab);
}

// PL3: "Remove" in the panel forgets the answer and stops the use.
export function remove(world, id, kind) {
  const tab = world.tabs.get(id);
  storeOf(world, tab).delete(key(tab.host, kind));
  world.tabGrants.delete(key(tab.id, tab.host, kind));
  if (!tab.private) world.takenBack.delete(key(tab.host, kind));
  for (const other of world.tabs.values()) if (other.host === tab.host && other.private === tab.private) other.inUse.delete(kind);
  if (tab.blockedLabel) tab.blockedLabel = null;
}

// PI1: the page starts and stops using something. Starting is a request.
export function start(world, id, kinds) {
  const tab = world.tabs.get(id);
  const outcome = request(world, id, kinds);
  if (outcome.code !== "allowed") return outcome;
  for (const kind of kinds) {
    if (KINDS[kind].inUse) tab.inUse.add(kind);
    const entry = storeOf(world, tab).get(key(tab.host, kind));
    if (entry && !tab.private) entry.lastUse = world.today; // PU3
  }
  const live = kinds.filter((kind) => KINDS[kind].inUse);
  if (live.length) world.said.push(fill(STRINGS.said_start, { host: tab.host, what: joined(live, { capital: false }) }));
  return outcome;
}

// PI6: "Stop" ends the use, ends "Allow this time", and makes a new start
// wait for a new click or key press.
export function stop(world, id) {
  const tab = world.tabs.get(id);
  const kinds = [...tab.inUse];
  for (const kind of kinds) {
    world.tabGrants.delete(key(tab.id, tab.host, kind));
    tab.stopped.add(kind);
  }
  tab.inUse.clear();
  tab.gestureAt = null;
  world.said.push(fill(STRINGS.said_stopped, { host: tab.host, what: joined(kinds, { capital: false }) }));
  return kinds;
}

// ---------- PU1 to PU5: taking back what is not used ----------

export function days(world, count) {
  world.today = dateOf(dayOf(world.today) + count * DAY);
  return takeBack(world);
}

export function takeBack(world) {
  const taken = [];
  for (const [name, entry] of world.kept) {
    if (entry.answer !== "always") continue; // PU1: "Block" is never taken back
    if (dayOf(world.today) - dayOf(entry.lastUse) >= TAKE_BACK_WEEKS * 7 * DAY) {
      world.kept.delete(name);
      world.takenBack.set(name, world.today);
      taken.push(name);
    }
  }
  return taken;
}

// ---------- PL1 to PL5: the rows in the site button's panel ----------

export function rows(world, id) {
  const tab = world.tabs.get(id);
  const list = [];
  for (const kind of KIND_ORDER) {
    const what = STRINGS[`row_${kind}`];
    const state = remembered(world, tab, kind);
    if (tab.inUse.has(kind)) list.push([what, STRINGS.state_in_use, STRINGS.stop]);
    else if (state) list.push([what, STRINGS[`state_${state}`], STRINGS.btn_remove]);
    else if (tab.asked.has(kind)) list.push([what, STRINGS.state_asked, STRINGS.btn_show]);
    else if (!tab.private && world.takenBack.has(key(tab.host, kind)))
      list.push([what, fill(STRINGS.state_taken_back, { weeks: TAKE_BACK_WEEKS }), STRINGS.btn_show]);
  }
  return list;
}

// ---------- PI2, PI8, PQ5: what stands beside the site button ----------

// page is a page of the site button's model: { address, tls, siteKey, count }.
// width is "wide", "narrow" or "narrowest".
export function beside({ page, settings = {}, inUse = [], question: asked = null, blocked = null, width = "wide" }) {
  const own = siteButton(page, settings);
  const parts = [];
  if (own.number) parts.push(own.number);
  if (own.label) parts.push(own.label);
  let mark = null;
  if (inUse.length) {
    mark = width === "narrowest" ? STRINGS.mark_short : fill(STRINGS.mark_in_use, { what: joined(inUse) });
    parts.push(`${mark} [${STRINGS.stop}]`);
  }
  let label = null;
  if (asked) label = width === "wide" ? STRINGS[`q_label_${formOf(asked)}`] : null; // PI8: dropped first
  else if (blocked) label = width === "wide" ? fill(STRINGS.blocked_label, { what: FORM_WHAT[formOf(blocked)] }) : STRINGS.blocked_short;
  if (label) parts.push(label);
  // SA1 of the site button, with what this document adds to the description.
  const description = [own.description];
  if (inUse.length) description.push(`${fill(STRINGS.mark_in_use, { what: joined(inUse) })}.`);
  if (blocked) description.push(`${fill(STRINGS.blocked_label, { what: FORM_WHAT[formOf(blocked)] })}.`);
  return { shape: own.form, parts, mark, label, description: description.join(" ") };
}

// PI3: the tab's name for assistive tools.
export const tabName = (title, inUse) =>
  inUse.length
    ? fill(STRINGS.tab_mark, { title, mark: fill(STRINGS.mark_in_use, { what: joined(inUse) }).toLowerCase() })
    : title;

// ---------- PM1: what a protection mode changes ----------

// Every default of this document, and its value in each mode. A mode gives
// values to four settings of the first-run screen's specification and to
// nothing here, so the two columns are the same.
export const DEFAULTS = [
  ["`permissions.location`", "What a site that wants the location gets with no answer remembered", "`ask`"],
  ["`permissions.camera`", "The same, for the camera", "`ask`"],
  ["`permissions.microphone`", "The same, for the microphone", "`ask`"],
  ["`permissions.notifications`", "The same, for notifications", "`ask`"],
  ["`permissions.clipboard_read`", "The same, for reading the clipboard", "`ask`"],
  ["`permissions.take_back_after_weeks`", "How long an \"Always allow\" may go unused before it is taken back", `\`${TAKE_BACK_WEEKS}\``],
  ["The three answers", "Which answers a question offers, and in which order", "Block, Allow this time, Always allow"],
  ["The answer that is chosen in advance", "Which answer has focus or is marked when the question opens", "none"],
  ["A click or key press first", "Whether a question needs one", "always"],
  ["The mark while something is in use", "Whether it is shown", "always"],
];

export const defaultFor = (row, mode) => (MODES.includes(mode) ? row[2] : undefined);

// ---------- PK1 to PK9: the question as a machine that takes one key ----------

const ANSWERS = ["Block", "Allow this time", "Always allow"];
const ALLOWING = new Set(["Allow this time", "Always allow"]);
const WHICH = { Block: "blocked", "Allow this time": "allowed this time", "Always allow": "always allowed" };
const IN_QUESTION = (place) => place.startsWith("question");

export function beginQuestion({ focus = "the page" } = {}) {
  return {
    open: true,
    focus, // "the page", "the address field", "the site button", "question: the sentence", "question: Block" ...
    before: null, // where focus was before it went into the question
    at: 0,
    shownAt: 0,
    outcome: null, // how the question ended
    remembered: "nothing",
    pageGot: [],
    dropped: 0,
  };
}

function enter(state) {
  if (!IN_QUESTION(state.focus)) state.before = state.focus;
  state.focus = "question: the sentence"; // PK3
}

function close(state, outcome, remembered) {
  state.open = false;
  state.outcome = outcome;
  state.remembered = remembered;
  if (IN_QUESTION(state.focus)) state.focus = state.before ?? "the page"; // PK7
}

function choose(state, name) {
  if (ALLOWING.has(name) && state.at - state.shownAt < GUARD_MS) {
    // PQ10: too soon. The press is dropped and the half second starts again.
    state.dropped += 1;
    state.shownAt = state.at;
    return;
  }
  close(state, `answered: ${name}`, WHICH[name]);
}

// One step: a key, or a click written "click: <where>". after is the time
// since the step before, in milliseconds.
export function press(state, step, after = 700) {
  state.at += after;
  const inQuestion = state.open && IN_QUESTION(state.focus);
  if (step.startsWith("click: ")) {
    const where = step.slice("click: ".length);
    if (ANSWERS.includes(where)) {
      if (state.open) choose(state, where);
    } else if (where === "the page") {
      state.pageGot.push("a click"); // PK9: the click is passed on
      if (state.open && state.at - state.shownAt >= GUARD_MS) close(state, "closed without an answer", "nothing");
      state.focus = "the page";
    } else if (where === "the site button" || where === "the label") {
      if (state.open) enter(state); // SP9 of the site button
    }
    return state;
  }
  switch (step) {
    case "F6": {
      // PK2: the page, the question, the toolbar, and round again.
      if (state.focus === "the page") {
        if (state.open) enter(state);
        else state.focus = "the address field";
      } else if (inQuestion) state.focus = "the address field";
      else state.focus = "the page";
      break;
    }
    case "Shift+F6": {
      if (state.focus === "the page") state.focus = "the address field";
      else if (inQuestion) state.focus = "the page";
      else if (state.open) enter(state);
      else state.focus = "the page";
      break;
    }
    case "Tab":
    case "Shift+Tab": {
      if (inQuestion) {
        // PK4: the three answers, round and round; the sentence is not in the round.
        const index = ANSWERS.indexOf(state.focus.slice("question: ".length));
        const step1 = step === "Tab" ? 1 : -1;
        const next = index === -1 ? (step === "Tab" ? 0 : ANSWERS.length - 1) : (index + step1 + ANSWERS.length) % ANSWERS.length;
        state.focus = `question: ${ANSWERS[next]}`;
      } else if (state.focus === "the page") state.pageGot.push(step);
      else if (state.focus === "the address field" && step === "Shift+Tab") state.focus = "the site button";
      else if (state.focus === "the site button" && step === "Tab") state.focus = "the address field";
      break;
    }
    case "Enter":
    case "Space": {
      if (inQuestion) {
        const name = state.focus.slice("question: ".length);
        if (ANSWERS.includes(name)) choose(state, name);
        // On the sentence, Enter and Space do nothing (PK3).
      } else if (state.focus === "the site button") {
        if (state.open) enter(state); // SP9 of the site button
      } else if (state.focus === "the page") state.pageGot.push(step);
      break;
    }
    case "Escape": {
      if (inQuestion) close(state, "closed without an answer", "nothing"); // PK6
      else if (state.focus === "the page") state.pageGot.push(step);
      break;
    }
    default:
      // Any other key: typing.
      if (state.focus === "the page") state.pageGot.push(step);
  }
  return state;
}

export function run(steps, start = {}) {
  const state = beginQuestion(start);
  for (const step of steps) {
    if (Array.isArray(step)) press(state, step[0], step[1]);
    else press(state, step);
  }
  return state;
}
