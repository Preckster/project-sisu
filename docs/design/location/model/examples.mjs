// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Prints the tables and the drawings of docs/design/location.md, each under "== Section ... ==",
// and ends with the model's own checks. There are two kinds of check.
//
// 1. What is expected is written here a second time, and is not taken from the model: a figure,
//    a sentence or a rounding that the model gets wrong is then a difference, not an agreement of
//    the model with itself.
// 2. Everything that is printed is compared with expected.txt, which holds what a run that
//    passes prints, its last line too. That comparison knows only that
//    something changed, not whether the change is right: when it fails, read the difference, and
//    if the change is meant, run `node examples.mjs --write` and read expected.txt again.

import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
  SOURCES,
  STRINGS,
  SYSTEMS,
  accuracyOf,
  accuracyOfTyped,
  answerHolds,
  drawLabel,
  drawQuestion,
  fromList,
  label,
  leaves,
  onScreen,
  parseCoordinates,
  question,
  refusal,
  startWatch,
  text,
  told,
  typed,
  usualSource,
} from "./model.mjs";

const problems = [];
// `problem` is the sentence, or a function that makes it, so that it is made only when needed.
const check = (holds, problem) => {
  if (!holds) problems.push(typeof problem === "function" ? problem() : problem);
};
// The same in every part: -0 is not 0, NaN is not null, and an absent part is not a part.
const same = (a, b) => {
  if (Object.is(a, b)) return true;
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null || Array.isArray(a) !== Array.isArray(b)) return false;
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((key) => Object.hasOwn(b, key) && same(a[key], b[key]));
};
const printed = [];
const say = (line) => {
  printed.push(line);
  console.log(line);
};
const section = (name) => say(`\n== ${name} ==`);
const table = (head) => {
  say(`| ${head.join(" | ")} |`);
  say(`| ${head.map(() => "---").join(" | ")} |`);
};
const row = (...cells) => say(`| ${cells.join(" | ")} |`);

// ---------------------------------------------------------------------------
// What is expected, written a second time.

const HOST = "example.org";
const ADDRESS = "example.org/guide/start";
const EXPECT_ACCURACY = [78716, 7872, 788, 100]; // metres, by the decimals kept: none, one, two, three
const EXPECT_LIST_ACCURACY = 10000;
const EXPECT_NAME = { windows: "Windows", linux: "This computer's location service" };
const EXPECT_ANSWERS = ["Block", "Allow this time", "Always allow"];
const EXPECT_LAST = "You can change your answer later, in Site information.";
const EXPECT_SECOND = {
  place: (words) => `It will be told the place you chose: ${words}. You can change the place in Settings.`,
  none: "You have not chosen a place yet. If you allow this, it will be told that your location is not known, until you choose a place in Settings.",
  windows: "Windows will be asked where this computer is. Microsoft says that while its location service is on, this computer sends location information, nearby Wi-Fi networks and your internet address to Microsoft.",
  linux: "This computer's location service will be asked where it is. It may ask services on the internet to do that; which ones is set on this computer.",
};
const EXPECT_SENT = {
  windows: { sender: "Windows", party: "Microsoft", says: "Microsoft says that the computer sends location information, nearby Wi-Fi networks and routers, mobile masts and the internet address to Microsoft" },
  account: { sender: "Windows", party: "Microsoft account", says: "Microsoft says that the last known location is saved to the cloud, for the Microsoft account that the person is signed in with" },
  linux: { sender: "GeoClue", party: "services on the internet", says: "GeoClue may ask one or more services on the internet, which the computer's set-up names" },
  network: { sender: "The browser", party: "the provider", says: "The browser sends what identifies the Wi-Fi networks and mobile masts nearby, and its internet address, to the provider" },
  address: { sender: "The browser", party: "the provider", says: "The browser asks the provider, which sees its internet address" },
};
const EXPECT_UNKNOWN = (why) => ({ ok: false, error: "position unavailable", why });
const EXPECT_POINT = ({ latitude, longitude, accuracy }) => ({ ok: true, by: "place", latitude, longitude, accuracy, altitude: null, heading: null, speed: null });
const EXPECT_SYSTEM = { ok: true, by: "system", latitude: "what the system answers", longitude: "what the system answers", accuracy: "what the system answers" };
const NAMES_OF_OTHERS = ["Windows", "Microsoft", "Google", "GeoClue", "Mozilla", "HERE", "Skyhook"];
const NOT_OFFERED = ["network", "address", "something else", "system2", "Place", "", undefined];

// Made-up values: the host, the address, and rounded figures for the towns named. The first four
// lie one in each quarter of the world; the fifth is on the equator, and the sixth on the line of
// Greenwich, with more decimals than a typed place keeps. They are not taken from a list of towns.
const TOWNS = [
  ["Tampere, Finland", 61.4978, 23.761],
  ["Reykjavik, Iceland", 64.1466, -21.9426],
  ["Cape Town, South Africa", -33.9249, 18.4241],
  ["Lima, Peru", -12.0464, -77.0428],
  ["Pontianak, Indonesia", 0, 109.3333],
  ["Greenwich, United Kingdom", 51.476852, 0],
].map(([name, latitude, longitude]) => ({ place: fromList(name, latitude, longitude), expect: { name, words: name, latitude, longitude, accuracy: EXPECT_LIST_ACCURACY } }));
const TOWN = TOWNS[0].place;

