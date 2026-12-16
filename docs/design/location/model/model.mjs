// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A small model of where a position comes from (docs/design/location.md).
// It is a throwaway: it is not part of the browser, and nothing depends on it.
// Each part is marked with the rules of the document that it carries out.

// ---------------------------------------------------------------------------
// The kinds of source (section 4). "owner" marks what the makers could not do without sending or
// receiving location data, or without an agreement with a provider: it is the owner's to approve.

export const SOURCES = [
  {
    id: "place",
    name: "A place the person chose",
    finds: "Nobody. The browser reads the place from its own settings",
    person: "Chooses a place once, in Settings: a town from a list in the build, or coordinates typed in",
    makers: "Nothing",
    owner: false,
    offered: true,
    usual: true, // LO2
  },
  {
    id: "system",
    name: "The system's location service",
    finds: "The system: on Windows its location service, on Linux GeoClue",
    person: "Turns it on in Settings; the system's own settings must allow it as well",
    makers: "Nothing",
    owner: false,
    offered: true,
    usual: false, // LS1
  },
  {
    id: "network",
    name: "A network location service that the browser asks itself",
    finds: "A provider that the makers chose",
    person: "Nothing",
    makers: "An agreement with the provider, or its leave, and a fourth request of the browser's own",
    owner: true,
    offered: false, // LN1
    usual: false,
  },
  {
    id: "address",
    name: "A lookup of the internet address alone, by the browser itself",
    finds: "A provider that the makers chose",
    person: "Nothing",
    makers: "The provider's terms, and a fourth request of the browser's own",
    owner: true,
    offered: false, // LN1
    usual: false,
  },
];

export const SYSTEMS = ["windows", "linux"];
export const SYSTEM_NAME = { windows: "Windows", linux: "This computer's location service" };

export const usualSource = () => SOURCES.filter((source) => source.usual);
export const isOffered = (id) => SOURCES.some((source) => source.id === id && source.offered);

// ---------------------------------------------------------------------------
// The place (LP1 to LP6).

export const LIST_ACCURACY = 10000; // LP4: metres, for a town from the list
export const LEAST_ACCURACY = 100; // LP4: metres; nothing typed claims to be closer than this
export const KEPT_DECIMALS = 3; // LP2: no more decimals of what is typed are kept, or told
const METRES_IN_A_DEGREE = 111320;

// LP2: two numbers with a dot for the decimals, the latitude first. Between them a comma and at
// least one space, or spaces alone. Anything else is refused whole; nothing is guessed.
export function parseCoordinates(text) {
  const match = /^ *(-?\d{1,3}(?:\.(\d+))?)(?:, +| +)(-?\d{1,3}(?:\.(\d+))?) *$/.exec(text);
  if (!match) return { ok: false, why: "not two numbers in the form shown" };
  const first = apart(match[1], match[2]);
  const second = apart(match[3], match[4]);
  if (beyond(first, 90)) return { ok: false, why: "the latitude is beyond 90" };
  if (beyond(second, 180)) return { ok: false, why: "the longitude is beyond 180" };
  return { ok: true, numbers: [first, second] };
}

// A number as it was typed, taken apart: its sign, its whole part and the figures of its decimals.
// The figures are worked with as they were typed, not as a binary fraction, so that 89.9995 and
// 179.9995 are rounded alike, and a number that is a hair beyond 90 is beyond it.
const apart = (written, decimals = "") => ({ negative: written.startsWith("-"), whole: Number(written.replace(/^[-+]/, "").split(".")[0]), decimals });
const beyond = (number, limit) => number.whole > limit || (number.whole === limit && /[1-9]/.test(number.decimals));

// LP4: a typed place is as exact as its last decimal: half a step of that decimal, both ways, as a
// distance on the ground, and never closer than LEAST_ACCURACY.
export function accuracyOfTyped(decimals) {
  return Math.max(LEAST_ACCURACY, Math.ceil(0.5 * 10 ** -decimals * METRES_IN_A_DEGREE * Math.SQRT2));
}

