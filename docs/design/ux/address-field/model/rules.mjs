// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A throwaway model of the rules in ../../address-field.md. It exists to work
// the examples of that document mechanically, and for nothing else: it is not
// part of the browser, and it goes when the unit tests of section 9.5 exist.
//
// Node's URL class is a WHATWG URL parser, as the `url` crate is. Where the two
// differ, the crate is right and the tables of the document are corrected.

import fs from "node:fs";
import path from "node:path";
import { domainToUnicode, fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "../../../../..");

// ---------- The Public Suffix List: the engine's own copy ----------

const rules = new Set();
const wildcards = new Set();
const exceptions = new Set();
const pslPath = path.join(repo, "components/default-resources/resources/public_domains.txt");
for (let line of fs.readFileSync(pslPath, "utf8").split("\n")) {
  line = line.trim().split(/\s/)[0];
  if (!line || line.startsWith("//")) continue;
  if (line.startsWith("!")) exceptions.add(line.slice(1));
  else if (line.startsWith("*.")) wildcards.add(line.slice(2));
  else rules.add(line);
}

/** The public suffix of an ASCII host name, by the list's own algorithm. */
export function publicSuffix(host) {
  const labels = host.split(".");
  for (let i = 0; i < labels.length; i++) {
    const candidate = labels.slice(i).join(".");
    if (exceptions.has(candidate)) return labels.slice(i + 1).join(".");
    if (rules.has(candidate)) return candidate;
    if (i + 1 < labels.length && wildcards.has(labels.slice(i + 1).join("."))) return candidate;
  }
  return labels[labels.length - 1]; // the list's default rule, "*"
}

/** The site name: the public suffix and one label. Null when the host has none. */
export function siteName(host) {
  const suffix = publicSuffix(host);
  if (suffix === host) return null;
  const before = host.slice(0, host.length - suffix.length - 1).split(".");
  return before[before.length - 1] + "." + suffix;
}

/** Rule S8d: a top-level ending on the list, or one reserved for documents. */
export function isKnownEnding(label) {
  // A country that is on the list only as `*.np` has a known ending too.
  return rules.has(label) || wildcards.has(label) || ["example", "invalid"].includes(label);
}

// ---------- The data of Unicode Technical Standard 39 ----------

function readData(name) {
  const file = path.join(here, name);
  if (!fs.existsSync(file)) {
    throw new Error(`${name} is missing: see README.md for where to get it`);
  }
  return fs.readFileSync(file, "utf8").split("\n");
}

const allowedRanges = [];
for (const line of readData("IdentifierStatus.txt")) {
  const m = /^([0-9A-F]+)(?:\.\.([0-9A-F]+))?\s*;\s*Allowed/.exec(line);
  if (m) allowedRanges.push([parseInt(m[1], 16), parseInt(m[2] ?? m[1], 16)]);
}
const isAllowed = (codePoint) => allowedRanges.some(([a, b]) => codePoint >= a && codePoint <= b);

const prototypes = new Map();
for (const line of readData("confusables.txt")) {
  const m = /^([0-9A-F]+)\s*;\s*([0-9A-F ]+?)\s*;\s*MA/.exec(line);
  if (m) {
    const to = String.fromCodePoint(...m[2].split(" ").map((hex) => parseInt(hex, 16)));
    prototypes.set(parseInt(m[1], 16), to);
  }
}

/** The skeleton of a string: internalSkeleton in section 4 of the standard. */
export function skeleton(text) {
  let out = "";
  for (const ch of text.normalize("NFD")) {
    if (/\p{Default_Ignorable_Code_Point}/u.test(ch)) continue;
    out += prototypes.get(ch.codePointAt(0)) ?? ch;
  }
  return out.normalize("NFD");
}

// The scripts the model knows. A character of any other script fails test b
// or test c; the browser's own check must use the full data.
const SCRIPTS = [
  "Latin", "Cyrillic", "Greek", "Han", "Hiragana", "Katakana", "Hangul", "Bopomofo", "Arabic", "Armenian",
  "Bengali", "Devanagari", "Ethiopic", "Georgian", "Gujarati", "Gurmukhi", "Hebrew", "Kannada", "Khmer", "Lao",
  "Malayalam", "Myanmar", "Oriya", "Sinhala", "Tamil", "Telugu", "Thaana", "Thai", "Tibetan",
];
const scriptTests = SCRIPTS.map((name) => [name, new RegExp(`\\p{Script_Extensions=${name}}`, "u")]);
const scriptsOf = (ch) => scriptTests.filter(([, re]) => re.test(ch)).map(([name]) => name);
const COVERS = [
  ...SCRIPTS.map((name) => [name]),
  ["Latin", "Han", "Hiragana", "Katakana"],
  ["Latin", "Han", "Bopomofo"],
  ["Latin", "Han", "Hangul"],
];

