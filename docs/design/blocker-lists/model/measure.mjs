// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Fetches the candidate lists from their publishers and counts what is in
// them. It is the one file of this folder that needs the network, and
// examples.mjs does not run it: its output of 11 December 2026 is
// measured.json, which examples.mjs reads.
//
//   node measure.mjs > measured.json
//   node measure.mjs licence          (the licence text alone; added after the legal review)
//
// It asks each publisher once. It is a count by regular expressions, made
// to give sizes for ../../blocker-lists.md; it is not a blocking library
// and decides nothing about a request.

import { createHash } from "node:crypto";
import { gzipSync } from "node:zlib";

// The lists that were fetched. "first" marks the six of the first lists file
// (rule BL4 of the document).
export const FETCHED = [
  { id: "easylist", first: true, url: "https://easylist.to/easylist/easylist.txt" },
  { id: "easyprivacy", first: true, url: "https://easylist.to/easylist/easyprivacy.txt" },
  { id: "ublock-filters", first: true, url: "https://ublockorigin.github.io/uAssets/filters/filters.min.txt" },
  { id: "ublock-privacy", first: true, url: "https://ublockorigin.github.io/uAssets/filters/privacy.min.txt" },
  { id: "ublock-unbreak", first: true, url: "https://ublockorigin.github.io/uAssets/filters/unbreak.min.txt" },
  { id: "ublock-quick-fixes", first: true, url: "https://ublockorigin.github.io/uAssets/filters/quick-fixes.min.txt" },
  { id: "ublock-badware", first: false, url: "https://ublockorigin.github.io/uAssets/filters/badware.min.txt" },
  {
    id: "peter-lowe",
    first: false,
    url: "https://pgl.yoyo.org/adservers/serverlist.php?hostformat=adblockplus&showintro=1&mimetype=plaintext",
  },
  { id: "easylist-cookie", first: false, url: "https://secure.fanboy.co.nz/fanboy-cookiemonster.txt" },
  { id: "adguard-base", first: false, url: "https://filters.adtidy.org/extension/ublock/filters/2_without_easylist.txt" },
];

// The one licence text that the notices of a lists file end with (rule BJ8 of the
// document). Its length and SHA-256 are what the job and the release check expect.
export const LICENCE_URL = "https://www.gnu.org/licenses/gpl-3.0.txt";

async function measureLicence() {
  const answer = await fetch(LICENCE_URL, { headers: { "User-Agent": "blocker-lists-measure (a count for a design document)" } });
  if (!answer.ok) throw new Error(`the licence text: ${answer.status}`);
  const bytes = Buffer.from(await answer.arrayBuffer());
  return { url: LICENCE_URL, bytes: bytes.length, gzip: gzipSync(bytes, { level: 9 }).length, sha256: createHash("sha256").update(bytes).digest("hex") };
}

const COSMETIC = /#@?[?$%]?#/;
const OPTIONS = /\$([^$/]*)$/;