// A place from the list of towns in the build: its name and its point, as the list has them.
export const fromList = (name, latitude, longitude) => ({ kind: "list", name, latitude, longitude });

// LP2: what is typed beyond the third decimal is rounded away, a 5 going away from nought.
const kept = (number) => {
  let thousandths = number.whole * 1000 + Number(number.decimals.slice(0, KEPT_DECIMALS).padEnd(KEPT_DECIMALS, "0"));
  if (number.decimals[KEPT_DECIMALS] >= "5") thousandths += 1;
  const value = thousandths / 1000;
  return number.negative && value !== 0 ? -value : value; // never "-0"
};
const places = (number) => Math.min(number.decimals.length, KEPT_DECIMALS);
const written = (number) => kept(number).toFixed(places(number));

// LP2: a place typed as coordinates keeps at most three decimals of each number, and its name is
// the two numbers as they are kept. The coarser of the two decides how accurate it is (LP4).
export function typed(text) {
  const parsed = parseCoordinates(text);
  if (!parsed.ok) return null;
  const [first, second] = parsed.numbers;
  return {
    kind: "typed",
    name: `${written(first)}, ${written(second)}`,
    latitude: kept(first),
    longitude: kept(second),
    decimals: Math.min(places(first), places(second)),
  };
}

// LQ1: a place as the question shows it. Two bare numbers in a sentence say nothing of which is
// which, so the question names them.
export const inWords = (place) => (place.kind === "typed" ? `latitude ${place.name.split(", ")[0]}, longitude ${place.name.split(", ")[1]}` : place.name);

export const accuracyOf = (place) => (place.kind === "list" ? LIST_ACCURACY : accuracyOfTyped(place.decimals));

// ---------------------------------------------------------------------------
// What a site that is allowed is told (LP3, LP5, LO3, LO4, LS4), and what leaves the computer.

const NONE = (why) => ({ ok: false, error: "position unavailable", why });

// `settings`: { source, place }. `system`: { name, serviceOn, signedIn }, where serviceOn says
// whether the system's own settings let this program use its location service.
export function told(settings, system) {
  if (!isOffered(settings.source)) return NONE("this source is not offered"); // LN1
  if (settings.source === "place") {
    if (!settings.place) return NONE("no place has been chosen"); // LP5
    const { latitude, longitude } = settings.place;
    return { ok: true, by: "place", latitude, longitude, accuracy: accuracyOf(settings.place), altitude: null, heading: null, speed: null };
  }
  // LO4: no source stands in for another. A place that is set is not used here.
  if (!system.serviceOn) return NONE(`${SYSTEM_NAME[system.name]} does not let this program use the location`); // LS4
  return { ok: true, by: "system", latitude: "what the system answers", longitude: "what the system answers", accuracy: "what the system answers" };
}

// What leaves the computer in finding a position: who sends it, who gets it, and a sentence.
// An empty list means nothing.
export function leaves(settings, system) {
  if (settings.source === "place") return []; // LO2
  if (settings.source === "system") {
    if (!system.serviceOn) return []; // LS4
    if (system.name === "windows") {
      const out = [{ sender: "Windows", party: "Microsoft", says: "Microsoft says that the computer sends location information, nearby Wi-Fi networks and routers, mobile masts and the internet address to Microsoft" }];
      if (system.signedIn) out.push({ sender: "Windows", party: "Microsoft account", says: "Microsoft says that the last known location is saved to the cloud, for the Microsoft account that the person is signed in with" });
      return out;
    }
    return [{ sender: "GeoClue", party: "services on the internet", says: "GeoClue may ask one or more services on the internet, which the computer's set-up names" }];
  }
  if (settings.source === "network") return [{ sender: "The browser", party: "the provider", says: "The browser sends what identifies the Wi-Fi networks and mobile masts nearby, and its internet address, to the provider" }];
  return [{ sender: "The browser", party: "the provider", says: "The browser asks the provider, which sees its internet address" }];
}

