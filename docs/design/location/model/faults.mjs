// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Breaks the model on purpose, one fault at a time, and expects examples.mjs to fail each time.
// A check that cannot fail checks nothing. Run it with: node faults.mjs
//
// A fault is "caught by a check written for it" when the broken copy fails a check that says what
// is wrong. It is "seen only by the comparison" when the one thing that fails is the comparison
// of what is printed with expected.txt, which knows that something changed and not what. A fault
// that passes everything is not noticed, and this program fails.

import { spawn } from "node:child_process";
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism, tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const model = readFileSync(join(here, "model.mjs"), "utf8");
const env = { ...process.env, LOCATION_TEXT_MODULE: join(here, "../../../../preck/shell/src/strings/permission.rs"), LOCATION_EXPECTED: join(here, "expected.txt") };

const TOLD = 'return { ok: true, by: "place", latitude, longitude, accuracy: accuracyOf(settings.place), altitude: null, heading: null, speed: null };';
const POINT = "    const { latitude, longitude } = settings.place;";
const NO_PLACE = 'if (!settings.place) return NONE("no place has been chosen"); // LP5';
const NOT_OFFERED = 'if (!isOffered(settings.source)) return NONE("this source is not offered"); // LN1';
const REFUSED = "  if (!system.serviceOn) return NONE(`${SYSTEM_NAME[system.name]} does not let this program use the location`); // LS4";
const REGEX = "const match = /^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?) *$/.exec(text);";
const regex = (source) => `const match = /${source}/.exec(text);`;
const BEYOND = "number.whole > limit || (number.whole === limit && /[1-9]/.test(number.decimals))";
const HOLDS = "  return isOffered(settings.source) && answer.source === settings.source;";
const SAME_AS_LAST = "  if (now === watch.last) return { watch, tell: null };";
const ENDED = "  if (!watch || watch.source !== settings.source) return { watch: null, tell: null };";
const Q_WINDOWS = 'Microsoft says that while its location service is on, this computer sends location information, nearby Wi-Fi networks and your internet address to Microsoft.", "The question';
const SET_LINUX = "It may ask one or more services on the internet to do that; which ones is set on this computer, not in the browser.";
const Q_LINES = '  return { label: text("q_label_location"), lines: [fill("q_sentence_location", { host }), second], answers: ANSWERS, last: LAST_LINE };';
const SECOND_SYSTEM = '  else second = text(system.name === "windows" ? "q_more_location_windows" : "q_more_location_linux");';
const ROWS = "const rows = [...asked.lines.flatMap(wrap),";
const GEOCLUE = '    return [{ sender: "GeoClue", party: "services on the internet", says: "GeoClue may ask one or more services on the internet, which the computer\'s set-up names" }];';
const LOOKUP = '  return [{ sender: "The browser", party: "the provider", says: "The browser asks the provider, which sees its internet address" }];';
const SENT = [{ sender: "The browser", party: "the provider", says: "x" }];
const sends = (when) => `if (settings.source === "place") return ${when} ? ${JSON.stringify(SENT)} : [];`;