/** The scripts that cover a string, or null. Digits and the hyphen belong to every script. */
function coverOf(text) {
  const sets = [...text].map(scriptsOf).filter((set) => set.length > 0);
  return COVERS.find((cover) => sets.every((set) => set.some((name) => cover.includes(name)))) ?? null;
}

// ---------- Rule D6: the look-alike check ----------

/**
 * One label, as the parser gives it. Returns the text to show and, when the
 * label's own script is refused, the letter of the test that refused it.
 */
export function showLabel(ascii, lastLabelShown) {
  if (!ascii.startsWith("xn--")) return { text: ascii };
  const unicode = domainToUnicode(ascii);
  if (!unicode || unicode === ascii) return { text: ascii, failed: "a" };
  const chars = [...unicode];
  if (!chars.every((ch) => isAllowed(ch.codePointAt(0)))) return { text: ascii, failed: "b" };
  const cover = coverOf(unicode);
  if (!cover) return { text: ascii, failed: "c" };

  const zeros = new Set();
  for (const ch of chars) {
    if (!/\p{Nd}/u.test(ch)) continue;
    let zero = ch.codePointAt(0);
    while (/\p{Nd}/u.test(String.fromCodePoint(zero - 1)) && ch.codePointAt(0) - (zero - 1) <= 9) zero--;
    zeros.add(zero);
  }
  if (zeros.size > 1) return { text: ascii, failed: "d" };

  if (/(\p{M})\1/u.test(unicode.normalize("NFD"))) return { text: ascii, failed: "e" };

  const hasLatin = /\p{Script=Latin}/u.test(unicode);
  if (!hasLatin && /^[A-Za-z0-9-]+$/.test(skeleton(unicode))) {
    const lastCover = /[^\x00-\x7f]/.test(lastLabelShown) ? coverOf(lastLabelShown) : null;
    const sameScript = lastCover !== null && lastCover.length === 1 && cover.includes(lastCover[0]);
    if (!sameScript) return { text: ascii, failed: "f" };
  }
  return { text: unicode };
}

const isNumericHost = (host) => host.startsWith("[") || /^\d+\.\d+\.\d+\.\d+$/.test(host);

/** Rules D5 and D6 for a whole host. */
export function showHost(asciiHost) {
  if (isNumericHost(asciiHost)) return { text: asciiHost, failed: [] };
  const labels = asciiHost.split(".");
  const last = labels[labels.length - 1];
  const lastShown = last.startsWith("xn--") ? domainToUnicode(last) : last;
  const shown = labels.map((label) => showLabel(label, lastShown));
  return {
    text: shown.map((s) => s.text).join("."),
    failed: shown.map((s) => s.failed).filter(Boolean),
  };
}

// ---------- Rule D9: decoding for reading ----------

const DELIMITERS = /[\/.:?#@%\\ ]/;

function mayShow(ch, afterDecodedLetter) {
  if (ch.codePointAt(0) < 0x80) return false;
  if (/\p{Default_Ignorable_Code_Point}/u.test(ch)) return false;
  if (DELIMITERS.test(skeleton(ch))) return false;
  if (/[\p{L}\p{N}\p{P}]/u.test(ch)) return true;
  if (/\p{M}/u.test(ch)) return afterDecodedLetter;
  return false;
}

export function decodeForReading(text) {
  return text.replace(/(?:%[0-9A-Fa-f]{2})+/g, (run) => {
    const bytes = run.split("%").slice(1).map((hex) => parseInt(hex, 16));
    let out = "";
    let afterDecodedLetter = false;
    for (let i = 0; i < bytes.length; ) {
      const lead = bytes[i];
      const length = lead >= 0xf0 && lead <= 0xf4 ? 4 : lead >= 0xe0 && lead <= 0xef ? 3 : lead >= 0xc2 && lead <= 0xdf ? 2 : 1;
      let ch = null;
      if (length > 1 && i + length <= bytes.length) {
        try {
          ch = new TextDecoder("utf-8", { fatal: true }).decode(new Uint8Array(bytes.slice(i, i + length)));
        } catch {
          ch = null;
        }
      }
      if (ch !== null && mayShow(ch, afterDecodedLetter)) {
        out += ch;
        afterDecodedLetter = /[\p{L}\p{M}]/u.test(ch);
        i += length;
      } else {
        const kept = ch !== null ? length : 1;
        out += run.slice(i * 3, (i + kept) * 3);
        afterDecodedLetter = false;
        i += kept;
      }
    }
    return out;
  });
}

// Rule D10. The model tests for the scripts; the browser should test the
// direction of each character (Bidi_Class R or AL).
const RIGHT_TO_LEFT = /[\p{Script=Hebrew}\p{Script=Arabic}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Nko}\p{Script=Adlam}]/u;