// What one line of a list is, as far as a regular expression can tell.
export function kindOfLine(line) {
  const text = line.trim();
  if (text === "") return { kind: "empty" };
  const condition = /^!#(if|else|endif)\b/.exec(text);
  if (condition) return { kind: "condition", word: condition[1] };
  if (/^!#include\b/.test(text)) return { kind: "include" };
  if (text.startsWith("!") || text.startsWith("[")) return { kind: "comment" };
  if (COSMETIC.test(text) && !text.startsWith("||") && !text.startsWith("@@")) {
    if (/#@?#\+js\(/.test(text)) return { kind: "script" };
    if (/#@?#\^/.test(text)) return { kind: "html" };
    return { kind: "hide" };
  }
  const exception = text.startsWith("@@");
  const found = OPTIONS.exec(text);
  const options = found
    ? found[1]
        .split(",")
        .map((option) => option.trim().replace(/^~/, "").split("=")[0])
        .filter(Boolean)
    : [];
  const has = (...names) => names.some((name) => options.includes(name));
  let extra = "none";
  if (has("redirect", "empty", "mp4", "rewrite")) extra = "stand-in";
  else if (has("redirect-rule")) extra = "copy-only";
  else if (has("removeparam", "queryprune")) extra = "changed";
  else if (has("csp")) extra = "policy";
  else if (has("replace", "uritransform", "header", "permissions", "urlskip")) extra = "other";
  return { kind: exception ? "allow" : "stop", extra, webrtc: has("webrtc"), report: has("csp_report", "csp-report", "ping", "beacon") };
}

export function countList(text) {
  const counted = {
    lines: 0,
    comments: 0,
    conditions: 0,
    ifs: 0,
    elses: 0,
    endifs: 0,
    includes: 0,
    stop: 0,
    allow: 0,
    standIn: 0,
    copyOnly: 0,
    changed: 0,
    policy: 0,
    otherChange: 0,
    hide: 0,
    script: 0,
    html: 0,
    webrtc: 0,
    report: 0,
  };
  for (const line of text.split("\n")) {
    const found = kindOfLine(line);
    if (found.kind === "empty") continue;
    counted.lines += 1;
    if (found.kind === "comment") counted.comments += 1;
    else if (found.kind === "condition") {
      counted.conditions += 1;
      counted[`${found.word}s`] += 1;
    }
    else if (found.kind === "include") counted.includes += 1;
    else if (found.kind === "hide") counted.hide += 1;
    else if (found.kind === "script") counted.script += 1;
    else if (found.kind === "html") counted.html += 1;
    else {
      if (found.extra === "stand-in") counted.standIn += 1;
      else if (found.extra === "copy-only") counted.copyOnly += 1;
      else if (found.extra === "changed") counted.changed += 1;
      else if (found.extra === "policy") counted.policy += 1;
      else if (found.extra === "other") counted.otherChange += 1;
      else counted[found.kind] += 1;
      if (found.webrtc) counted.webrtc += 1;
      if (found.report) counted.report += 1;
    }
  }
  return counted;
}

const header = (text, name) => {
  const found = new RegExp(`^!\\s*${name}:\\s*(.+)$`, "im").exec(text.slice(0, 4000));
  return found ? found[1].trim() : null;
};

// The hosts that a list stops for every kind of request: "||host^" with no option.
function plainHosts(text) {
  const hosts = new Set();
  for (const line of text.split("\n")) {
    const found = /^\|\|([a-z0-9.-]+)\^(\$third-party|\$3p)?$/.exec(line.trim());
    if (found) hosts.add(found[1]);
  }
  return hosts;
}

function covered(host, hosts) {
  const parts = host.split(".");
  for (let i = 0; i < parts.length - 1; i += 1) {
    if (hosts.has(parts.slice(i).join("."))) return true;
  }
  return false;
}

async function main() {
  if (process.argv[2] === "licence") {
    process.stdout.write(`${JSON.stringify({ licenceText: await measureLicence() }, null, 2)}\n`);
    return;
  }
  const lists = [];
  const texts = new Map();
  for (const entry of FETCHED) {
    const answer = await fetch(entry.url, { headers: { "User-Agent": "blocker-lists-measure (a count for a design document)" } });
    if (!answer.ok) throw new Error(`${entry.id}: ${answer.status}`);
    const bytes = Buffer.from(await answer.arrayBuffer());
    const text = bytes.toString("utf8");
    texts.set(entry.id, { bytes, text });
    lists.push({
      id: entry.id,
      first: entry.first,
      url: entry.url,
      bytes: bytes.length,
      gzip: gzipSync(bytes, { level: 9 }).length,
      sha256: createHash("sha256").update(bytes).digest("hex"),
      title: header(text, "Title"),
      modified: header(text, "Last modified") ?? header(text, "TimeUpdated"),
      expires: header(text, "Expires"),
      licenceLine: header(text, "Licen[cs]e"),
      ...countList(text),
    });
  }
  const first = FETCHED.filter((entry) => entry.first).map((entry) => texts.get(entry.id));
  const together = Buffer.concat(first.map((entry) => entry.bytes));
  const firstHosts = new Set();
  for (const entry of first) for (const host of plainHosts(entry.text)) firstHosts.add(host);
  const lowe = [...plainHosts(texts.get("peter-lowe").text)];
  const out = {
    measured: new Date().toISOString().slice(0, 10),
    node: process.version,
    lists,
    firstFile: {
      lists: first.length,
      bytes: together.length,
      gzip: gzipSync(together, { level: 9 }).length,
    },
    peterLowe: {
      hosts: lowe.length,
      alreadyStopped: lowe.filter((host) => covered(host, firstHosts)).length,
    },
    licenceText: await measureLicence(),
  };
  process.stdout.write(`${JSON.stringify(out, null, 2)}\n`);
}

if (process.argv[1] && process.argv[1].endsWith("measure.mjs")) await main();