// Each fault: the rule it breaks, the text of model.mjs that is replaced, and what replaces it.
const FAULTS = [
  // The sources.
  ["LO2: a chosen place sends the internet address", 'if (settings.source === "place") return []; // LO2', sends("true")],
  ["LO2: a place west of Greenwich sends the internet address", 'if (settings.source === "place") return []; // LO2', sends("settings.place && settings.place.longitude < 0")],
  ["LO2: a place typed with three decimals sends the internet address", 'if (settings.source === "place") return []; // LO2', sends("settings.place && settings.place.decimals === 3")],
  ["LO2: a place sends only with the system's service off and the person signed in", 'if (settings.source === "place") return []; // LO2', sends("!system.serviceOn && system.signedIn")],
  ["LO2: two usual sources", "    usual: false, // LS1", "    usual: true, // LS1"],
  ["LO2: no usual source", "    usual: true, // LO2", "    usual: false, // LO2"],
  ["LO2, LS1: the system's service is the usual value, and the place is the choice", "    usual: true, // LO2", "    usual: false, // LO2", "    usual: false, // LS1", "    usual: true, // LS1"],
  ["LN1: the network service is offered", '    owner: true,\n    offered: false, // LN1\n    usual: false,\n  },\n  {\n    id: "address"', '    owner: true,\n    offered: true, // LN1\n    usual: false,\n  },\n  {\n    id: "address"'],
  ["LN1: the lookup of the address is offered", '    makers: "The provider\'s terms, and a fourth request of the browser\'s own",\n    owner: true,\n    offered: false, // LN1', '    makers: "The provider\'s terms, and a fourth request of the browser\'s own",\n    owner: true,\n    offered: true, // LN1'],
  ["LN1: the network service is not marked for the owner", '    makers: "An agreement with the provider, or its leave, and a fourth request of the browser\'s own",\n    owner: true,', '    makers: "An agreement with the provider, or its leave, and a fourth request of the browser\'s own",\n    owner: false,'],
  ["LN1: a source that is not offered gives a position", NOT_OFFERED, `if (settings.source === "network") return { ok: true, by: "network", latitude: 61.5, longitude: 23.8, accuracy: 50 };\n  ${NOT_OFFERED}`],
  ["LN1: a source that nobody named is taken for the system's service", NOT_OFFERED, 'if (["network", "address"].includes(settings.source)) return NONE("this source is not offered"); // LN1'],
  ["LN1: settings that name no source are taken for the system's service", NOT_OFFERED, 'if (settings.source !== undefined && !isOffered(settings.source)) return NONE("this source is not offered"); // LN1'],
  ["LN1: a source whose name begins like the system's is taken for it", NOT_OFFERED, 'if (!isOffered(String(settings.source).slice(0, 6))) return NONE("this source is not offered"); // LN1'],
  ["LN1: on Linux the lookup of the address is said to send nothing", LOOKUP, `  if (system.name === "linux") return [];\n${LOOKUP}`],
  ["LN1: what a network service would be sent is said in other words", "The browser sends what identifies the Wi-Fi networks and mobile masts nearby, and its internet address, to the provider", "The browser asks the provider"],
  ["LO3: a place is told less exactly on Linux", "accuracy: accuracyOf(settings.place), altitude: null, heading: null, speed: null };", 'accuracy: system.name === "linux" ? 50000 : accuracyOf(settings.place), altitude: null, heading: null, speed: null };'],
  ["LO3: a typed place is told differently where the person is signed in", POINT, '    const latitude = settings.place.kind === "typed" && system.signedIn ? Math.trunc(settings.place.latitude) : settings.place.latitude;\n    const longitude = settings.place.longitude;'],
  ["LO3: on Windows a typed place loses its signs", POINT, '    const latitude = system.name === "windows" && settings.place.kind === "typed" ? Math.abs(settings.place.latitude) : settings.place.latitude;\n    const longitude = system.name === "windows" && settings.place.kind === "typed" ? Math.abs(settings.place.longitude) : settings.place.longitude;'],
  ["LO3: for somebody signed in, a place typed with one decimal claims 100 m", "accuracy: accuracyOf(settings.place), altitude: null,", "accuracy: system.signedIn && settings.place.decimals === 1 ? 100 : accuracyOf(settings.place), altitude: null,"],
  ["LO4: the place stands in when the system refuses", REFUSED, `  if (!system.serviceOn && settings.place) return told({ source: "place", place: settings.place }, system);\n${REFUSED}`],
  ["LO4: with the system's service on, the place that is also set is told under the system's name", 'return { ok: true, by: "system", latitude: "what the system answers",', 'return { ok: true, by: "system", latitude: settings.place ? settings.place.latitude : "what the system answers",'],
  ["LO5: \"Always allow\" given for a place is carried out with the system's service", HOLDS, '  return isOffered(settings.source) && (answer.source === settings.source || answer.kind === "always");'],
  ["LO5: \"Allow this time\" is carried out under any source", HOLDS, '  return isOffered(settings.source) && (answer.source === settings.source || answer.kind === "this time");'],
  ["LO5: \"Block\" given under another source is forgotten", '  if (answer.kind === "block") return true;\n', ""],
  ["LO5: an answer given for the system's service is never carried out", HOLDS, '  return isOffered(settings.source) && answer.source === settings.source && answer.source === "place";'],
  ["LO5: something that is not one of the three answers allows", '  if (answer.kind !== "always" && answer.kind !== "this time") return false;\n', ""],
  ["LO5: an answer with no source recorded is carried out with the system's service", HOLDS, '  return isOffered(settings.source) && (answer.source || "system") === settings.source;'],
  ["LO5: an allowing answer is carried out under a source that is not offered", HOLDS, "  return answer.source === settings.source;"],
  ["LO5: with no place chosen, an allowing answer is dropped", HOLDS, "  return isOffered(settings.source) && answer.source === settings.source && Boolean(settings.place);"],
  ["LO5: a watch goes on after the source is changed", ENDED, "  if (!watch) return { watch: null, tell: null };"],
  ["LO5: a watch that ended begins again when the source is changed back", ENDED, "  if (!watch || watch.source !== settings.source) return { watch, tell: null };"],

  // The place.
  ["LP2: a latitude beyond 90 is read", '  if (beyond(first, 90)) return { ok: false, why: "the latitude is beyond 90" };\n', ""],
  ["LP2: a longitude beyond 180 is read", '  if (beyond(second, 180)) return { ok: false, why: "the longitude is beyond 180" };\n', ""],
  ["LP2: a longitude below -180 is read", "if (beyond(second, 180))", "if (!second.negative && beyond(second, 180))"],
  ["LP2: a latitude below -90 is read", "if (beyond(first, 90))", "if (!first.negative && beyond(first, 90))"],
  ["LP2: a place exactly on the edge is refused", BEYOND, "number.whole >= limit"],
  ["LP2: a number a hair beyond the edge is read, and kept as the edge", BEYOND, "number.whole > limit || (number.whole === limit && /[1-9]/.test(number.decimals.slice(0, 3)))"],
  ["LP2: a number beyond the edge by less than a binary fraction can hold is read", BEYOND, 'Number(`${number.whole}.${number.decimals || 0}`) > limit'],
  ["LP2: when both numbers are beyond, the longitude is named", '  if (beyond(first, 90)) return { ok: false, why: "the latitude is beyond 90" };\n  if (beyond(second, 180)) return { ok: false, why: "the longitude is beyond 180" };', '  if (beyond(second, 180)) return { ok: false, why: "the longitude is beyond 180" };\n  if (beyond(first, 90)) return { ok: false, why: "the latitude is beyond 90" };'],
  ["LP2: a comma for the decimals is read", REGEX, "const match = /^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?) *$/.exec(/^-?\\d+,\\d+ -?\\d+,\\d+$/.test(text) ? text.replace(/,/g, \".\") : text);"],
  ["LP2: a comma with no space after it is read", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:, *| +)(-?\\d{1,3}(?:\\.(\\d+))?) *$")],
  ["LP2: a space before the comma is read", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?: *, +| +)(-?\\d{1,3}(?:\\.(\\d+))?) *$")],
  ["LP2: a semicolon between the two numbers is read", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:[,;] +| +)(-?\\d{1,3}(?:\\.(\\d+))?) *$")],
  ["LP2: a tab or a new line between the two numbers is read", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:, +|[ \\t\\n]+)(-?\\d{1,3}(?:\\.(\\d+))?) *$")],
  ["LP2: a no-break space between the two numbers is read", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:,[ \\u00a0]+|[ \\u00a0]+)(-?\\d{1,3}(?:\\.(\\d+))?) *$")],
  ["LP2: a tab or a new line before or after is read", REGEX, regex("^\\s*(-?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?)\\s*$")],
  ["LP2: more than two spaces after the comma are refused", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:, {1,2}| +)(-?\\d{1,3}(?:\\.(\\d+))?) *$")],
  ["LP2: more than six decimals are refused", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d{1,6}))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?) *$")],
  ["LP2: a third number is dropped without a word", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?) *(?:,.*)?$")],
  ["LP2: a third whole number after spaces is dropped", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?)(?: +\\d+)? *$")],
  ["LP2: a comma at the end is dropped", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?),? *$")],
  ["LP2: a full stop at the end is dropped", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?)\\.? *$")],
  ["LP2: brackets round the two numbers are dropped", REGEX, regex("^ *\\(?(-?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?)\\)? *$")],
  ["LP2: the second number may carry a plus sign", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)([-+]?\\d{1,3}(?:\\.(\\d+))?) *$")],
  ["LP2: the first number may carry a plus sign", REGEX, regex("^ *([-+]?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?) *$")],
  ["LP2: a minus sign that is not the keyboard's is read, as no sign", REGEX, regex("^ *([-\\u2212]?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?) *$")],
  ["LP2: figures of other scripts are read", REGEX, "const match = /^ *(-?\\p{Nd}{1,3}(?:\\.(\\p{Nd}+))?)(?:, +| +)(-?\\p{Nd}{1,3}(?:\\.(\\p{Nd}+))?) *$/u.exec(text);"],
  ["LP2: the second number may end in a dot", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d*))?) *$")],
  ["LP2: the first number may begin with a dot", REGEX, regex("^ *(-?\\d{0,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?) *$")],
  ["LP2: the second number may have an exponent", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?(?:e\\d)?) *$")],
  ["LP2: any number of figures before the dot", REGEX, regex("^ *(-?\\d+(?:\\.(\\d+))?)(?:, +| +)(-?\\d+(?:\\.(\\d+))?) *$")],
  ["LP2: four figures before the dot, if the first is a nought", REGEX, regex("^ *(-?0?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?) *$")],
  ["LP2: a letter after a number is dropped", REGEX, regex("^ *(-?\\d{1,3}(?:\\.(\\d+))?)[NS]?(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?)[EW]? *$")],
  ["LP2: spaces round what is typed are refused", REGEX, regex("^(-?\\d{1,3}(?:\\.(\\d+))?)(?:, +| +)(-?\\d{1,3}(?:\\.(\\d+))?)$")],
  ["LP2: four decimals are kept, and told", "export const KEPT_DECIMALS = 3;", "export const KEPT_DECIMALS = 4;"],
  ["LP2: every decimal typed is told, and three are shown", "    latitude: kept(first),", '    latitude: Number(`${first.negative ? "-" : ""}${first.whole}.${first.decimals || 0}`),'],
  ["LP2: the longitude is told with every decimal typed", "    longitude: kept(second),", '    longitude: Number(`${second.negative ? "-" : ""}${second.whole}.${second.decimals || 0}`),'],
  ["LP2: the decimals are cut off, not rounded", '  if (number.decimals[KEPT_DECIMALS] >= "5") thousandths += 1;\n', ""],
  ["LP2: a 5 or a 6 in the fourth place goes down", 'if (number.decimals[KEPT_DECIMALS] >= "5")', 'if (number.decimals[KEPT_DECIMALS] >= "7")'],
  ["LP2: the rounding is done on a binary fraction, so that a 5 goes now up and now down", "  const value = thousandths / 1000;", "  const value = Number(Number(`${number.whole}.${number.decimals || 0}`).toFixed(KEPT_DECIMALS));"],
  ["LP2: a place just south of the equator, or west of Greenwich, is told as -0", '  return number.negative && value !== 0 ? -value : value; // never "-0"', "  return number.negative ? -value : value;"],
  ["LP2: the name of a typed place is what was typed, spaces and all", "    name: `${written(first)}, ${written(second)}`,", "    name: text,"],
  ["LP2: the name shows the longitude first", "    name: `${written(first)}, ${written(second)}`,", "    name: `${written(second)}, ${written(first)}`,"],
  ["LP2: the line under the field shows a form that is not read", 'For example: 61.498, 23.761", "Under the field, when numbers', 'For example: 61,498 23,761", "Under the field, when numbers'],
  ["LP2: the example under the field ends with a full stop, which is refused when typed", 'For example: 61.498, 23.761", "Under the field, when numbers', 'For example: 61.498, 23.761.", "Under the field, when numbers'],
  ["LP2: the line for a number beyond the edge names the longitude first", "The latitude comes first and lies between -90 and 90. The longitude lies between -180 and 180.", "The longitude comes first and lies between -180 and 180. The latitude lies between -90 and 90."],
  ["LP3: a height is told", "accuracy: accuracyOf(settings.place), altitude: null,", "accuracy: accuracyOf(settings.place), altitude: 0,"],
  ["LP3: a height is told for a place south of the equator", "accuracy: accuracyOf(settings.place), altitude: null,", "accuracy: accuracyOf(settings.place), altitude: latitude < 0 ? 12 : null,"],
  ["LP3: a height that is not a number is told", "accuracy: accuracyOf(settings.place), altitude: null,", "accuracy: accuracyOf(settings.place), altitude: NaN,"],
  ["LP3: a speed is told for a typed place", "heading: null, speed: null };", 'heading: null, speed: settings.place.kind === "typed" ? 0 : null };'],
  ["LP3: the point of a town is rounded", POINT, "    const latitude = Math.round(settings.place.latitude);\n    const longitude = Math.round(settings.place.longitude);"],
  ["LP3: the point of a town is rounded to four decimals", POINT, "    const latitude = Number(settings.place.latitude.toFixed(4));\n    const longitude = settings.place.longitude;"],
  ["LP3: a town on the equator is told with no latitude", POINT, "    const latitude = settings.place.latitude || null;\n    const longitude = settings.place.longitude;"],
  ["LP3: the name of the place is told as well", 'return { ok: true, by: "place", latitude, longitude,', 'return { ok: true, by: "place", name: settings.place.name, latitude, longitude,'],
  ["LP3: the name is told for a town west of Greenwich", TOLD, TOLD.replace('by: "place", ', 'by: "place", ...(settings.place.kind === "list" && longitude < 0 ? { name: settings.place.name } : {}), ')],
  ["LP3: latitude and longitude change places", TOLD, TOLD.replace("latitude, longitude,", "latitude: longitude, longitude: latitude,")],
  ["LP3: a page that watches is told again each time it is on screen", `${SAME_AS_LAST}\n`, ""],
  ["LP3: on Windows a page that watches is told again each time", SAME_AS_LAST, '  if (now === watch.last && system.name !== "windows") return { watch, tell: null };'],
  ["LP3: a page that watches is never told of a new place", SAME_AS_LAST, "  if (now === watch.last || answer.ok) return { watch, tell: null };"],
  ["LP3: a page that watches is not told that the place was removed", SAME_AS_LAST, "  if (now === watch.last || !answer.ok) return { watch, tell: null };"],
  ["LP3: a page that watches is not told when the accuracy alone changes", SAME_AS_LAST, "  if (now === watch.last || (answer.ok && watch.last.includes(`\"latitude\":${answer.latitude},\"longitude\":${answer.longitude},`))) return { watch, tell: null };"],
  ["LP3: a page that watches is not told of a move due east", SAME_AS_LAST, "  if (now === watch.last || (answer.ok && watch.last.includes(`\"latitude\":${answer.latitude},`))) return { watch, tell: null };"],
  ["LP3: a page that watches is told the place it had before", "  return { watch: { source: watch.source, last: now }, tell: answer };", "  return { watch: { source: watch.source, last: now }, tell: JSON.parse(watch.last) };"],
  ["LP3: what a page was told last is not noted, so that it is told again after one quiet turn", "  return { watch: { source: watch.source, last: now }, tell: answer };", "  return { watch, tell: answer };"],
  ["LP3: a page that starts to watch is told nothing", "  return { watch: { source: settings.source, last: JSON.stringify(answer) }, tell: answer };", "  return { watch: { source: settings.source, last: JSON.stringify(answer) }, tell: null };"],
  ["LP3: a page that starts to watch with no place is told nothing", "  return { watch: { source: settings.source, last: JSON.stringify(answer) }, tell: answer };", "  return { watch: { source: settings.source, last: JSON.stringify(answer) }, tell: answer.ok ? answer : null };"],
  ["LP4: a town from the list is accurate to 50 m", "export const LIST_ACCURACY = 10000;", "export const LIST_ACCURACY = 50;"],
  ["LP4: a town south of the equator is accurate to 50 m", 'export const accuracyOf = (place) => (place.kind === "list" ? LIST_ACCURACY', 'export const accuracyOf = (place) => (place.kind === "list" ? (place.latitude < 0 ? 50 : LIST_ACCURACY)'],
  ["LP4: a typed place in the north-west is accurate to 5 m", "accuracyOfTyped(place.decimals));", "(place.latitude > 0 && place.longitude < 0 ? 5 : accuracyOfTyped(place.decimals)));"],
  ["LP4: what is typed may claim one metre", "export const LEAST_ACCURACY = 100;", "export const LEAST_ACCURACY = 1;"],
  ["LP4: twelve or more decimals claim one metre", "  return Math.max(LEAST_ACCURACY,", "  if (decimals >= 12) return 1;\n  return Math.max(LEAST_ACCURACY,"],
  ["LP4: the finer of the two numbers decides", "    decimals: Math.min(places(first), places(second)),", "    decimals: Math.max(places(first), places(second)),"],
  ["LP4: the first number alone decides", "    decimals: Math.min(places(first), places(second)),", "    decimals: places(first),"],
  ["LP4: a whole step of the last decimal, not half", "Math.ceil(0.5 * 10 ** -decimals", "Math.ceil(1 * 10 ** -decimals"],
  ["LP5: with no place a site is told a point", NO_PLACE, 'if (!settings.place) return { ok: true, by: "place", latitude: 0, longitude: 0, accuracy: 100, altitude: null, heading: null, speed: null };'],
  ["LP5: with no place a site is told \"permission denied\"", NO_PLACE, 'if (!settings.place) return { ok: false, error: "permission denied", why: "no place has been chosen" };'],
  ["LP5: settings that hold no place at all stop the program", NO_PLACE, 'if (settings.place === null) return NONE("no place has been chosen"); // LP5'],

  // The question, the label and the words.
  ["LQ1: the question does not show the place", 'fill("q_more_location_place", { place: inWords(settings.place) })', 'fill("q_more_location_place", { place: "a town" })'],
  ["LQ1: the question shows typed coordinates as two bare numbers", 'export const inWords = (place) => (place.kind === "typed" ?', 'export const inWords = (place) => (place.kind === "never" ?'],
  ["LQ1: the question names the longitude first", "`latitude ${place.name.split(\", \")[0]}, longitude ${place.name.split(\", \")[1]}`", "`longitude ${place.name.split(\", \")[1]}, latitude ${place.name.split(\", \")[0]}`"],
  ["LQ1: the question for a place speaks of sending", '"It will be told the place you chose: {place}. You can change the place in Settings."', '"The browser sends it the place you chose: {place}. You can change the place in Settings."'],
  ["LQ1: the line of the place does not say where it can be changed", '"It will be told the place you chose: {place}. You can change the place in Settings."', '"It will be told the place you chose: {place}."'],
  ["LQ1: the line of the place says it is shared with a named company", '"It will be told the place you chose: {place}. You can change the place in Settings."', '"It will be told the place you chose: {place}. The place is also shared with Mozilla and HERE."'],
  ["LQ1: the question does not name the host", Q_LINES, Q_LINES.replace("{ host })", '{ host: "A site" })')],
  ["LQ1: the question names only the last two parts of the host", Q_LINES, Q_LINES.replace("{ host })", '{ host: host.split(".").slice(-2).join(".") })')],
  ["LQ1: on Linux the three answers are the other way round", Q_LINES, Q_LINES.replace("answers: ANSWERS,", 'answers: system.name === "linux" ? [...ANSWERS].reverse() : ANSWERS,')],
  ["LQ1: the question has no last line with the system's service", Q_LINES, Q_LINES.replace("last: LAST_LINE", 'last: settings.source === "system" ? "" : LAST_LINE')],
  ["LQ2: with no place, the question shows the line of a place", ': text("q_more_location_none");', ': fill("q_more_location_place", { place: "nowhere" });'],
  ["LQ2: with no place, the question does not say where to choose one", "If you allow this, it will be told that your location is not known, until you choose a place in Settings.", "If you allow this, it will be told that your location is not known."],
  ["LQ3: the label is shown although the site was not allowed", "  if (request.allowed !== true) return null;\n", ""],
  ["LQ3: the label is shown for a request of which it is not known whether it was allowed", "  if (request.allowed !== true) return null;", "  if (request.allowed === false) return null;"],
  ["LQ3: the label is never shown", '  return !answer.ok && answer.why === "no place has been chosen" ? text("no_place_label") : null;', "  return null;"],
  ["LQ3: the label is shown when the system refuses", '  return !answer.ok && answer.why === "no place has been chosen" ? text("no_place_label") : null;', '  return !answer.ok ? text("no_place_label") : null;'],
  ["LQ3: the label says \"Location blocked\"", '  ["no_place_label", "No place chosen",', '  ["no_place_label", "Location blocked",'],
  ["LS2: the question on Windows does not say to whom", Q_WINDOWS, Q_WINDOWS.replace(" to Microsoft.", ".")],
  ["LS2: the question on Windows leaves out the location itself", Q_WINDOWS, Q_WINDOWS.replace("location information, ", "")],
  ["LS2: the question on Windows names a thing that Settings does not", Q_WINDOWS, Q_WINDOWS.replace("Wi-Fi networks and", "Wi-Fi networks, Bluetooth devices and")],
  ["LS2: the question on Windows speaks of the sending in the browser's own name", Q_WINDOWS, Q_WINDOWS.replace("Microsoft says that while", "While")],
  ["LS2: the question on Windows says that Windows will find the place, though it may refuse", '"Windows will be asked where this computer is.', '"Windows will find where this computer is.'],
  ["LS2: the question on Linux is the one of Windows", SECOND_SYSTEM, '  else second = text("q_more_location_windows");'],
  ["LS2: with the system's service and a place set, the question shows the place", SECOND_SYSTEM, '  else second = settings.place ? fill("q_more_location_place", { place: settings.place.name }) : text(system.name === "windows" ? "q_more_location_windows" : "q_more_location_linux");'],
  ["LS2: with the system's service, a third line promises the place that is also set", Q_LINES, Q_LINES.replace("{ host }), second]", '{ host }), second, ...(settings.source === "system" && settings.place ? [settings.place.name] : [])]')],
  ["LS2: the words in Settings leave out the Microsoft account", " Microsoft also says that when a program uses the location and you are signed in with a Microsoft account, your last known location is saved to the cloud.", ""],
  ["LS2: the words in Settings say that nothing identifies you, in the browser's own name", "after removing what identifies you or the computer, and that", "and nothing in it identifies you, and that"],
  ["LS2: the words in Settings leave out that what is sent may be shared", ", and that this may be shared with the providers of location services that Microsoft works with", ""],
  ["LS2: the words in Settings on Linux name Wi-Fi networks, which the manual page does not", SET_LINUX, "It may send nearby Wi-Fi networks to one or more services on the internet; which ones is set on this computer, not in the browser."],
  ["LS2: the words in Settings on Linux do not say that a service is asked", SET_LINUX, "What it does is set on this computer, not in the browser."],
  ["LS2: the words in Settings on Linux say that what is sent is set on the computer, which nothing read says", SET_LINUX, "It may ask one or more services on the internet to do that; which ones, and what it sends them, is set on this computer, not in the browser."],
  ["LS2: the question on Linux names Microsoft", "It may ask services on the internet to do that; which ones is set on this computer.", "It may ask services on the internet, such as Microsoft's, to do that; which ones is set on this computer."],
  ["LS3: the browser itself asks a service on Linux", 'return [{ sender: "GeoClue", party: "services on the internet"', 'return [{ sender: "The browser", party: "services on the internet"'],
  ["LS3: on Linux, for somebody signed in, GeoClue also sends to Microsoft", GEOCLUE, GEOCLUE.replace("}];", '}, ...(system.signedIn ? [{ sender: "GeoClue", party: "Microsoft", says: "x" }] : [])];')],
  ["LS3: on Linux, for somebody signed in, GeoClue is said to send the mobile masts nearby", GEOCLUE, GEOCLUE.replace("which the computer's set-up names\"", "which the computer's set-up names\" + (system.signedIn ? \", and sends them the mobile masts nearby\" : \"\")")],
  ["LS3: Windows is said to send to its advertising partners as well", "mobile masts and the internet address to Microsoft\" }", "mobile masts and the internet address to Microsoft and to its advertising partners\" }"],
  ["LS4: something is sent although the system refused", "    if (!system.serviceOn) return []; // LS4\n", ""],
  ["LS4: the system's service answers although the system refused", `${REFUSED}\n`, ""],
  ["LS4: on Linux the refusal is laid at Windows' door", 'fill("sys_refused", { system: SYSTEM_NAME[system.name] })', 'fill("sys_refused", { system: "Windows" })'],
  ["LS4: the answer to the site on Linux blames Windows", REFUSED, "  if (!system.serviceOn) return NONE(`Windows does not let this program use the location`); // LS4"],
  ["LS4: the panel offers Windows' settings on Linux", 'button: system.name === "windows" ? text("sys_open_settings") : null };', 'button: text("sys_open_settings") };'],
  ["LS4: the panel speaks of a refusal when no place is chosen", '  if (settings.source !== "system" || answer.ok) return null;', "  if (answer.ok) return null;"],
  ["LS4: sys_refused says something that the answer does not", '"{system} does not let this program use the location.", "The panel', '"{system} has turned the location off for everybody.", "The panel'],
  ["The Microsoft account is named for somebody who is not signed in", "if (system.signedIn) out.push(", "if (true) out.push("],
  ["The Microsoft account is never named", "if (system.signedIn) out.push(", "if (false) out.push("],
  ["LO2: the words in Settings do not say that nothing is sent", '"Nothing is sent to find your location. A site you allow is told where the place is, and nothing else."', '"A site you allow is told where the place is, and nothing else."'],
  ["A string calls the place the safest choice, and recommends it", '"A place you choose", "Settings, the usual value"', '"A place you choose (the safest choice, we recommend it)", "Settings, the usual value"'],
  ["A string says that the place is best for your privacy, and safely kept", '"Your place", "Settings, the name of the place"', '"Your place: best for your privacy, and safely kept", "Settings, the name of the place"'],
  ["A string of the usual value names a company", '"This computer\'s location service", "Settings, the other value"', '"Microsoft\'s location service", "Settings, the other value"'],
  ["Asking for a string that does not exist gives the first one", 'if (!found) throw new Error(`there is no string "${id}"`);', "if (!found) return STRINGS[0][1];"],
  ["The label of the question differs from the window's text module", '["q_label_location", "Use your location?",', '["q_label_location", "Share your location?",'],
  ["The first line differs from the window's text module", '"{host} wants to know your location.", "Unchanged', '"{host} would like your location.", "Unchanged'],

  // The drawings.
  ["A drawing loses a word at the end of a row", "      out.push(row);\n      row = word;", '      out.push(row);\n      row = "";'],
  ["A drawing has the answers the other way round", "spread(asked.answers.map((answer) => `[ ${answer} ]`))", "spread([...asked.answers].reverse().map((answer) => `[ ${answer} ]`))"],
  ["A drawing has the answers side by side, not spread over the row", "return parts.join(\" \".repeat(Math.floor(gap / (parts.length - 1)))).padEnd(WIDTH);", 'return parts.join("  ").padEnd(WIDTH);'],
  ["A drawing leaves out the last line", '"", ...wrap(asked.last)];', '""];'],
  ["A drawing leaves out the last row of a long second line", ROWS, "const rows = [...asked.lines.flatMap((line) => wrap(line).slice(0, 3)),"],
  ["The second drawing gains a row that is in no string", ROWS, `${ROWS} ...(asked.lines[1].startsWith("You have not") ? ["Ask the site for help."] : []),`],
  ["A drawing puts the empty row above the answers after them", '"", spread(asked.answers.map((answer) => `[ ${answer} ]`)), "",', 'spread(asked.answers.map((answer) => `[ ${answer} ]`)), "", "",'],
  ["A drawing pushes the second row of a line in", "      row = word;\n    } else", '      row = " " + word;\n    } else'],
  ["A row is wider than the frame", 'if (row && (row + " " + word).length > WIDTH) {', 'if (row && (row + " " + word).length > WIDTH + 4) {'],
  ["A row is broken one word sooner than it need be", 'if (row && (row + " " + word).length > WIDTH) {', 'if (row && (row + " " + word).length > WIDTH - 9) {'],
  ["A word that is longer than a row leaves the frame", '(word.length > WIDTH ? word.match(new RegExp(`.{1,${WIDTH}}`, "g")) : [word])', "[word]"],
  ["A word that is longer than a row is dropped", '(word.length > WIDTH ? word.match(new RegExp(`.{1,${WIDTH}}`, "g")) : [word])', "(word.length > WIDTH ? [] : [word])"],
  ["The frame of a drawing is left open", "...rows.map((row) => `  | ${row.padEnd(WIDTH)} |`), `  +${\"-\".repeat(WIDTH + 2)}+`];", "...rows.map((row) => `  | ${row.padEnd(WIDTH)} |`)];"],
  ["The drawing of the label shows the question's label", "(shown ? ` (S) ${shown}   ${address}`", '(shown ? ` (S) ${text("q_label_location")}   ${address}`'],
  ["With no label, the drawing shows the word \"null\"", ": ` (S)   ${address}`);", ": ` (S) ${shown}   ${address}`);"],
  ["A drawing breaks its rows one character sooner", 'if (row && (row + " " + word).length > WIDTH) {', 'if (row && (row + " " + word).length > WIDTH - 1) {'],
  ["A drawing leaves out the fifth and later rows of a long line", ROWS, "const rows = [...asked.lines.flatMap((line) => wrap(line).slice(0, 4)),"],
  ["LP3: with the system's service a page that watches is never told again", SAME_AS_LAST, '  if (now === watch.last || answer.by === "system") return { watch, tell: null };'],
  ["The address beside a label is cut short", "return [` (S) ${asked.label}   ${address}`,", "return [` (S) ${asked.label}   ${address.slice(0, 30)}`,"],
];