// LO5: an allowing answer for the location holds for the source it was given under. "Block" holds
// whatever the source is. Anything that is not one of the three answers allows nothing.
export function answerHolds(answer, settings) {
  if (answer.kind === "block") return true;
  if (answer.kind !== "always" && answer.kind !== "this time") return false;
  return isOffered(settings.source) && answer.source === settings.source;
}

// LP3: a page that watches is told when it starts, and again when it is on screen after what it
// would be told has changed. `watch` is { source, last }: the source it began under, and what it
// was told last, as text. LO5: when the source is changed the watch has ended, as after "Stop".
export function startWatch(settings, system) {
  const answer = told(settings, system);
  return { watch: { source: settings.source, last: JSON.stringify(answer) }, tell: answer };
}
export function onScreen(watch, settings, system) {
  if (!watch || watch.source !== settings.source) return { watch: null, tell: null };
  const answer = told(settings, system);
  const now = JSON.stringify(answer);
  if (now === watch.last) return { watch, tell: null };
  return { watch: { source: watch.source, last: now }, tell: answer };
}

// ---------------------------------------------------------------------------
// Every word (section 6.2). The first two are the window's own already.

export const STRINGS = [
  ["q_label_location", "Use your location?", "Unchanged: the label of the question"],
  ["q_sentence_location", "{host} wants to know your location.", "Unchanged: the question, first line"],
  ["q_more_location_place", "It will be told the place you chose: {place}. You can change the place in Settings.", "The question, second line, when a place is set (LQ1)"],
  ["q_more_location_none", "You have not chosen a place yet. If you allow this, it will be told that your location is not known, until you choose a place in Settings.", "The question, second line, when no place is set (LQ2)"],
  ["no_place_label", "No place chosen", "The label beside the site button, and the state in the row of the panel (LQ3); in Settings, where the place's name would stand"],
  ["no_place_button", "Choose a place", "The button of that row; it opens Settings at the place (LQ3)"],
  ["set_source_name", "Where your location comes from", "Settings, the name of the setting"],
  ["set_source_place", "A place you choose", "Settings, the usual value"],
  ["set_source_system", "This computer's location service", "Settings, the other value"],
  ["set_place_name", "Your place", "Settings, the name of the place"],
  ["set_place_says", "What sites that you allow are told when they ask for your location. Nothing is sent to find it.", "Settings, under the name of the place"],
  ["place_field", "Town, or coordinates", "Settings, the name of the field"],
  ["place_none_found", "No town of that name is in the list. You can type coordinates instead. For example: 61.498, 23.761", "Under the field, when nothing in the list fits"],
  ["place_bad", "This cannot be read as coordinates. Type the latitude, a comma and a space, then the longitude, with dots for the decimals. For example: 61.498, 23.761", "Under the field, when numbers were typed that cannot be read (LP2)"],
  ["place_beyond", "The latitude comes first and lies between -90 and 90. The longitude lies between -180 and 180.", "Under the field, when a number is beyond those (LP2)"],
  ["set_leaves_place", "Nothing is sent to find your location. A site you allow is told where the place is, and nothing else.", "Settings, what leaves the computer with the usual value"],
  ["q_more_location_windows", "Windows will be asked where this computer is. Microsoft says that while its location service is on, this computer sends location information, nearby Wi-Fi networks and your internet address to Microsoft.", "The question, second line, with the system's service on Windows (LS2)"],
  ["q_more_location_linux", "This computer's location service will be asked where it is. It may ask services on the internet to do that; which ones is set on this computer.", "The same on Linux (LS2)"],
  ["set_leaves_windows", "The browser sends nothing itself. Windows finds the position. Microsoft says that while its location service is on, this computer sends location information, nearby Wi-Fi networks and routers, mobile masts and your internet address to Microsoft, after removing what identifies you or the computer, and that this may be shared with the providers of location services that Microsoft works with. Microsoft also says that when a program uses the location and you are signed in with a Microsoft account, your last known location is saved to the cloud.", "Settings, what leaves the computer with the system's service on Windows (LS2)"],
  ["set_leaves_linux", "The browser sends nothing itself. This computer's location service finds the position. It may ask one or more services on the internet to do that; which ones is set on this computer, not in the browser.", "The same on Linux (LS2)"],
  ["sys_refused", "{system} does not let this program use the location.", "The panel, when the system refuses (LS4)"],
  ["sys_open_settings", "Open Windows settings", "The button beside it, on Windows (LS4)"],
];