// What a number that was typed must be kept as, worked out from its figures in whole numbers,
// without the model's help: at most three decimals, a 5 in the fourth place going away from nought.
const keptFrom = (sign, whole, decimals) => {
  const places = Math.min(decimals.length, 3);
  const thousandths = (BigInt(whole + decimals.padEnd(4, "0").slice(0, 4)) + 5n) / 10n;
  const figures = thousandths.toString().padStart(4, "0");
  const value = Number(`${figures.slice(0, -3)}.${figures.slice(-3)}`);
  const negative = sign === "-" && value !== 0;
  const text = `${figures.slice(0, -3)}${places > 0 ? `.${figures.slice(-3, figures.length - 3 + places)}` : ""}`;
  return { value: negative ? -value : value, text: `${negative ? "-" : ""}${text}`, places };
};
const expectTyped = (first, second) => ({
  name: `${first.text}, ${second.text}`,
  words: `latitude ${first.text}, longitude ${second.text}`,
  latitude: first.value,
  longitude: second.value,
  accuracy: EXPECT_ACCURACY[Math.min(first.places, second.places)],
});

// Typed places, put together from their pieces.
const SIGNS = ["", "-"];
const WHOLE = { latitude: ["0", "7", "61", "89"], longitude: ["0", "5", "23", "124", "179"] };
const DECIMALS = ["", "4", "49", "497", "000", "4978", "4975", "4972", "0004", "0005", "9995", "49749", "497812345678901"];
const BETWEEN = [", ", " ", ",  ", "   "];
const numbers = (whole) => SIGNS.flatMap((sign) => whole.flatMap((figures) => DECIMALS.map((decimals) => ({ written: `${sign}${figures}${decimals ? `.${decimals}` : ""}`, kept: keptFrom(sign, figures, decimals) }))));
const TYPED_CASES = [];
for (const first of numbers(WHOLE.latitude)) for (const second of numbers(WHOLE.longitude)) for (const between of BETWEEN) TYPED_CASES.push({ input: `${first.written}${between}${second.written}`, expect: expectTyped(first.kept, second.kept) });

const MACHINES = SYSTEMS.flatMap((name) => [true, false].flatMap((serviceOn) => [true, false].map((signedIn) => ({ name, serviceOn, signedIn }))));
const windowsOn = { name: "windows", serviceOn: true, signedIn: false };
const linuxOn = { name: "linux", serviceOn: true, signedIn: false };
check(same(SYSTEMS, ["windows", "linux"]) && MACHINES.length === 8, "the systems swept are not Windows and Linux, each in four states");

const sentWords = (list) => (list.length === 0 ? "Nothing" : list.map((item) => item.says).join("; "));
const toldWords = (answer) => (answer.ok ? (answer.by === "place" ? `latitude ${answer.latitude}, longitude ${answer.longitude}, accurate to ${answer.accuracy} m; no height, direction or speed` : "what the system answers") : `that no position is available (${answer.why})`);

// ---------------------------------------------------------------------------
section("Section 4.4: the kinds of source, side by side");
table(["Source", "Who finds the position", "What leaves the computer to find it", "What the person has to do", "What the makers would need", "In this recommendation"]);
for (const source of SOURCES) {
  const sent =
    source.id === "system"
      ? `On Windows: ${sentWords(leaves({ source: "system" }, { ...windowsOn, signedIn: true }))}. On Linux: ${sentWords(leaves({ source: "system" }, linuxOn))}`
      : sentWords(leaves({ source: source.id, place: TOWN }, windowsOn));
  const place = source.usual ? "The usual value (LO2)" : source.offered ? "A choice, off until the person turns it on (LS1)" : "Not offered. **[owner]** (LN1)";
  row(source.name, source.finds, sent, source.person, source.makers, place);
}
check(same(SOURCES.map((source) => source.id), ["place", "system", "network", "address"]), "the kinds of source are not the four of section 4");
check(same(usualSource().map((source) => source.id), ["place"]), () => `the usual source is "${usualSource().map((source) => source.id).join()}", and must be the place alone (LO2)`);
check(same(SOURCES.filter((source) => source.offered).map((source) => source.id), ["place", "system"]), "what is offered is not the place and the system's service (LO1, LN1)");
check(same(SOURCES.filter((source) => source.owner).map((source) => source.id), ["network", "address"]), "what needs the owner's approval is not the two sources that the browser would ask itself (LN1)");
for (const source of SOURCES) {
  check(!(source.owner && (source.offered || source.usual)), `${source.id} needs the owner's approval and is offered all the same (LN1)`);
  check(source.owner === (source.makers !== "Nothing"), `${source.id}: what the makers would need and the mark for the owner disagree`);
}

// ---------------------------------------------------------------------------
section("Section 5.3: what a site is told");
table(["#", "The setting", "The system", "A site that is allowed is told", "What left the computer to find it"]);
const worked = [
  [{ source: "place", place: TOWN }, windowsOn, "Any"],
  [{ source: "place", place: typed("61.4978, 23.7610") }, windowsOn, "Any"],
  [{ source: "place", place: typed("-33.9, 18.42") }, linuxOn, "Any"],
  [{ source: "place", place: typed("61 24") }, linuxOn, "Any"],
  [{ source: "place", place: null }, windowsOn, "Any"],
  [{ source: "system", place: null }, { name: "windows", serviceOn: true, signedIn: false }, "Windows, its location service on, no Microsoft account"],
  [{ source: "system", place: null }, { name: "windows", serviceOn: true, signedIn: true }, "Windows, its location service on, signed in with a Microsoft account"],
  [{ source: "system", place: TOWN }, { name: "windows", serviceOn: false, signedIn: true }, "Windows, which does not let this program use the location"],
  [{ source: "system", place: null }, linuxOn, "Linux, GeoClue running"],
];
worked.forEach(([settings, system, systemWords], i) => {
  const setting = settings.source === "place" ? `A place: ${settings.place ? settings.place.name : "none chosen"}` : `The system's service${settings.place ? `; a place is also set (${settings.place.name})` : ""}`;
  row(i + 1, setting, systemWords, toldWords(told(settings, system)), sentWords(leaves(settings, system)));
});

