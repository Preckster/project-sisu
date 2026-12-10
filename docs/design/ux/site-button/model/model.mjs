// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A throwaway model of the rules in ../../site-button.md. It exists to work
// the examples of that document mechanically, and for nothing else: it is not
// part of the browser, and it goes when the unit tests of section 11.1 exist.
//
// Each function is marked with the rule of the document that it carries out.
// The model does not work out the site name of a host: every example gives
// it, as the address field's rule D7 defines it.

// ---------- Words (section 5.2 and section 9 of the document) ----------

export const BUTTON_NAME = "Site information";
export const NOT_SECURE = "Not secure";

const requests = (n) => (n === 1 ? "1 request" : `${n} requests`);

// ---------- SC1: the kind of connection ----------

const LOOPBACK = /^(localhost|.*\.localhost|127(\.\d+){3}|\[::1\])$/;

// A page is { address, tls, failed }.
//   tls     what the browser's engine reports for an https page that was
//           loaded: "secure" or "weak"; or "override" when the person went
//           on past a certificate warning, or certificate checking is
//           switched off for the whole program
//   failed  true when a page of ours is shown because the load failed
export function connectionKind(page) {
  if (page.failed) return "failed";
  let url;
  try {
    url = new URL(page.address);
  } catch {
    return "browser";
  }
  switch (url.protocol) {
    case "about:":
      return "browser";
    case "file:":
      return "file";
    case "data:":
      return "data";
    case "blob:": {
      // D11 of the address field: a blob address belongs to its maker.
      const maker = page.address.slice("blob:".length);
      if (!/^https?:\/\//.test(maker)) return "unknown-maker";
      return connectionKind({ ...page, address: maker });
    }
    case "http:":
      return LOOPBACK.test(url.hostname) ? "this-computer" : "not-encrypted";
    case "https:":
      if (page.tls === "override") return "unverified";
      if (page.tls === "weak") return "weak";
      return "encrypted";
    default:
      return "browser";
  }
}

const FROM_A_SITE = new Set(["encrypted", "not-encrypted", "this-computer", "unverified", "weak"]);
const NOT_SECURE_KINDS = new Set(["not-encrypted", "this-computer", "unverified", "weak"]);

export const isFromASite = (kind) => FROM_A_SITE.has(kind);

// SC2, and D4 of the address field: when the words "Not secure" are shown.
export const notSecureLabel = (kind) => (NOT_SECURE_KINDS.has(kind) ? NOT_SECURE : null);

// SC3: the two lines of the panel's connection section.
export function connectionLines(kind, host) {
  switch (kind) {
    case "encrypted":
      return [
        "The connection is encrypted.",
        "What you send and receive cannot be read or changed on the way. This says nothing about who runs the site.",
      ];
    case "not-encrypted":
      return [
        "The connection is not encrypted.",
        "Anyone on the network between you and this site can read and change what you send and receive. Do not type passwords or card numbers here.",
      ];
    case "this-computer":
      return [
        "The connection is not encrypted.",
        "This page comes from this computer, so nothing travels over a network.",
      ];
    case "unverified":
      return [
        "The connection is encrypted, but the site's certificate could not be checked.",
        "You chose to go on. This site may not be the one its address names.",
      ];
    case "weak":
      return [
        "The connection is encrypted with an outdated method.",
        "Someone on the network may be able to read or change what you send and receive.",
      ];
    case "file":
      return ["This page is a file on this computer.", "It was not loaded over a network."];
    case "browser":
      return ["This page is part of the browser.", "It was not loaded over a network."];
    case "data":
      return ["This page was written into its own address.", "It does not come from a site."];
    case "unknown-maker":
      return ["This page was made by another page.", "Where that page came from is not known."];
    case "failed":
      return ["This page could not be loaded.", `Nothing from ${host} is on screen.`];
    default:
      throw new Error(`no such kind: ${kind}`);
  }
}

// SA1: what the button's description says about the connection.
function connectionSentence(kind) {
  switch (kind) {
    case "encrypted":
      return "";
    case "not-encrypted":
      return "Not secure. The connection to this site is not encrypted.";
    case "this-computer":
      return "Not secure. The connection is not encrypted. This page comes from this computer.";
    case "unverified":
      return "Not secure. The site's certificate could not be checked.";
    case "weak":
      return "Not secure. The connection is encrypted with an outdated method.";
    default:
      return connectionLines(kind, "the site")[0];
  }
}

// ---------- SW1, SW6, SW7: is blocking on for this page? ----------

// settings is {
//   blocker   "on", "off" (turned off for all sites in settings) or
//             "unavailable" (its lists could not be loaded)
//   offSites  the sites for which the person turned blocking off (kept)
//   privateOff, privateOn
//             choices made in a private window (forgotten with it)
// }
export function blockingFor(siteKey, settings, windowKind = "ordinary") {
  if (settings.blocker === "unavailable") return "unavailable";
  if (settings.blocker === "off") return "off-everywhere";
  if (windowKind === "private") {
    if (settings.privateOn?.has(siteKey)) return "on";
    if (settings.privateOff?.has(siteKey)) return "off-here";
  }
  return settings.offSites?.has(siteKey) ? "off-here" : "on";
}

function blockingSentence(blocking, count) {
  switch (blocking) {
    case "on":
      return count > 0 ? `Blocking is on. ${requests(count)} blocked on this page.` : "Blocking is on.";
    case "off-here":
      return "Blocking is off for this site.";
    case "off-everywhere":
      return "Blocking is off for all sites.";
    case "unavailable":
      return "Blocking is not working.";
    default:
      throw new Error(`no such blocking state: ${blocking}`);
  }
}

// ---------- SB2 to SB5: the button ----------

// SB4: the number beside the shape. It is not shown beside the words
// "Not secure", where it could be read as part of them.
export function buttonNumber(blocking, count, label = null) {
  if (label || blocking !== "on" || count < 1) return null;
  return count > 99 ? "99+" : String(count);
}

// page is as for connectionKind, with siteKey (the site name, or the whole
// host where there is none) and count (requests blocked on this page).
export function button(page, settings, windowKind = "ordinary") {
  const kind = connectionKind(page);
  if (!isFromASite(kind)) {
    // SB5: a page that is not from a site.
    return {
      kind,
      form: "plain",
      number: null,
      label: null,
      blocking: null,
      description: connectionSentence(kind),
    };
  }
  const blocking = blockingFor(page.siteKey, settings, windowKind);
  // SB3: the order of the three states.
  let form = "blocking on";
  if (blocking !== "on") form = "blocking off";
  if (NOT_SECURE_KINDS.has(kind)) form = "not secure";
  const description = [connectionSentence(kind), blockingSentence(blocking, page.count ?? 0)]
    .filter(Boolean)
    .join(" ");
  const label = notSecureLabel(kind);
  return {
    kind,
    form,
    number: buttonNumber(blocking, page.count ?? 0, label),
    label,
    blocking,
    description,
  };
}

// SP4: the row under the switch.
export function countRow(blocking, count) {
  switch (blocking) {
    case "on":
      return count > 0
        ? { text: `${requests(count)} blocked on this page`, show: true }
        : { text: "Nothing blocked on this page so far.", show: false };
    case "off-here":
      return { text: "Nothing is blocked on this site.", show: false };
    case "off-everywhere":
      return { text: "Blocking is turned off for all sites.", show: false };
    case "unavailable":
      return { text: "Blocking is not working: its lists could not be loaded.", show: false };
    default:
      throw new Error(`no such blocking state: ${blocking}`);
  }
}

// ---------- SN1 to SN6: what the count counts ----------

// A tab's history of events, in order. Each is one of
//   { type: "load" }             a new document replaces the one on screen
//   { type: "reload" }           the same, by reloading
//   { type: "same-document" }    the address changes, the document stays
//   { type: "leave" } / { type: "return" }
//                                the document is put aside whole, and later
//                                brought back as it was left (SN3)
//   { type: "switch", to }       blocking turned "on" or "off" for the site
//   { type: "request", from, answer, address, site, kind }
//       from    "page", "frame", "worker", or "service-worker" when the
//               request belongs to no tab
//       answer  what the blocker said: "pass", "stop", "stand-in" (stopped,
//               and the page is given a harmless local copy), "changed"
//               (sent with a part of its address removed)
//       or blockedBy: "engine" when something other than the blocker
//       stopped it (mixed content, the page's own rules)
export function count(events) {
  let blocking = "on";
  let current = [];
  const aside = [];
  let total = 0;
  for (const event of events) {
    switch (event.type) {
      case "load":
      case "reload":
        current = [];
        break;
      case "same-document":
        break;
      case "leave":
        aside.push(current);
        current = [];
        break;
      case "return":
        current = aside.pop() ?? [];
        break;
      case "switch":
        blocking = event.to;
        if (blocking !== "on") current = []; // SN8
        break;
      case "request": {
        if (event.blockedBy === "engine") break; // SN2
        if (blocking !== "on") break; // SW2: the blocker is not asked
        const stopped = event.answer === "stop" || event.answer === "stand-in"; // SN1
        if (!stopped) break; // SN2: "pass" and "changed" were sent
        total += 1; // SN7: the total of all tabs, for the new tab page
        if (event.from === "service-worker") break; // SN4: belongs to no tab
        current.push(event);
        break;
      }
      default:
        throw new Error(`no such event: ${event.type}`);
    }
  }
  return { onThisPage: current.length, blocked: current, total };
}

// ---------- SL2 to SL4: the list behind "Show" ----------

export function blockedList(blocked, limit = 200) {
  const groups = new Map();
  let listed = 0;
  let unlisted = 0;
  for (const request of blocked) {
    if (!groups.has(request.site)) groups.set(request.site, { site: request.site, count: 0, addresses: new Map() });
    const group = groups.get(request.site);
    group.count += 1;
    const key = `${request.kind} ${request.address}`;
    if (group.addresses.has(key)) {
      group.addresses.get(key).times += 1;
    } else if (listed < limit) {
      group.addresses.set(key, { kind: request.kind, address: request.address, times: 1 });
      listed += 1;
    } else {
      unlisted += 1; // SL6
    }
  }
  const sorted = [...groups.values()].sort((a, b) => b.count - a.count || (a.site < b.site ? -1 : 1));
  const sites = sorted.length;
  const summary =
    `${requests(blocked.length)} to ${sites === 1 ? "1 site" : `${sites} sites`} ` +
    `${blocked.length === 1 ? "was" : "were"} blocked on this page.`;
  return { summary, groups: sorted.map((g) => ({ ...g, addresses: [...g.addresses.values()] })), unlisted };
}

// ---------- SW3 to SW6: the switch, and what it reloads ----------

// world is { settings, tabs }. A tab is {
//   id, window ("ordinary" or "private"), siteKey,
//   loadedWith  whether the page on screen was loaded with blocking "on" or "off"
//   form        true when the page is the answer to a form that was sent (SW4)
//   asks        true when the page asks before it is left (SW4)
// }
// flip() turns the switch in the panel of one tab, and says what happened to
// every tab. stays: the person answered the page's question with "stay".
export function flip(world, tabId, { stays = false } = {}) {
  const tab = world.tabs.find((t) => t.id === tabId);
  const settings = world.settings;
  const before = blockingFor(tab.siteKey, settings, tab.window);
  if (before !== "on" && before !== "off-here") throw new Error("SW7: there is no switch to turn");
  const turnOff = before === "on";
  if (tab.window === "private") {
    // SW6: kept in memory only, and only for private windows.
    settings.privateOff ??= new Set();
    settings.privateOn ??= new Set();
    settings.privateOff.delete(tab.siteKey);
    settings.privateOn.delete(tab.siteKey);
    if (turnOff) settings.privateOff.add(tab.siteKey);
    else if (settings.offSites?.has(tab.siteKey)) settings.privateOn.add(tab.siteKey);
  } else {
    settings.offSites ??= new Set();
    if (turnOff) settings.offSites.add(tab.siteKey);
    else settings.offSites.delete(tab.siteKey);
  }
  return world.tabs.map((other) => {
    const now = blockingFor(other.siteKey, settings, other.window);
    const wanted = now === "on" ? "on" : "off";
    if (other.id === tabId) {
      // SW3 and SW4: the tab whose panel was used.
      if (other.form) return { id: other.id, now, reloaded: false, why: "it would send the form again" };
      if (other.asks && stays) return { id: other.id, now, reloaded: false, why: "the person chose to stay" };
      other.loadedWith = wanted;
      return { id: other.id, now, reloaded: true, why: "" };
    }
    // SW5: no other tab is reloaded.
    const waiting = other.loadedWith !== wanted;
    return { id: other.id, now, reloaded: false, why: waiting ? "waits for a reload" : "not affected" };
  });
}

// SP4: the line shown in a tab whose page was loaded under the other setting.
export function waitingLine(tab, now) {
  const wanted = now === "on" ? "on" : "off";
  if (tab.loadedWith === wanted) return null;
  if (tab.form) {
    return `Blocking is now ${wanted} for this site. This page was not reloaded, because that would send your form again.`;
  }
  return wanted === "off"
    ? "This page was loaded with blocking on. Reload it to load what was blocked."
    : "This page was loaded with blocking off. Reload it to block what it loads.";
}