// ---------- Rules D3 to D11: the resting form ----------

/**
 * Returns the resting form of an address:
 *   label   "Not secure" or ""
 *   text    what the field shows
 *   strong  [start, end) of the part of `text` in the strongest colour
 *   hostEnd where the host and port end in `text`
 *   site    the site name, for rule A2, or null
 *   failed  the tests of D6 that refused a label
 */
export function restingForm(href) {
  const url = new URL(href);
  const scheme = url.protocol.slice(0, -1);
  const none = { label: "", strong: [0, 0], hostEnd: 0, site: null, failed: [] };

  if (scheme === "http" || scheme === "https") {
    const host = showHost(url.hostname);
    const name = isNumericHost(url.hostname) ? null : siteName(url.hostname);
    const nameShown = name ? showHost(name).text : host.text;
    const port = url.port ? ":" + url.port : "";
    let rest = url.pathname + url.search + url.hash;
    if (rest === "/") rest = "";
    rest = decodeForReading(rest);
    if (RIGHT_TO_LEFT.test(rest)) rest = "/…";
    return {
      label: scheme === "http" ? "Not secure" : "",
      text: host.text + port + rest,
      strong: [host.text.length - nameShown.length, host.text.length],
      hostEnd: host.text.length + port.length,
      site: nameShown,
      failed: host.failed,
    };
  }
  if (scheme === "blob") {
    const maker = /^(https?:\/\/[^/]+)\//.exec(url.pathname);
    if (!maker) return { ...none, text: "blob:…", strong: [0, 5], hostEnd: 5 };
    const inner = restingForm(maker[1] + "/");
    return {
      ...inner,
      text: "blob:" + inner.text + "/…",
      strong: [inner.strong[0] + 5, inner.strong[1] + 5],
      hostEnd: inner.hostEnd + 5,
    };
  }
  if (scheme === "data") {
    const type = /^[A-Za-z0-9.+-]+\/[A-Za-z0-9.+-]+/.exec(url.pathname)?.[0] ?? "";
    return { ...none, text: "data:" + type + (type ? "," : "") + "…", strong: [0, 5], hostEnd: 5 };
  }
  if (scheme === "about") {
    if (url.href === "about:newtab") return { ...none, text: "" };
    return { ...none, text: url.href, strong: [0, url.href.length], hostEnd: url.href.length };
  }
  return { ...none, text: url.href, file: scheme === "file" };
}

/** Rule D13: the focused form. */
export function focusedForm(href) {
  const url = new URL(href);
  url.username = "";
  url.password = "";
  if (url.protocol === "http:" || url.protocol === "https:") {
    return url.href.replace("//" + url.hostname, "//" + showHost(url.hostname).text);
  }
  return url.href;
}

/** Rule D12: the resting form in a field `width` characters wide. */
export function cut(form, width) {
  const chars = [...form.text];
  if (chars.length <= width) return form.text;

  if (form.file) {
    // D12.5: the middle goes; the start and the name of the file stay.
    const end = Math.floor((width - 1) / 2);
    return chars.slice(0, width - 1 - end).join("") + "…" + chars.slice(chars.length - end).join("");
  }

  // D12.1: the end goes first, and the host and port are not touched.
  if (form.hostEnd + 2 <= width) return chars.slice(0, width - 1).join("") + "…";
  const hostAndPort = chars.slice(0, form.hostEnd).join("");
  if (form.hostEnd <= width) return hostAndPort;

  // D12.2: labels go from the front, one whole label at a time.
  const [start, end] = form.strong;
  const port = chars.slice(end, form.hostEnd).join("");
  const name = chars.slice(start, end).join("");
  let labels = chars.slice(0, start).join("").split(".").filter(Boolean);
  while (labels.length > 0) {
    labels = labels.slice(1);
    const candidate = "…" + (labels.length ? labels.join(".") + "." : "") + name + port;
    if ([...candidate].length <= width) return candidate;
  }

  // D12.3: the site name whole, if it fits by itself.
  if ([...name].length + [...port].length <= width) return name + port;

  // D12.4: the last resort. The first label of the site name is cut in the middle.
  const dot = name.indexOf(".");
  const first = [...name.slice(0, dot)];
  const suffix = name.slice(dot);
  const room = width - [...suffix].length - [...port].length - 1;
  const head = Math.ceil(room / 2);
  const tail = Math.floor(room / 2);
  return first.slice(0, head).join("") + "…" + first.slice(first.length - tail).join("") + suffix + port;
}