// The sweep: every place on every system in every state of the system, under every source.
const PLACES = [{ place: null, expect: null }, ...TOWNS, ...TYPED_CASES.map(({ input, expect }) => ({ place: typed(input), expect, input }))];
let swept = 0;
let leftWithPlace = 0;
for (const { place, expect, input } of PLACES) {
  if (expect && !place) {
    check(false, `"${input}" was refused, and must be kept as ${expect.name} (LP2)`);
    continue;
  }
  for (const system of MACHINES) {
    swept += 1;
    const where = () => `${place ? place.name : "no place"}${input ? `, typed as "${input}"` : ""}, ${system.name}${system.serviceOn ? "" : ", refused"}${system.signedIn ? ", signed in" : ""}`;
    // The usual value.
    const settings = { source: "place", place };
    const sent = leaves(settings, system);
    if (sent.length > 0) leftWithPlace += 1;
    check(same(sent, []), () => `a chosen place sent something (${where()}) (LO2)`);
    const wanted = expect ? EXPECT_POINT(expect) : EXPECT_UNKNOWN("no place has been chosen");
    check(same(told(settings, system), wanted), () => `with a place chosen a site is not told the point and its accuracy, and nothing else (${where()}) (LP2, LP3, LP4, LP5, LO3)`);
    if (place) check(place.name === expect.name, () => `the place is shown as "${place.name}", not as "${expect.name}" (LP2)`);
    if (!place) check(same(told({ source: "place" }, system), wanted), () => `settings that hold no place at all are not told as no place (${where()}) (LP5)`);
    // The system's service, with the same place set or not.
    const other = { source: "system", place };
    const wantedOther = system.serviceOn ? EXPECT_SYSTEM : EXPECT_UNKNOWN(`${EXPECT_NAME[system.name]} does not let this program use the location`);
    check(same(told(other, system), wantedOther), () => `with the system's service a site is not told what the system answers, or the place stood in (${where()}) (LO4, LS4)`);
    const wantedSent = !system.serviceOn ? [] : system.name === "windows" ? [EXPECT_SENT.windows, ...(system.signedIn ? [EXPECT_SENT.account] : [])] : [EXPECT_SENT.linux];
    check(same(leaves(other, system), wantedSent), () => `who sends what to whom with the system's service is not as section 4.1 says (${where()}) (LS3, LS4)`);
    // What is not offered gives nothing, shows no label, and speaks of no refusal.
    for (const id of NOT_OFFERED) {
      const neither = { source: id, place };
      check(same(told(neither, system), EXPECT_UNKNOWN("this source is not offered")), () => `a source that is not offered gave a position (${id}; ${where()}) (LN1)`);
      check(label(neither, system, { allowed: true }) === null && refusal(neither, system) === null, () => `a source that is not offered shows a label, or speaks of a refusal (${id}; ${where()})`);
    }
    check(same(leaves({ source: "network", place }, system), [EXPECT_SENT.network]) && same(leaves({ source: "address", place }, system), [EXPECT_SENT.address]), () => `what the two sources that are not offered would send is not as section 4.2 says (${where()})`);
    // The question, whole.
    const second = place ? EXPECT_SECOND.place(expect.words) : EXPECT_SECOND.none;
    check(same(question(settings, system, HOST), { label: "Use your location?", lines: [`${HOST} wants to know your location.`, second], answers: EXPECT_ANSWERS, last: EXPECT_LAST }), () => `the question for a place is not the one of section 6.1 (${where()}) (LQ1, LQ2)`);
    check(same(question(other, system, HOST), { label: "Use your location?", lines: [`${HOST} wants to know your location.`, EXPECT_SECOND[system.name]], answers: EXPECT_ANSWERS, last: EXPECT_LAST }), () => `the question for the system's service is not the one of section 6.3 (${where()}) (LS2)`);
    // The label, and what the panel says of a refusal.
    for (const request of [{ allowed: true }, { allowed: false }, {}, { allowed: "yes" }]) {
      check(label(settings, system, request) === (request.allowed === true && !place ? "No place chosen" : null), () => `the label "No place chosen" is shown or missing in the wrong state (${where()}) (LQ3)`);
      check(label(other, system, request) === null, () => `the label "No place chosen" is shown with the system's service (${where()}) (LQ3)`);
    }
    check(refusal(settings, system) === null, () => `the panel speaks of a refusal by the system with a place chosen (${where()}) (LS4)`);
    const wantedRefusal = system.serviceOn ? null : { says: `${EXPECT_NAME[system.name]} does not let this program use the location.`, button: system.name === "windows" ? "Open Windows settings" : null };
    check(same(refusal(other, system), wantedRefusal), () => `what the panel says when the system refuses is wrong (${where()}) (LS4)`);
  }
}
for (const quarter of [[1, 1], [1, -1], [-1, 1], [-1, -1]]) {
  for (const kind of ["list", "typed"]) check(PLACES.some(({ place }) => place && place.kind === kind && Math.sign(place.latitude) === quarter[0] && Math.sign(place.longitude) === quarter[1]), `the sweep lacks a place of the kind "${kind}" in one quarter of the world`);
}
for (const host of ["maps.example.org", "a.b.c.example.co.uk", "localhost", "xn--bcher-kva.example"]) check(question({ source: "place", place: TOWN }, windowsOn, host).lines[0] === `${host} wants to know your location.`, `the question does not name the host ${host} whole (LQ1)`);