export const text = (id) => {
  const found = STRINGS.find(([name]) => name === id);
  if (!found) throw new Error(`there is no string "${id}"`);
  return found[1];
};
const fill = (id, values) => text(id).replace(/\{(\w+)\}/g, (_, key) => values[key]);

// LQ1, LQ2, LS2: the lines of the question, in order. The answers and the last line are those of
// the specification of permission prompts, and are not repeated in STRINGS.
export const ANSWERS = ["Block", "Allow this time", "Always allow"];
export const LAST_LINE = "You can change your answer later, in Site information.";

export function question(settings, system, host) {
  let second;
  if (settings.source === "place") second = settings.place ? fill("q_more_location_place", { place: inWords(settings.place) }) : text("q_more_location_none");
  else second = text(system.name === "windows" ? "q_more_location_windows" : "q_more_location_linux");
  return { label: text("q_label_location"), lines: [fill("q_sentence_location", { host }), second], answers: ANSWERS, last: LAST_LINE };
}

// LQ3: the label beside the site button after a site that is allowed asked and was told that no
// position is available for want of a place. `request`: { allowed }.
export function label(settings, system, request) {
  if (request.allowed !== true) return null;
  const answer = told(settings, system);
  return !answer.ok && answer.why === "no place has been chosen" ? text("no_place_label") : null;
}

// LS4: what the panel says when the system refuses.
export function refusal(settings, system) {
  const answer = told(settings, system);
  if (settings.source !== "system" || answer.ok) return null;
  return { says: fill("sys_refused", { system: SYSTEM_NAME[system.name] }), button: system.name === "windows" ? text("sys_open_settings") : null };
}

// ---------------------------------------------------------------------------
// Drawings (section 6.1): made from the strings, so that the words there are the words here.

const WIDTH = 56;

export function wrap(line) {
  const out = [];
  let row = "";
  // A word that is longer than a row is cut into rows.
  const words = line.split(" ").flatMap((word) => (word.length > WIDTH ? word.match(new RegExp(`.{1,${WIDTH}}`, "g")) : [word]));
  for (const word of words) {
    if (row && (row + " " + word).length > WIDTH) {
      out.push(row);
      row = word;
    } else row = row ? row + " " + word : word;
  }
  out.push(row);
  return out;
}

const box = (rows) => [`  +${"-".repeat(WIDTH + 2)}+`, ...rows.map((row) => `  | ${row.padEnd(WIDTH)} |`), `  +${"-".repeat(WIDTH + 2)}+`];
const spread = (parts) => {
  const gap = WIDTH - parts.reduce((sum, part) => sum + part.length, 0);
  return parts.join(" ".repeat(Math.floor(gap / (parts.length - 1)))).padEnd(WIDTH);
};

export function drawQuestion(asked, address) {
  const rows = [...asked.lines.flatMap(wrap), "", spread(asked.answers.map((answer) => `[ ${answer} ]`)), "", ...wrap(asked.last)];
  return [` (S) ${asked.label}   ${address}`, ...box(rows)].join("\n");
}

export const drawLabel = (shown, address) => (shown ? ` (S) ${shown}   ${address}` : ` (S)   ${address}`);