// ---------- Section 5: what the typed text is ----------

const OPENED = ["http", "https", "file", "about", "data"];
const NOT_OPENED = ["ftp", "mailto", "tel", "sms", "magnet", "ws", "wss", "irc", "ssh", "git", "view-source"];
const LOCAL_ENDINGS = ["localhost", "local", "internal", "test", "home.arpa"];

/**
 * Returns one of
 *   { kind: "nothing" }
 *   { kind: "address", url, rule, droppedUserInfo? }
 *   { kind: "search", text, rule }
 *   { kind: "refused", why, rule }
 */
export function readTyped(typed) {
  // S1
  const text = typed.replace(/[\u0000-\u001f\u007f]/g, "").trim();
  if (text === "") return { kind: "nothing" };

  // S2
  if (text.startsWith("?")) {
    const rest = text.slice(1).trim();
    return rest === "" ? { kind: "nothing" } : { kind: "search", text: rest, rule: "S2" };
  }

  // S3
  if (/^javascript:/i.test(text)) return { kind: "refused", why: "script", rule: "S3" };

  // S4
  const scheme = /^([A-Za-z][A-Za-z0-9+.-]*):/.exec(text)?.[1]?.toLowerCase();
  const full =
    (["http", "https", "file"].includes(scheme) && /^[a-z]+:\/\//i.test(text)) ||
    (scheme === "about" && /^about:[a-z-]+$/i.test(text)) ||
    scheme === "data";
  if (full) {
    try {
      const url = new URL(text);
      const droppedUserInfo = url.username !== "" || url.password !== "";
      url.username = "";
      url.password = "";
      return { kind: "address", url: url.href, rule: "S4", droppedUserInfo };
    } catch {
      // The parser refuses it: the later rules decide.
    }
  }

  // S5
  const otherScheme = scheme && !OPENED.includes(scheme);
  if (otherScheme && (/^[a-z][a-z0-9+.-]*:\/\//i.test(text) || NOT_OPENED.includes(scheme))) {
    return { kind: "refused", why: "cannot open " + scheme, rule: "S5" };
  }

  // S6
  if (/^\/[^/]/.test(text) || /^[A-Za-z]:[\\/]/.test(text)) {
    const asPath = text.replace(/\\/g, "/");
    return { kind: "address", url: "file://" + (asPath.startsWith("/") ? "" : "/") + asPath, rule: "S6" };
  }

  // S7
  const beforeSlash = text.split(/[/?#]/)[0];
  if (/\s/.test(text) || beforeSlash.includes("@")) return { kind: "search", text, rule: "S7" };

  // S8
  let url;
  try {
    url = new URL("https://" + text);
  } catch {
    return { kind: "search", text, rule: "S9" };
  }
  const withHttp = () => new URL("http://" + text).href;
  const typedHost = beforeSlash.replace(/:\d*$/, "");
  const host = url.hostname.replace(/\.$/, "");
  if (host.startsWith("[") || /^\d{1,3}(\.\d{1,3}){3}$/.test(typedHost)) {
    return { kind: "address", url: withHttp(), rule: "S8a" };
  }
  if (/^[0-9.]+$/.test(host)) return { kind: "search", text, rule: "S8b" };
  if (LOCAL_ENDINGS.some((ending) => host === "localhost" || host.endsWith("." + ending))) {
    return { kind: "address", url: withHttp(), rule: "S8c" };
  }
  const labels = host.split(".");
  const last = domainToUnicode(labels[labels.length - 1]);
  if (labels.length >= 2 && labels.every((label) => label !== "") && isKnownEnding(last)) {
    return { kind: "address", url: url.href, rule: "S8d" };
  }
  if (labels.length === 1 && (text.includes("/") || /:\d+$/.test(beforeSlash))) {
    return { kind: "address", url: withHttp(), rule: "S8e" };
  }

  // S9
  return { kind: "search", text, rule: "S9" };
}