// ---------------------------------------------------------------------------
section("Section 5.4: what may be typed");
table(["Typed", "Kept, and shown, as", "Accurate to"]);
// Each row: what is typed, and what is expected: [name, latitude, longitude, accuracy in metres], or the reason for which it is refused.
const WHY = { form: "not two numbers in the form shown", latitude: "the latitude is beyond 90", longitude: "the longitude is beyond 180" };
const typedRows = [
  ["61.4978, 23.7610", ["61.498, 23.761", 61.498, 23.761, 100]],
  ["61.4978 23.7610", ["61.498, 23.761", 61.498, 23.761, 100]],
  ["  61.497,  23.761  ", ["61.497, 23.761", 61.497, 23.761, 100]],
  ["61.50, 23.76", ["61.50, 23.76", 61.5, 23.76, 788]],
  ["61.5, 23.76", ["61.5, 23.76", 61.5, 23.76, 7872]],
  ["61.4978, 24", ["61.498, 24", 61.498, 24, 78716]],
  ["61 24", ["61, 24", 61, 24, 78716]],
  ["-33.9249, 18.4241", ["-33.925, 18.424", -33.925, 18.424, 100]],
  ["-12.05, -77.04", ["-12.05, -77.04", -12.05, -77.04, 788]],
  ["64.1, -21.9", ["64.1, -21.9", 64.1, -21.9, 7872]],
  ["061.5, 023.8", ["61.5, 23.8", 61.5, 23.8, 7872]],
  ["-0.0004, -0", ["0.000, 0", 0, 0, 78716]],
  ["5, -0.0004", ["5, 0.000", 5, 0, 78716]],
  ["0.0005, -0.0005", ["0.001, -0.001", 0.001, -0.001, 100]],
  ["61.4975, 23.7605", ["61.498, 23.761", 61.498, 23.761, 100]],
  ["90, 180", ["90, 180", 90, 180, 78716]],
  ["-90.000, -180.0", ["-90.000, -180.0", -90, -180, 7872]],
  ["89.9995, 179.9995", ["90.000, 180.000", 90, 180, 100]],
  ["90.1, 0", "latitude"],
  ["90.0004, 0", "latitude"],
  ["0, 180.5", "longitude"],
  ["0, -180.0004", "longitude"],
  ["-91 10", "latitude"],
  ["10 -181", "longitude"],
  ["91, 181", "latitude"],
  ["61,5", "form"],
  ["61,4978 23,7610", "form"],
  ["61,5, 23,8", "form"],
  ["-33,9 18,4", "form"],
  ["61.4978,23.7610", "form"],
  ["61.4978 , 23.7610", "form"],
  ["61.4978; 23.7610", "form"],
  ["61.4978\t23.7610", "form"],
  ["61.4978,\n23.7610", "form"],
  ["61.4978,\u00a023.7610", "form"],
  ["\u221261.4978, 23.7610", "form"],
  ["61.4978, 23.7610.", "form"],
  ["61.4978", "form"],
  ["61.4978, 23.7610, 100", "form"],
  ["61.4978 N, 23.7610 E", "form"],
  ["61°29'52\" 23°45'40\"", "form"],
  ["Tampere", "form"],
  ["", "form"],
];
const shown = (input) => `\`${input.replace(/\t/g, "(tab)").replace(/\n/g, "(new line)").replace(/\u00a0/g, "(no-break space)").replace(/\u2212/g, "(minus sign, U+2212)") || " "}\``;
for (const [input, expected] of typedRows) {
  const place = typed(input);
  const parsed = parseCoordinates(input);
  if (typeof expected === "string") {
    check(place === null && !parsed.ok && parsed.why === WHY[expected], `"${input}" was read as coordinates, or not refused because ${WHY[expected]} (LP2)`);
    row(shown(input), `Refused: ${parsed.ok ? "?" : parsed.why}`, "");
  } else {
    const answer = place && told({ source: "place", place }, windowsOn);
    check(place !== null && same([place.name, answer.latitude, answer.longitude, answer.accuracy], expected), `"${input}" was not kept as ${expected.join(" / ")} (LP2, LP4)`);
    row(shown(input), place ? `\`${place.name}\`` : "?", place ? `${accuracyOf(place)} m` : "?");
  }
}

// Every wrong form, in the first number and in the second; every wrong thing between them, before
// them and after them; and numbers beyond the edge, some by a hair.
const WRONG_NUMBERS = ["+61.5", "61.", ".5", "6e1", "61,5", "1234", "0061.5", "61.5N", "61.5°", "0x10", "6 1.5", "61..5", "--61.5", "\u221261.5", "६१", "٦١", "６１", "", "61.5.2", "1_0", "(61.5"];
const WRONG_BETWEEN = [",", ";", " , ", " ,", "\t", "\n", ", \n", "\t ", "/", " - ", ":", "  ,  ", ",,", ", ,", "\u00a0", ",\u00a0", "\u2009", " and "];
const WRONG_ENDS = { before: ["\t", "\n", "(", "x", ",", "\u00a0", "@"], after: ["\t", "\n", ")", ",", ".", " 5", ", 5", "\u00a0", " N", ";", " ,"] };
const WRONG_RANGE = { first: ["91", "90.1", "-90.001", "100", "-999", "90.0004", "-90.0000000000000000001", "90.00000000000000001"], second: ["181", "180.01", "-200", "999", "-180.5", "180.0004", "-180.0004", "180.00000000000000001"] };
const RIGHT = [["61.5", "23.8"], ["61", "5"], ["-33.9", "-18.4"]];
let refused = 0;
const mustRefuse = (input, why) => {
  refused += 1;
  const parsed = parseCoordinates(input);
  check(!parsed.ok && typed(input) === null && parsed.why === WHY[why], () => `"${input}" was read as coordinates, or not refused because ${WHY[why]} (LP2)`);
};
for (const wrong of WRONG_NUMBERS) {
  for (const between of [", ", " "]) {
    mustRefuse(`${wrong}${between}23.8`, "form");
    mustRefuse(`61.5${between}${wrong}`, "form");
  }
}
for (const between of WRONG_BETWEEN) for (const [first, second] of RIGHT) mustRefuse(`${first}${between}${second}`, "form");
for (const [first, second] of RIGHT) {
  for (const before of WRONG_ENDS.before) mustRefuse(`${before}${first}, ${second}`, "form");
  for (const after of WRONG_ENDS.after) mustRefuse(`${first}, ${second}${after}`, "form");
}
for (const wrong of WRONG_RANGE.first) for (const between of [", ", " "]) mustRefuse(`${wrong}${between}23.8`, "latitude");
for (const wrong of WRONG_RANGE.second) for (const between of [", ", " "]) mustRefuse(`61.5${between}${wrong}`, "longitude");
for (const first of WRONG_RANGE.first) for (const second of WRONG_RANGE.second) mustRefuse(`${first}, ${second}`, "latitude");
let spaces = 0;
for (let n = 1; n <= 12; n += 1) {
  for (const input of [`61.5,${" ".repeat(n)}23.8`, `61.5${" ".repeat(n)}23.8`, `${" ".repeat(n)}61.5, 23.8${" ".repeat(n)}`]) {
    spaces += 1;
    const place = typed(input);
    check(place !== null && same([place.name, place.latitude, place.longitude], ["61.5, 23.8", 61.5, 23.8]), () => `"${input}" was refused, or kept as something else than 61.5, 23.8 (LP2)`);
  }
}
for (const edge of ["90, 180", "-90, -180", "90.000 180.0", "-90.0, 180", "90.0000000000, -180.0000000000"]) check(typed(edge) !== null, `"${edge}" was refused, and is on the edge, not beyond it (LP2)`);