const GOLDEN = "what was printed is not what expected.txt holds";
const titles = new Set();
const runOne = ([name, ...pairs]) =>
  new Promise((resolve) => {
    if (titles.has(name)) return resolve({ name, problem: "this title is used twice" });
    titles.add(name);
    let broken = model;
    for (let i = 0; i < pairs.length; i += 2) {
      const found = broken.split(pairs[i]).length - 1;
      if (found !== 1) return resolve({ name, problem: `the text to replace was found ${found} times in model.mjs` });
      broken = broken.replace(pairs[i], () => pairs[i + 1]);
    }
    const folder = mkdtempSync(join(tmpdir(), "location-fault-"));
    writeFileSync(join(folder, "model.mjs"), broken);
    copyFileSync(join(here, "examples.mjs"), join(folder, "examples.mjs"));
    const child = spawn(process.execPath, ["examples.mjs"], { cwd: folder, env });
    let out = "";
    let err = "";
    child.stdout.on("data", (data) => (out += data));
    child.stderr.on("data", (data) => (err += data));
    child.on("close", (status) => {
      rmSync(folder, { recursive: true, force: true }); // the copy that was just made, and nothing else
      const failed = /^FAILED: (\d+) problem/m.exec(out);
      const first = (out.split("\n").find((line) => line.startsWith("- ")) || "").replace(/^- /, "");
      if (status === 0) resolve({ name, problem: "examples.mjs passed although the model was broken" });
      else if (!failed) resolve({ name, how: "check", said: `the program stopped: ${(err.split("\n").find((line) => /Error/.test(line)) || "").trim()}` });
      else if (failed[1] === "1" && first === GOLDEN) resolve({ name, how: "comparison" });
      else resolve({ name, how: "check", said: first });
    });
  });

const results = new Array(FAULTS.length);
let next = 0;
const worker = async () => {
  while (next < FAULTS.length) {
    const i = next;
    next += 1;
    results[i] = await runOne(FAULTS[i]);
  }
};
await Promise.all(Array.from({ length: Math.min(availableParallelism(), 8) }, worker));

let byCheck = 0;
let byComparison = 0;
const problems = [];
for (const result of results) {
  if (result.problem) problems.push(`${result.name}: ${result.problem}`);
  else if (result.how === "check") {
    byCheck += 1;
    console.log(`${result.name}: caught by a check written for it. ${result.said}`);
  } else {
    byComparison += 1;
    console.log(`${result.name}: SEEN ONLY BY THE COMPARISON with expected.txt`);
  }
}
console.log(`\n${FAULTS.length} faults: ${byCheck} caught by a check written for them, ${byComparison} seen only by the comparison with expected.txt, ${problems.length} not noticed`);
if (problems.length > 0) {
  for (const problem of problems) console.log(`NOT NOTICED: ${problem}`);
  process.exitCode = 1;
}