for (let decimals = 0; decimals < 20; decimals += 1) check(accuracyOfTyped(decimals) === EXPECT_ACCURACY[Math.min(decimals, 3)], `${decimals} decimals are not accurate to ${EXPECT_ACCURACY[Math.min(decimals, 3)]} m (LP4)`);
check(EXPECT_ACCURACY.every((metres, i) => metres === Math.max(100, Math.ceil((0.5 / 10 ** i) * 111320 * Math.SQRT2))), "the four figures expected are not half a step of the last decimal, and at least 100 m");
for (const { place } of TOWNS) check(accuracyOf(place) === EXPECT_LIST_ACCURACY, `${place.name} is not accurate to 10 km (LP4)`);
for (const { place } of PLACES) {
  if (!place || place.kind !== "typed") continue;
  check(/^-?\d+(\.\d{1,3})?, -?\d+(\.\d{1,3})?$/.test(place.name) && [place.latitude, place.longitude].every((value) => Number.isFinite(value) && String(value).replace(/^-?\d+\.?/, "").length <= 3), () => `"${place.name}" keeps more than three decimals, or is not a number (LP2)`);
}

// ---------------------------------------------------------------------------
section("Section 5.5: a page that watches, and an answer given under another source");
table(["#", "What happens", "The page is told"]);
// A run: a list of [what happens, the settings after it, the event]. The event is "start", "screen"
// (the page is on screen, after having been behind or not) or "behind" (nothing can reach it).
// What the page must be told is worked out here, from what a site must be told under those
// settings and from what the page was told last: nothing, unless that has changed; and nothing
// ever again once the source has been changed (LO5).
const expectUnder = ({ source, at }, system) => (source === "place" ? (at ? EXPECT_POINT(at.expect) : EXPECT_UNKNOWN("no place has been chosen")) : system.serviceOn ? EXPECT_SYSTEM : EXPECT_UNKNOWN(`${EXPECT_NAME[system.name]} does not let this program use the location`));
const runWatch = (name, run, system, print) => {
  let watch = null;
  let last = null;
  let began = null;
  let ended = false;
  run.forEach(([what, state, event], i) => {
    const settings = { source: state.source, place: state.at ? state.at.place : null };
    let tell = null;
    let wanted = null;
    if (event === "start") {
      ({ watch, tell } = startWatch(settings, system));
      wanted = expectUnder(state, system);
      began = state.source;
    } else if (event === "screen") {
      ({ watch, tell } = onScreen(watch, settings, system));
      if (state.source !== began) ended = true;
      if (!ended && !same(expectUnder(state, system), last)) wanted = expectUnder(state, system);
    }
    if (wanted) last = wanted;
    check(same(tell, wanted), () => `${name}, step ${i + 1}, ${system.name}${system.serviceOn ? "" : ", refused"}${system.signedIn ? ", signed in" : ""}: the page was told ${tell ? toldWords(tell) : "nothing"}, and must be told ${wanted ? toldWords(wanted) : "nothing"} (LP3, LO5)`);
    if (print) row(i + 1, what, tell ? toldWords(tell) : "Nothing");
  });
};
const made = (input, name, latitude, longitude, accuracy) => ({ place: typed(input), expect: { name, latitude, longitude, accuracy } });
const [TAMPERE, , , LIMA] = TOWNS;
const at = (town) => ({ source: "place", at: town });
const theTable = [
  ["A page starts to watch. The place is Tampere, Finland", at(TAMPERE), "start"],
  ["Its tab goes behind and comes to the front again", at(TAMPERE), "screen"],
  ["The person changes the place to Lima, Peru, in another window, while the tab is behind", at(LIMA), "behind"],
  ["The tab comes to the front", at(LIMA), "screen"],
  ["It comes to the front once more", at(LIMA), "screen"],
  ["The person removes the place while the page is on screen", at(null), "screen"],
  ["Nothing changes, and the tab comes to the front once more", at(null), "screen"],
  ["The person chooses Tampere, Finland again, and the page is on screen", at(TAMPERE), "screen"],
  ["The person changes where the location comes from to the system's service", { source: "system", at: TAMPERE }, "screen"],
  ["The person changes it back", at(TAMPERE), "screen"],
];
runWatch("the table", theTable, linuxOn, true);
const EAST = made("61.5, 24.8", "61.5, 24.8", 61.5, 24.8, 7872);
const WEST = made("61.5, 23.8", "61.5, 23.8", 61.5, 23.8, 7872);
const FINER = made("61.50, 23.80", "61.50, 23.80", 61.5, 23.8, 788);
const SOUTH = made("-61.5, 23.8", "-61.5, 23.8", -61.5, 23.8, 7872);
const RUNS = {
  "the table": theTable,
  "a place that moves due east and back": [["", at(WEST), "start"], ["", at(EAST), "screen"], ["", at(EAST), "screen"], ["", at(EAST), "screen"], ["", at(WEST), "screen"], ["", at(WEST), "screen"]],
  "a place whose accuracy alone changes": [["", at(WEST), "start"], ["", at(FINER), "screen"], ["", at(FINER), "screen"], ["", at(WEST), "screen"]],
  "a place that moves across the equator": [["", at(WEST), "start"], ["", at(SOUTH), "screen"], ["", at(SOUTH), "screen"]],
  "a watch that starts with no place": [["", at(null), "start"], ["", at(null), "screen"], ["", at(null), "screen"], ["", at(LIMA), "screen"], ["", at(LIMA), "screen"], ["", at(null), "screen"]],
  "a place changed twice while the tab is behind": [["", at(TAMPERE), "start"], ["", at(LIMA), "behind"], ["", at(TAMPERE), "behind"], ["", at(TAMPERE), "screen"], ["", at(WEST), "behind"], ["", at(WEST), "screen"]],
  "a watch that has ended, and a place changed after it": [["", at(TAMPERE), "start"], ["", { source: "system", at: TAMPERE }, "screen"], ["", at(LIMA), "screen"], ["", at(null), "screen"], ["", at(LIMA), "screen"]],
  "a watch under the system's service": [["", { source: "system", at: null }, "start"], ["", { source: "system", at: null }, "screen"], ["", { source: "system", at: TAMPERE }, "screen"], ["", at(TAMPERE), "screen"], ["", { source: "system", at: null }, "screen"]],
};
for (const [name, run] of Object.entries(RUNS)) for (const system of MACHINES) runWatch(name, run, system, false);
const stepsTried = Object.values(RUNS).reduce((sum, run) => sum + run.length, 0) * MACHINES.length;

say("");
table(["The answer that is remembered", "Given under", "The setting now", "Is it carried out?"]);
let answersTried = 0;
const WORDS = { always: "Always allow", "this time": "Allow this time", block: "Block" };
const NAMES = { place: "a place", system: "the system's service" };
for (const kind of ["always", "this time", "block", "", undefined, "allow", "Always allow", "blocked"]) {
  for (const given of ["place", "system", undefined, "network"]) {
    for (const now of ["place", "system", "network", undefined]) {
      for (const place of [TOWN, null]) {
        answersTried += 1;
        const holds = answerHolds({ kind, source: given }, { source: now, place });
        const wanted = kind === "block" || ((kind === "always" || kind === "this time") && given === now && (now === "place" || now === "system"));
        check(holds === wanted, () => `an answer "${kind}" given under ${given} is ${holds ? "" : "not "}carried out under ${now} (LO5)`);
        if (place && WORDS[kind] && NAMES[given] && NAMES[now]) row(WORDS[kind], NAMES[given], NAMES[now], holds ? "Yes" : "No: the site is asked again");
      }
    }
  }
}
check(answerHolds({ kind: "always" }, { source: "place", place: TOWN }) === false && answerHolds({ kind: "block" }, {}) === true, "an allowing answer with no source recorded is carried out, or a blocking one is not (LO5)");

// ---------------------------------------------------------------------------
// The drawings. Each is checked against the strings it was made from; that its rows are broken
// where they are is held by the comparison with expected.txt alone.
const LONG_HOST = "an-uncommonly-long-name-of-a-host-that-fills-more-than-one-row.example.org";
const LONG_TOWN = fromList("Llanfairpwllgwyngyllgogerychwyrndrobwllllantysiliogogogoch, United Kingdom", 53.2213, -4.2032);
const drawings = [
  ["Section 6.1, first drawing: a place is set", question({ source: "place", place: TOWN }, windowsOn, HOST), HOST, 2],
  ["Section 6.1, second drawing: no place is set", question({ source: "place", place: null }, windowsOn, HOST), HOST, 3],
  ["Section 6.3, drawing: the system's service on Windows", question({ source: "system", place: null }, windowsOn, HOST), HOST, 4],
  ["Not in the document: the system's service on Linux", question({ source: "system", place: TOWN }, linuxOn, "maps.example.org"), "maps.example.org", 3],
  ["Not in the document: typed coordinates", question({ source: "place", place: typed("-33.9249, 18.4241") }, linuxOn, HOST), HOST, 2],
  ["Not in the document: a long host and a long name", question({ source: "place", place: LONG_TOWN }, linuxOn, LONG_HOST), LONG_HOST, 4],
];
const inside = (drawing) => drawing.split("\n").slice(2, -1).map((line) => line.slice(4, -2).trimEnd());
for (const [name, asked, host, secondRows] of drawings) {
  section(name);
  const address = `${host}/guide/start`;
  const drawing = drawQuestion(asked, address);
  say(drawing);
  const lines = drawing.split("\n");
  const firstRows = host === LONG_HOST ? 2 : 1;
  check(lines[0] === ` (S) Use your location?   ${address}`, `${name}: the label is not the label of the question`);
  check(lines.length === 1 + 1 + firstRows + secondRows + 4 + 1 && lines.slice(1).every((line) => line.length === 62), `${name}: a row is missing, added, or does not fit the frame`);
  check(lines[1] === lines[lines.length - 1] && /^ {2}\+-{58}\+$/.test(lines[1]), `${name}: the frame is not closed`);
  check(lines.slice(2, -1).every((line) => /^ {2}\| (\S.*)? \|$/.test(line) || /^ {2}\| {58}\|$/.test(line)), `${name}: a row stands outside the frame, or is pushed in`);
  const rows = inside(drawing);
  const answersAt = rows.findIndex((line) => line.includes("[ Block ]"));
  check(answersAt === firstRows + secondRows + 1 && rows[answersAt - 1] === "" && rows[answersAt + 1] === "" && same(rows[answersAt].split(/ {2,}/), ["[ Block ]", "[ Allow this time ]", "[ Always allow ]"]) && rows[answersAt].length === 56, `${name}: the three answers are not on one row, in their order, spread over its width, with an empty row above and below`);
  check(rows.slice(answersAt + 2).join(" ") === EXPECT_LAST, `${name}: the last line is not the last thing in the frame`);
  const words = rows.slice(0, answersAt - 1).join(" ");
  const wantedWords = `${host} wants to know your location. ${asked.lines[1]}`;
  check(host === LONG_HOST ? words.replace(/ /g, "") === wantedWords.replace(/ /g, "") : words === wantedWords, `${name}: the words drawn are not the two lines of the question, in their order`);
}
// A line of many rows, of which the first fills its row to the last place: every word is drawn,
// in its order, and each row holds as many words as fit.
const FULL_ROW = `${"a".repeat(27)} ${"b".repeat(28)}`;
const MANY = `${FULL_ROW} ${Array.from({ length: 60 }, (_, i) => `word${i}`).join(" ")}`;
const manyRows = inside(drawQuestion({ label: "Use your location?", lines: ["A first line.", MANY], answers: EXPECT_ANSWERS, last: EXPECT_LAST }, ADDRESS));
const manyOnly = manyRows.slice(1, manyRows.findIndex((line) => line.includes("[ Block ]")) - 1);
check(manyRows[0] === "A first line." && manyOnly[0] === FULL_ROW && manyOnly.join(" ") === MANY && manyOnly.length > 8, "a line of many rows is not drawn whole, or a row that is exactly full is broken sooner");
check(manyOnly.every((line, i) => line.length <= 56 && (i === manyOnly.length - 1 || line.length + 1 + manyOnly[i + 1].split(" ")[0].length > 56)), "a row of a long line is wider than the frame, or is broken before it is full");

// A watch under the system's service, begun while the system refuses: when the system allows, the
// page is told what the system answers, and not a second time.
const refusing = { name: "windows", serviceOn: false, signedIn: false };
const begun = startWatch({ source: "system", place: TOWN }, refusing);
const allowed = onScreen(begun.watch, { source: "system", place: TOWN }, windowsOn);
check(same(begun.tell, EXPECT_UNKNOWN("Windows does not let this program use the location")) && same(allowed.tell, EXPECT_SYSTEM) && onScreen(allowed.watch, { source: "system", place: TOWN }, windowsOn).tell === null, "a page that watches under the system's service is not told when the system stops refusing (LP3, LS4)");

section("Section 6.1, third drawing: the label");
const drawnLabel = drawLabel(label({ source: "place", place: null }, windowsOn, { allowed: true }), ADDRESS);
say(drawnLabel);
check(drawnLabel === ` (S) No place chosen   ${ADDRESS}`, "the drawing of the label is not the label");
check(drawLabel(label({ source: "place", place: TOWN }, windowsOn, { allowed: true }), ADDRESS) === ` (S)   ${ADDRESS}`, "with no label, something is drawn where the label would stand");

// The words match what is sent (the second acceptance criterion of the issue).
const example = (hint) => hint.split("For example: ")[1];
for (const line of [EXPECT_SECOND.place("Tampere, Finland"), EXPECT_SECOND.place("latitude 61.498, longitude 23.761"), EXPECT_SECOND.none, text("set_place_says"), text("set_leaves_place"), text("place_none_found"), text("place_bad"), text("place_beyond")]) {
  check(NAMES_OF_OTHERS.every((name) => !line.includes(name)) && !/internet|Wi-Fi|\bsen[dt]s?\b/.test(line.replace("Nothing is sent to find", "")), `a line of the usual value names somebody else or speaks of sending: "${line}" (LQ1)`);
}
for (const id of ["set_place_says", "set_leaves_place"]) check(/Nothing is sent to find (it|your location)\./.test(text(id)), `${id} does not say that nothing is sent (LO2)`);
const sentOnWindows = /^Windows will be asked where this computer is\. Microsoft says that while its location service is on, this computer sends (.+) to Microsoft\.$/.exec(EXPECT_SECOND.windows);
check(sentOnWindows !== null, "the line for Windows does not say, as what Microsoft says, what is sent and to whom (LS2)");
const things = sentOnWindows ? sentOnWindows[1].split(/, | and /) : [];
check(same(things, ["location information", "nearby Wi-Fi networks", "your internet address"]), "the line for Windows does not name the three things it should (LS2)");
for (const thing of things) check(text("set_leaves_windows").includes(thing.replace(/^nearby /, "")), `the question on Windows says "${thing}", which Settings does not (LS2)`);
const PHRASES = ["The browser sends nothing itself.", "Microsoft says that while its location service is on, this computer sends", "location information", "Wi-Fi networks and routers", "mobile masts", "internet address", "after removing what identifies you", "may be shared with the providers of location services that Microsoft works with", "Microsoft also says that", "signed in with a Microsoft account", "saved to the cloud"];
for (const phrase of PHRASES) check(text("set_leaves_windows").includes(phrase), `the words in Settings for Windows lack "${phrase}" (LS2)`);
for (const line of [EXPECT_SECOND.linux, text("set_leaves_linux")]) check(line.includes("services on the internet") && line.includes("set on this computer") && !/Microsoft|Windows|Wi-Fi|masts|what it sends/.test(line), `a line for Linux says more than GeoClue's manual page does, or names the wrong system: "${line}" (LS2)`);
check(text("set_leaves_linux").startsWith("The browser sends nothing itself."), "the words in Settings for Linux do not say that the browser sends nothing itself (LS3)");
for (const system of MACHINES) {
  const line = EXPECT_SECOND[system.name];
  for (const item of leaves({ source: "system" }, { ...system, serviceOn: true, signedIn: false })) check(line.includes(item.party), `the question on ${system.name} does not name ${item.party} (LS2)`);
  const statement = text(system.name === "windows" ? "set_leaves_windows" : "set_leaves_linux");
  for (const item of leaves({ source: "system" }, { ...system, serviceOn: true, signedIn: true })) check(statement.includes(item.party), `the words in Settings on ${system.name} do not name ${item.party} (LS2)`);
}

// ---------------------------------------------------------------------------
section("Section 6.2: every word");
table(["Name", "Text", "Where"]);
for (const [name, words, where] of STRINGS) row(`\`${name}\``, words, where);
const forSystem = STRINGS.filter(([, , where]) => /LS\d/.test(where)).map(([name]) => name);
check(same(forSystem, ["q_more_location_windows", "q_more_location_linux", "set_leaves_windows", "set_leaves_linux", "sys_refused", "sys_open_settings"]), "the strings for the system's service are not the six of section 6.3");
check(STRINGS.length === 22, `there are ${STRINGS.length} strings, and section 6.2 says 22`);
for (const [name, words] of STRINGS) {
  check(!/\b(safe|safer|safest|safely|trusted|recommend|recommended|secure|best)\b/i.test(words), `${name} calls something safe, trusted, best or recommended`);
  check(STRINGS.filter(([other]) => other === name).length === 1, `${name} is listed twice`);
  check(text(name) === words, `text("${name}") does not give that string`);
  if (!forSystem.includes(name)) check(NAMES_OF_OTHERS.every((other) => !words.includes(other)), `${name} is shown with the usual value and names somebody else`);
}
let threw = false;
try {
  text("set_place");
} catch {
  threw = true;
}
check(threw, "asking for a string that does not exist gives some other string");
check(text("q_more_location_place") === EXPECT_SECOND.place("{place}") && text("q_more_location_none") === EXPECT_SECOND.none && text("q_more_location_windows") === EXPECT_SECOND.windows && text("q_more_location_linux") === EXPECT_SECOND.linux, "a second line of the question is not the one expected");
check(text("no_place_label") === "No place chosen" && text("no_place_button") === "Choose a place" && text("sys_open_settings") === "Open Windows settings" && text("sys_refused") === "{system} does not let this program use the location.", "a label or a button is not the one expected");
for (const id of ["place_bad", "place_none_found"]) check(example(text(id)) === "61.498, 23.761" && typed(example(text(id))) !== null, `the example of ${id} cannot be typed as it stands (LP2)`);
check(text("place_bad").includes("the latitude, a comma and a space, then the longitude, with dots for the decimals"), "the line under the field does not say the form that is read (LP2)");
check(text("place_beyond") === "The latitude comes first and lies between -90 and 90. The longitude lies between -180 and 180.", "the line for a number beyond the edge is not the one expected (LP2)");

// The first two strings are the window's own: compared with its text module.
const here = dirname(fileURLToPath(import.meta.url));
const module_ = process.env.LOCATION_TEXT_MODULE || join(here, "../../../../preck/shell/src/strings/permission.rs");
let compared = "not compared: the window's text module is not in this copy";
if (existsSync(module_)) {
  const rust = readFileSync(module_, "utf8");
  const alike = rust.includes(`pub const Q_LABEL_LOCATION: &str = "${text("q_label_location")}";`) && rust.includes(`pub const Q_SENTENCE_LOCATION: &str = "${text("q_sentence_location")}";`);
  check(alike, "the label or the first line differ from the window's text module");
  compared = alike ? "the same as in the window's text module" : "DIFFERENT from the window's text module";
}

// ---------------------------------------------------------------------------
section("Check");
say(`kinds of source: ${SOURCES.length}; offered: ${SOURCES.filter((source) => source.offered).length}; the usual one: ${usualSource().map((source) => source.id).join()}; for the owner, and not offered: ${SOURCES.filter((source) => source.owner).length}`);
say(`places swept: ${PLACES.length} (none, ${TOWNS.length} towns, ${TYPED_CASES.length} typed), each in ${MACHINES.length} states of a system: ${swept} cases; with a chosen place, something left the computer in: ${leftWithPlace}`);
say(`entries that are refused: ${refused}; ways of placing spaces that are read: ${spaces}; rows of the table: ${typedRows.length}, of which refused: ${typedRows.filter(([, expected]) => typeof expected === "string").length}`);
say(`runs of a page that watches: ${Object.keys(RUNS).length}, with ${stepsTried} steps on ${MACHINES.length} states of a system; answers under a source tried: ${answersTried}`);
say(`strings: ${STRINGS.length}, of which for the system's service: ${forSystem.length}; the label and the first line: ${compared}`);

// Everything printed so far, and the line that a run that passes ends with, against expected.txt.
const golden = process.env.LOCATION_EXPECTED || join(here, "expected.txt");
const body = `${printed.join("\n")}\nall checks passed\n`;
if (process.argv.includes("--write")) writeFileSync(golden, body);
else check(existsSync(golden) && readFileSync(golden, "utf8") === body, "what was printed is not what expected.txt holds");

if (problems.length > 0) {
  console.log(`FAILED: ${problems.length} problem(s)`);
  for (const problem of [...new Set(problems)].slice(0, 40)) console.log(`- ${problem}`);
  process.exitCode = 1;
} else console.log("all checks passed");
