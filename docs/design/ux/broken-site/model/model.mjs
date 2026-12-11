// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A model of ../../broken-site.md: the messages for what the browser cannot
// do, the pages shown when a page could not be loaded, the two warnings, the
// report and the public list of sites. It is a throwaway, written so that the
// rules can be run before anything is built. Each part names the rules it
// carries out.

// ---------- Made-up values (the document says so where they are shown) ----------

export const FORM_ADDRESS = "https://code.example/browser/reports/new";
export const LIST_ADDRESS = "https://code.example/browser/known-site-problems";
export const PRIVATE_FORM_ADDRESS = "https://code.example/browser/security/report";
export const FORM_HOST = "code.example";
export const VERSION = "1.4.2";
export const PLATFORM = "windows-x86_64";
export const TODAY = "11 December 2026";

// ---------- Every word (section 14) ----------
// Each string of every screen is here once: its name, its words, where it
// stands, and what it is. The drawings and the tables are made from this
// list, so that a word cannot stand in a drawing and be missing from the
// table of words. What it is: "heading", "text" (a sentence that is no
// control), "button", "label" (the name of a field, a group, a choice or a
// tick), "status" (said, and shown, when something happens), "report" (a line
// of a report) or "word" (filled into another string).

export const STRINGS = [
  // The line under the toolbar (NM)
  ["line_video", "This browser cannot play protected video yet.", "The line; the words are those of section 5.14 of the UX direction", "text"],
  ["line_calls", "This browser cannot make calls yet.", "The line", "text"],
  ["line_screen", "This browser cannot share your screen yet.", "The line", "text"],
  ["line_pdf", "This browser cannot show PDF files yet.", "The line", "text"],
  ["line_scheme", "This browser cannot open `{kind}` addresses.", "The line, when a page sends the tab to such an address; the Enter line of the address field, when the person types one (its rule S5)", "text"],
  ["line_refused", "{site} turned this browser away when this version was made.", "The line, for a site that the list in the browser names as refusing it", "text"],
  ["line_refused_asked", "{site} turned this browser away when this version was made. Its owners have been asked to stop.", "The same, once the list says that the site has been written to", "text"],
  ["line_copy", "Copy the address", "Button, on the line for a kind of address only", "button"],
  ["line_copied", "Copied.", "Said, and shown in the line, after that button is pressed", "status"],
  ["line_close", "Close", "Button, on every line", "button"],
  ["line_close_name", "Close this message", "That button's name for assistive tools, and its tooltip", "label"],
  // Loading (NG)
  ["load_stop", "Stop", "The reload button while a page loads: its name and tooltip", "button"],
  ["load_status", "Loading {host}", "Said once to a screen reader when a load starts", "status"],
  ["load_done", "Page loaded", "Said once when it ends", "status"],
  ["load_stopped", "Loading stopped", "Said when the person stops it", "status"],
  // A page that could not be loaded (NP)
  ["fail_name_h", "{host} could not be found", "Heading", "heading"],
  ["fail_name_b", "The name {host} could not be looked up. It may be misspelt, or this computer may have no connection.", "What happened", "text"],
  ["fail_name_t", "Check the address for typing mistakes, and check that this computer is connected to a network. If the site opens in another browser on this computer, report the site.", "What to try", "text"],
  ["fail_offline_h", "This computer is not connected to a network", "Heading", "heading"],
  ["fail_offline_b", "No network was found, so nothing could be loaded.", "What happened", "text"],
  ["fail_offline_t", "Connect to a network, then try again.", "What to try", "text"],
  ["fail_connect_h", "{host} did not answer", "Heading", "heading"],
  ["fail_connect_b", "This browser asked {host} for the page and got no answer. The site may be down, or something on the network may be in the way.", "What happened", "text"],
  ["fail_connect_t", "Try again in a little while. If the site opens in another browser on this computer, report the site.", "What to try", "text"],
  ["fail_cut_h", "The connection to {host} broke off", "Heading", "heading"],
  ["fail_cut_b", "The connection ended before the page had arrived.", "What happened", "text"],
  ["fail_cut_t", "Try again. If it keeps happening here and not in another browser, report the site.", "What to try", "text"],
  ["fail_redirect_h", "{host} kept sending this browser elsewhere", "Heading", "heading"],
  ["fail_redirect_b", "The site answered each request by pointing to another address, and never with a page. That is usually a fault of the site.", "What happened", "text"],
  ["fail_redirect_t", "Try again later. If it keeps happening here and not in another browser, report the site.", "What to try", "text"],
  ["fail_unreadable_h", "The answer from {host} could not be read", "Heading", "heading"],
  ["fail_unreadable_b", "The site answered, but not in a form that this browser understands. The fault may be this browser's.", "What happened", "text"],
  ["fail_unreadable_t", "If the page opens in another browser, report the site.", "What to try", "text"],
  ["fail_empty_h", "{host} answered with an error and no page", "Heading", "heading"],
  ["fail_empty_b", "The site's answer was the number {status}, and it sent nothing to show.", "What happened, for a number with no row in section 5.3", "text"],
  ["fail_empty_b_means", "The site's answer was the number {status}, which means {meaning}, and it sent nothing to show.", "What happened, for a number that has a row there", "text"],
  ["fail_empty_t", "Check the address. If the page opens in another browser, report the site: some sites turn away browsers they do not know.", "What to try", "text"],
  ["fail_port_h", "This address cannot be opened", "Heading", "heading"],
  ["fail_port_b", "The address has :{port} after the name of the site. That is a port number which browsers do not connect to, because it is used for other things than web pages.", "What happened", "text"],
  ["fail_port_t", "Check the address.", "What to try", "text"],
  ["fail_file_h", "This file could not be opened", "Heading", "heading"],
  ["fail_file_b", "There is no file with this name in this folder, or this browser is not allowed to read it.", "What happened", "text"],
  ["fail_file_t", "Check the name of the file and of the folder.", "What to try", "text"],
  ["fail_crash_h", "This page stopped working", "Heading", "heading"],
  ["fail_crash_b", "The part of the browser that was showing this page has stopped. The fault is this browser's.", "What happened", "text"],
  ["fail_crash_t", "Try again. If it happens again on this page, report the site.", "What to try", "text"],
  ["fail_unknown_h", "This page could not be loaded", "Heading", "heading"],
  ["fail_unknown_b", "This browser could not tell why.", "What happened", "text"],
  ["fail_unknown_t", "Check the address, and check that this computer is connected to a network. Then try again. If it keeps happening here and not in another browser, report the site.", "What to try", "text"],
  ["mean_403", "that the site will not show this page to this browser or to you", "The meaning of 403", "word"],
  ["mean_404", "that there is no page at this address", "The meaning of 404", "word"],
  ["mean_410", "that the page has been taken away", "The meaning of 410", "word"],
  ["mean_429", "that the site was asked too often", "The meaning of 429", "word"],
  ["mean_5xx", "that something went wrong on the site's side", "The meaning of 500 to 599", "word"],
  ["fail_try", "Try again", "Button, on a page that could not be loaded and on both warnings", "button"],
  ["fail_report", "Report this site", "Button, on eight of the pages that could not be loaded, under \"More\" on the certificate warning and on the page that asks; it opens the report in a new tab and sends nothing", "button"],
  ["fail_details", "Details", "Button that opens and closes the engine's own words", "button"],
  ["fail_details_note", "What the browser's engine reported, in its own words:", "Above those words, behind \"Details\" and under \"More\"", "text"],
  // The certificate warning (NC)
  ["cert_h", "This browser could not check that this is really {host}", "Heading", "heading"],
  ["cert_b", "A site proves who it is with a certificate. The one that arrived could not be checked, so this may be another computer standing in for {host}, or the site may be set up wrongly.", "What happened", "text"],
  ["cert_dates", "Its certificate is not valid today: it runs from {from} to {until}. This computer's clock says that today is {today}. If that is wrong, set the clock and try again.", "The reason, when the dates are the fault", "text"],
  ["cert_name", "Its certificate was issued for another name: {names}.", "The reason, when the name is the fault", "text"],
  ["cert_self", "Its certificate was issued by the site itself, so nobody vouches for it.", "The reason, for a certificate that a site made for itself", "text"],
  ["cert_issuer", "Its certificate was issued by someone this computer does not know: {issuer}.", "The reason, when the issuer is the fault", "text"],
  ["cert_other", "Its certificate was refused.", "The reason, when the engine gives no kind", "text"],
  ["cert_nothing", "Nothing of yours has been sent to it.", "Under the reason", "text"],
  ["cert_back", "Go back", "Button, the first and the one with focus; on both warnings", "button"],
  ["cert_more", "More", "Button that opens and closes the rest", "button"],
  ["cert_details", "The certificate that arrived: issued to {names}, by {issuer}, valid from {from} to {until}.", "Under \"More\"", "text"],
  ["cert_report", "If {host} opens without a warning in another browser on this computer, report the site.", "Under \"More\", above \"Report this site\"", "text"],
  ["cert_go", "Open {host} anyway", "Button, the last under \"More\", when going on is offered", "button"],
  ["cert_go_note", "If you go on, this browser accepts this certificate for {host} {until}. Whoever is standing in for the site could read and change what you send and receive, passwords included.", "Above that button", "text"],
  ["cert_hsts", "{host} has told browsers never to open it without a certificate that can be checked, so there is no way past this page.", "Under \"More\", in place of that button, when going on is not offered", "text"],
  ["until_browser", "until you close the browser", "How long a choice holds, in an ordinary window", "word"],
  ["until_private", "until the last private window is closed", "The same, in a private window", "word"],
  // The page that asks before a page is opened without encryption (NH)
  ["http_h", "{host} could not be reached with encryption", "Heading", "heading"],
  ["http_b_none", "This browser asked for https://{host} and got no answer. The site may have no encryption, or someone on the network may be blocking it.", "What happened, when nothing answered", "text"],
  ["http_b_cert", "This browser asked for https://{host}, and the certificate that arrived could not be checked. The site may have no working encryption, or someone on the network may be standing in for it.", "What happened, when a certificate arrived and could not be checked", "text"],
  ["http_why_typed", "You typed no http:// or https://, so this browser tried encryption first.", "Why the person is asked, after a name typed without a scheme", "text"],
  ["http_why_setting", "You are asked because this browser is set to try encryption first.", "Why, where `connections.https_only` is on and the address began with http:", "text"],
  ["http_risk", "Without encryption, anyone on the network between you and this site can read and change what you send and receive.", "What going on means", "text"],
  ["http_go", "Open http://{host} without encryption", "Button, the third", "button"],
  ["http_holds", "If you open it, this browser goes on opening {host} without encryption {until}.", "The last sentence above the buttons", "text"],
  ["http_report", "If https://{host} opens in another browser on this computer, report the site.", "Above \"Report this site\"", "text"],
  // The report (NR, NW)
  ["rep_title_site", "Report a site that does not work", "Heading of the report page, for a site", "heading"],
  ["rep_title_browser", "Report a problem with this browser", "Heading, when it is opened from About or by its address", "heading"],
  ["rep_intro", "Nothing on this page is sent anywhere. You make the report here, copy it, and post it yourself in a public form.", "First sentence", "text"],
  ["rep_known", "{site} is already on the public list of sites that do not work yet. You need not report it again.", "Under the first sentence, when the list in the browser names the site", "text"],
  ["rep_private_window", "You opened this from a private window. A report names the site you had open there.", "Under the first sentence, when the report was opened from a private window", "text"],
  ["rep_problem", "What goes wrong?", "Label of the group of choices", "label"],
  ["rep_p_blank", "The page stays blank or does not load", "Choice, for a site", "label"],
  ["rep_p_looks", "Part of the page is missing or looks wrong", "Choice, for a site", "label"],
  ["rep_p_dead", "Buttons, forms or menus do not respond", "Choice, for a site", "label"],
  ["rep_p_media", "Video or sound does not play", "Choice, for a site", "label"],
  ["rep_p_signin", "I cannot sign in", "Choice, for a site", "label"],
  ["rep_p_refused", "The site says that this browser is not supported", "Choice, for a site", "label"],
  ["rep_p_slow", "The page is very slow", "Choice, for a site", "label"],
  ["rep_p_other", "Something else", "Choice, in both kinds of report", "label"],
  ["rep_b_closed", "The browser closed by itself or stopped responding", "Choice, for the browser", "label"],
  ["rep_b_looks", "Something in the browser's own windows looks wrong or does not respond", "Choice, for the browser", "label"],
  ["rep_b_setting", "A setting does not do what its sentence says", "Choice, for the browser", "label"],
  ["rep_describe", "Describe it, if you like", "Label of the text field", "label"],
  ["rep_describe_note", "Leave out passwords, names and anything else that is private: the form is public.", "Under the text field", "text"],
  ["rep_add", "Add to the report", "Label of the group of ticks", "label"],
  ["rep_t_page", "The address of the page: its path stays, and what follows a ? or a # is left out", "Tick", "label"],
  ["rep_t_blocked", "The addresses that were blocked on this page, each without what follows a ? or a #", "Tick, shown when something was blocked", "label"],
  ["rep_t_lists", "The date of the blocker's lists in use", "Tick, shown when the blocker has lists in use", "label"],
  ["rep_t_asked", "What this page asked for and did not get", "Tick, shown when there is such a thing", "label"],
  ["rep_t_engine", "What the browser's engine reported, in its own words, with what follows a ? or a # left out of each address", "Tick, shown when the engine reported something", "label"],
  ["rep_text", "The report, in full", "Label of the report's text", "label"],
  ["rep_text_note", "This is everything. Nothing is added when you copy it, and this browser keeps no copy.", "Under the report's text", "text"],
  ["rep_copy", "Copy the report", "Button", "button"],
  ["rep_copied", "Copied. Nothing was sent.", "Said, and shown beside the button, after it is pressed", "status"],
  ["rep_form", "Open the public form", "Button", "button"],
  ["rep_form_note", "This opens a page of {form_host} in a new tab, and sends it nothing of the report. To post there you need an account with it. What you post can be read by everyone, under your account's name.", "Above that button", "text"],
  ["rep_list", "Open the public list of sites", "Button, in a report about a site", "button"],
  ["rep_list_note", "The sites that are known not to work yet, and why. Opening it loads a page of {form_host} in a new tab.", "Above that button", "text"],
  ["rep_security", "If you have found a security problem, do not post it in the public form, where everyone can read it. Report it in the private form. That form is another page of {form_host}: it opens in a new tab, and it needs an account with it too.", "In a report about the browser", "text"],
  ["rep_private", "Open the private form", "Button under that sentence", "button"],
  // The text of a report (NR)
  ["rt_head_site", "A site does not work", "First line of a report about a site", "report"],
  ["rt_head_browser", "A problem with the browser", "First line of a report about the browser", "report"],
  ["rt_site", "Site: {host}", "Line of the report", "report"],
  ["rt_problem", "Problem: {problem}", "Line of the report", "report"],
  ["rt_problem_none", "Problem: not said", "The same, when no choice was made", "report"],
  ["rt_description", "Description: {description}", "Line of the report, when something was written", "report"],
  ["rt_shown", "The browser showed: {sentence}", "Line of the report, when a line of section 4, a page of ours or a warning was on screen in that tab", "report"],
  ["rt_browser", "Browser: version {version}, {platform}", "Line of the report", "report"],
  ["rt_protection", "Protection: {mode}; cookies of embedded sites {cookies}; pages without encryption {http}; site data at close {close}", "Line of the report", "report"],
  ["rt_blocking", "Blocking on this site: {blocking}", "Line of the report", "report"],
  ["rt_page", "Page: {address}", "Line of the report, when ticked", "report"],
  ["rt_blocked", "Blocked on this page: {count}", "Line of the report, when ticked; the addresses follow, one to a line", "report"],
  ["rt_lists", "Blocker's lists: of {date}", "Line of the report, when ticked", "report"],
  ["rt_asked", "Asked for and not got: {kinds}", "Line of the report, when ticked", "report"],
  ["rt_engine", "The engine reported: {text}", "Line of the report, when ticked", "report"],
  ["rw_cookies_apart", "kept apart", "In the line about protection, for `cookies.third_party` at `partitioned`", "word"],
  ["rw_cookies_blocked", "blocked", "The same, at `blocked`", "word"],
  ["rw_http_opened", "opened", "In the same line, for `connections.https_only` off", "word"],
  ["rw_http_asked", "asked about", "The same, on", "word"],
  ["rw_close_kept", "kept", "In the same line, for `site_data.clear_on_close` off", "word"],
  ["rw_close_deleted", "deleted", "The same, on", "word"],
  ["rw_block_on", "on", "In the line about blocking", "word"],
  ["rw_block_off_site", "off for this site", "The same, where the person turned it off for the site", "word"],
  ["rw_block_off_all", "off for all sites", "The same, where it is turned off in Settings", "word"],
  ["rw_block_broken", "not working", "The same, where the blocker's lists could not be loaded", "word"],
  ["rw_requests_one", "1 request", "In the line about what was blocked", "word"],
  ["rw_requests", "{n} requests", "The same, for more than one", "word"],
  ["rw_more", "and {n} more that are not listed", "Last line of the blocked addresses, beyond 200; the site button's words", "word"],
  ["rw_unreadable", "(an address that could not be read)", "In the place of an address that the browser cannot take apart", "word"],
];

export const text = (id) => {
  const found = STRINGS.find((entry) => entry[0] === id);
  if (!found) throw new Error(`no string ${id}`);
  return found[1];
};

export const fill = (id, values = {}) =>
  text(id).replace(/\{(\w+)\}/g, (whole, name) => {
    if (values[name] === undefined || values[name] === null) throw new Error(`${id}: no value for ${name}`);
    return values[name];
  });

// ---------- Hosts ----------

export const siteName = (written) => {
  // Enough for the examples: the last two labels. The browser uses the Public
  // Suffix List, as the address field's specification says. Capitals and a dot
  // at the end make no other site.
  const host = written.toLowerCase().replace(/\.$/, "");
  if (/^[\d.]+$/.test(host) || host.startsWith("[") || !host.includes(".")) return host;
  return host.split(".").slice(-2).join(".");
};

// NH5: hosts that are never asked about. Rows a, c and e of rule S8 of the
// address field, narrowed to what cannot be a public site.
export function hostClass(host) {
  const name = host.toLowerCase().replace(/\.$/, "");
  if (name === "localhost" || name.endsWith(".localhost") || name === "[::1]") return "this computer";
  const v4 = name.match(/^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/);
  if (v4) {
    const [a, b] = [Number(v4[1]), Number(v4[2])];
    if (a === 127) return "this computer";
    if (a === 10 || (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168) || (a === 169 && b === 254)) return "the local network";
    return "public";
  }
  if (name.startsWith("[")) {
    const inner = name.slice(1, -1);
    if (/^f[cd][0-9a-f]{2}:/.test(inner) || /^fe[89ab][0-9a-f]:/.test(inner)) return "the local network";
    return "public";
  }
  if (!name.includes(".")) return "the local network";
  if ([".local", ".internal", ".test", ".home.arpa"].some((ending) => name.endsWith(ending))) return "the local network";
  return "public";
}

// ---------- What is remembered (section 17) ----------

// Three things are kept in memory, each for one kind of window: the lines the
// person closed (NM6), the certificates they went on with (NC5) and the hosts
// they agreed to open without encryption (NH4). What a private window keeps
// ends with the last private window; all of it ends with the browser.
export const newMemory = () => ({ ordinary: { closed: [], certificates: [], answers: [] }, private: { closed: [], certificates: [], answers: [] } });

export function remember(memory, windowKind, what, value) {
  const kept = memory[windowKind][what];
  return { ...memory, [windowKind]: { ...memory[windowKind], [what]: kept.includes(value) ? kept : [...kept, value] } };
}

export const closeLastPrivateWindow = (memory) => ({ ...memory, private: newMemory().private });
export const closeBrowser = () => newMemory();
export const until = (windowKind) => text(windowKind === "private" ? "until_private" : "until_browser");

// ---------- The line under the toolbar (NM) ----------

// NM7: what the browser lacks, and the event that shows a page needs it. A
// question about support is no such event.
export const FEATURES = [
  { id: "video", what: "Play protected video", string: "line_video", roadmap: "phase 4", needs: "The page was handed protected media to play", notEnough: "The page asked whether protected video is supported" },
  { id: "calls", what: "Make calls", string: "line_calls", roadmap: "phase 5 (proposed)", needs: "The page tried to set up a call within five seconds of a click or a key press on it", notEnough: "The page looked for the feature, or tried with no click or key press" },
  { id: "screen", what: "Share the screen", string: "line_screen", roadmap: "phase 5 (proposed)", needs: "The page asked to share the screen within five seconds of a click or a key press on it", notEnough: "The page looked for the feature, or asked with no click or key press" },
  { id: "pdf", what: "Show PDF files", string: "line_pdf", roadmap: "not placed in a phase", needs: "The tab was sent to a PDF file", notEnough: "A PDF file is offered as a download" },
];

// NM8, and rule S5 of the address field: kinds of address the browser cannot open.
export const CANNOT_OPEN = ["ftp", "mailto", "tel", "sms", "magnet", "ws", "wss", "irc", "ssh", "git", "view-source"];
export const CAN_OPEN = ["http", "https", "file", "about", "data", "blob"];

export function cannotOpen(address) {
  const match = address.match(/^([a-z][a-z0-9+.-]*):/i);
  if (!match) return null;
  const kind = match[1].toLowerCase();
  if (kind === "javascript") return null; // rule S3 of the address field has its own sentence
  if (CAN_OPEN.includes(kind)) return null;
  if (CANNOT_OPEN.includes(kind) || /^[a-z][a-z0-9+.-]*:\/\//i.test(address)) return kind;
  return null;
}

// NM4: the order in which lines are shown when more than one applies. The
// kinds of address come last, in the order in which they arrived.
const ORDER = ["refused", "video", "calls", "screen", "pdf"];
const rank = (id) => (ORDER.includes(id) ? ORDER.indexOf(id) : ORDER.length);

// A tab's lines. `closed` holds what the person closed in this kind of window,
// as "site|line"; `events` are what the engine told the window about the
// document on screen.
export function linesFor({ host, events, listCopy, closed = [] }) {
  const site = siteName(host);
  const wanted = [];
  const known = listCopy.find((row) => row.site === site && row.cause === "refuses this browser");
  if (known) wanted.push({ id: "refused", sentence: fill(known.state === "site contacted" ? "line_refused_asked" : "line_refused", { site }), buttons: ["line_close"] });
  for (const event of events) {
    const feature = FEATURES.find((entry) => entry.id === event.feature);
    if (feature && event.used) wanted.push({ id: feature.id, sentence: text(feature.string), buttons: ["line_close"] });
    if (event.sentTo) {
      const kind = cannotOpen(event.sentTo);
      if (kind) wanted.push({ id: `address:${kind}`, sentence: fill("line_scheme", { kind }), buttons: ["line_copy", "line_close"], copies: event.sentTo });
    }
  }
  // NM9: where the tab was sent to one kind of address more than once, the
  // line is there once and copies the last of them.
  for (const line of wanted) if (line.copies) line.copies = wanted.findLast((other) => other.id === line.id).copies;
  const seen = new Set();
  return wanted
    .filter((line) => !closed.includes(`${site}|${line.id}`))
    .filter((line) => (seen.has(line.id) ? false : seen.add(line.id)))
    .map((line, index) => ({ line, index }))
    .sort((a, b) => rank(a.line.id) - rank(b.line.id) || a.index - b.index)
    .map((entry) => entry.line);
}

// NM4: one line at a time; the first of the order.
export const lineShown = (state) => linesFor(state)[0] ?? null;

// NM6: closing a line.
export const closeLine = (memory, windowKind, host, line) => remember(memory, windowKind, "closed", `${siteName(host)}|${line.id}`);

// ---------- A page that could not be loaded (NP) ----------

// NP2 to NP4: the kinds, and the buttons of each. "Report this site" stands
// where a site was asked for and the fault may be the browser's; the sentence
// "what to try" says when to use it.
export const FAILURES = [
  { kind: "name", buttons: ["fail_try", "fail_report"] },
  { kind: "offline", buttons: ["fail_try"] },
  { kind: "connect", buttons: ["fail_try", "fail_report"] },
  { kind: "cut", buttons: ["fail_try", "fail_report"] },
  { kind: "redirect", buttons: ["fail_try", "fail_report"] },
  { kind: "unreadable", buttons: ["fail_try", "fail_report"] },
  { kind: "empty", buttons: ["fail_try", "fail_report"] },
  { kind: "port", buttons: [] },
  { kind: "file", buttons: ["fail_try"] },
  { kind: "crash", buttons: ["fail_try", "fail_report"] },
  { kind: "unknown", buttons: ["fail_try", "fail_report"] },
];

export const MEANINGS = { 403: "mean_403", 404: "mean_404", 410: "mean_410", 429: "mean_429" };
export const meaning = (status) => (MEANINGS[status] ? text(MEANINGS[status]) : status >= 500 && status <= 599 ? text("mean_5xx") : null);

// NP1 to NP6: the page for one failure.
export function failurePage({ kind, host, status, port, engineSaid }) {
  const failure = FAILURES.find((entry) => entry.kind === kind);
  if (!failure) throw new Error(`no failure ${kind}`);
  engineSaid = engineWords(engineSaid); // NP5: as one line, with its addresses shortened; nothing but spaces is nothing
  const values = { host, status, port };
  let happened;
  if (kind === "empty") {
    const means = meaning(status);
    happened = means ? fill("fail_empty_b_means", { status, meaning: means }) : fill("fail_empty_b", { status });
  } else {
    happened = fill(`fail_${kind}_b`, values);
  }
  const buttons = [...failure.buttons];
  if (engineSaid) buttons.push("fail_details");
  return {
    kind,
    heading: fill(`fail_${kind}_h`, values),
    happened,
    toTry: fill(`fail_${kind}_t`, values),
    buttons,
    details: engineSaid ? [text("fail_details_note"), engineSaid] : [],
    focus: buttons[0] ?? "the page",
  };
}

// NP7: what the engine says today, and the page it becomes. The left side is
// every member of `NetworkError` in components/shared/net/lib.rs. The engine
// reports most failed connections as one error with a text of the HTTP
// library and no kind, so until it says more, they are "unknown", which
// claims nothing.
export const ENGINE_ERRORS = [
  ["LoadCancelled", null, "No page: the next load shows one"],
  ["SslValidation", "certificate warning", "The warning of section 6, or the page that asks where NH6 says so; not a page of this section"],
  ["Crash", "crash", ""],
  ["UnsupportedScheme", "line", "The line of section 4, with the kind of address; the tab stays on the page it was on"],
  ["CorsGeneral", "unknown", "Belongs to a part of a page"],
  ["CrossOriginResponse", "unknown", "Belongs to a part of a page"],
  ["CorsCredentials", "unknown", "Belongs to a part of a page"],
  ["CorsAllowMethods", "unknown", "Belongs to a part of a page"],
  ["CorsAllowHeaders", "unknown", "Belongs to a part of a page"],
  ["CorsMethod", "unknown", "Belongs to a part of a page"],
  ["CorsAuthorization", "unknown", "Belongs to a part of a page"],
  ["CorsHeaders", "unknown", "Belongs to a part of a page"],
  ["ConnectionFailure", "unknown", "The engine uses it where the body of a request could not be sent"],
  ["RedirectError", "unknown", "The engine uses it for one request that was sent elsewhere and may not follow, which is no fault that a page of ours can name"],
  ["TooManyRedirects", "redirect", ""],
  ["TooManyInFlightKeepAliveRequests", "unknown", "Belongs to a part of a page"],
  ["InvalidMethod", "unknown", ""],
  ["ResourceLoadError", "unknown", "A text and no kind: a file that is missing, an address that cannot be read. \"file\" for a `file:` address"],
  ["ContentSecurityPolicy", "unknown", "A rule that a page set forbade the load; which page, the engine does not say"],
  ["Nosniff", "unreadable", ""],
  ["MimeType", "unreadable", ""],
  ["SubresourceIntegrity", "unknown", "Belongs to a part of a page"],
  ["MixedContent", "unknown", "Belongs to a part of a page"],
  ["CacheError", "unknown", ""],
  ["InvalidPort", "port", ""],
  ["WebsocketConnectionFailure", "unknown", "Belongs to a part of a page"],
  ["LocalDirectoryError", "unknown", "A folder of this computer was asked for, and the engine does not list folders as it is set"],
  ["PartialResponseToNonRangeRequestError", "unreadable", ""],
  ["ProtocolHandlerSubstitutionError", "unknown", ""],
  ["BlobURLStoreError", "unknown", ""],
  ["HttpError", "unknown", "A text of the HTTP library and no kind: a name that was not found, a refusal, a wait that ran out and a connection that broke off all arrive like this. The pages \"name\", \"offline\", \"connect\" and \"cut\" wait for the engine to tell them apart, and the page \"empty\" waits for it to tell the window of an answer with nothing in it"],
  ["DecompressionError", "unreadable", ""],
];

export function kindFromEngine(error, scheme = "https") {
  const row = ENGINE_ERRORS.find((entry) => entry[0] === error);
  if (!row) return "unknown";
  if (error === "ResourceLoadError" && scheme === "file") return "file";
  return row[1];
}

// ---------- The certificate warning (NC) ----------

// NC6: the reasons. Where a certificate has more than one fault, the first of
// this order is the one shown.
export const CERT_REASONS = { dates: "cert_dates", name: "cert_name", self: "cert_self", issuer: "cert_issuer", other: "cert_other" };
export const chooseReason = (faults) => Object.keys(CERT_REASONS).find((reason) => faults.includes(reason)) ?? "other";

// NC1 to NC6. `alwaysEncrypted` is true for a host that has asked always to be
// reached with encryption: it is on the list that comes with the engine, or
// has said so on an earlier visit. `items` is what stands under "More", in
// order: sentences and buttons.
export function certificateWarning({ host, reason = "other", certificate = {}, alwaysEncrypted = false, open = false, engineSaid = null, windowKind = "ordinary" }) {
  const values = { host, today: TODAY, names: certificate.names, issuer: certificate.issuer, from: certificate.from, until: certificate.until };
  engineSaid = engineWords(engineSaid);
  const lines = [fill("cert_b", values), fill(CERT_REASONS[reason], values), text("cert_nothing")];
  const buttons = ["cert_back", "fail_try", "cert_more"];
  const items = [];
  const goOn = !alwaysEncrypted;
  if (open) {
    if (certificate.names) items.push({ line: fill("cert_details", values) });
    if (engineSaid) items.push({ line: text("fail_details_note") }, { line: engineSaid });
    items.push({ line: fill("cert_report", values) }, { button: "fail_report" });
    if (goOn) items.push({ line: fill("cert_go_note", { host, until: until(windowKind) }) }, { button: "cert_go" });
    else items.push({ line: fill("cert_hsts", values) });
  }
  for (const item of items) if (item.button) buttons.push(item.button);
  return { heading: fill("cert_h", values), lines, buttons, items, goOn, focus: "cert_back" };
}

// NC5: whether the warning is shown for a certificate that could not be
// checked. Not where the person went on with that certificate for that host
// in this kind of window; always for a site of NC4, which has no way past.
export const warningShown = (memory, windowKind, host, certificate, alwaysEncrypted = false) => alwaysEncrypted || !memory[windowKind].certificates.includes(`${host}|${certificate}`);
export const acceptCertificate = (memory, windowKind, host, certificate) => remember(memory, windowKind, "certificates", `${host}|${certificate}`);

// ---------- Without encryption (NH) ----------

// NH1 to NH8: what happens to one navigation of the tab itself (NH10). `asked` is how the address
// arrived from the address field or a link: "bare" (a public name typed with
// no scheme, to which the address field adds https://), "https" or "http".
// `encrypted` is what the try with encryption meets: "ok", "none" (no answer)
// or "badcert". `answers` holds the hosts for which the person has agreed, in
// this kind of window. `alwaysEncrypted` is as for the certificate warning.
export function navigate({ asked, host, httpsOnly, encrypted, answers = [], alwaysEncrypted = false, windowKind = "ordinary" }) {
  const cls = hostClass(host);
  if (asked === "bare" && (cls !== "public" || /^[\d.]+$|^\[/.test(host))) throw new Error(`${host}: rule S8 of the address field sends this in as http:, never bare`);
  if (asked === "https" || alwaysEncrypted) {
    // NH1, NH8: never without encryption, and never the page that asks.
    if (encrypted === "ok") return { result: "loaded with encryption", tried: true };
    if (encrypted === "badcert") return { result: "the certificate warning", tried: true };
    return { result: "a page that says it could not be loaded", tried: true };
  }
  // NH4: the person agreed for this host; no try is made again.
  if (answers.includes(host)) return { result: "loaded without encryption", tried: false, because: "the person agreed earlier" };
  if (asked === "http") {
    if (!httpsOnly) return { result: "loaded without encryption", tried: false };
    if (cls !== "public") return { result: "loaded without encryption", tried: false, because: `never asked about: ${cls}` };
  }
  // A bare public name, or an http: address where encryption is tried first.
  if (encrypted === "ok") return { result: "loaded with encryption", tried: true };
  if (asked === "bare" && encrypted === "badcert") return { result: "the certificate warning", tried: true };
  return {
    result: "the page that asks",
    tried: true,
    page: askPage({ host, why: asked === "bare" ? "typed" : "setting", met: encrypted, windowKind }),
  };
}

// NH7: the page that asks.
export function askPage({ host, why, met, windowKind = "ordinary" }) {
  return {
    heading: fill("http_h", { host }),
    lines: [
      fill(met === "badcert" ? "http_b_cert" : "http_b_none", { host }),
      text(why === "typed" ? "http_why_typed" : "http_why_setting"),
      text("http_risk"),
      fill("http_holds", { host, until: until(windowKind) }),
    ],
    buttons: ["cert_back", "fail_try", "http_go", "fail_report"],
    items: [{ line: fill("http_report", { host }) }, { button: "fail_report" }],
    focus: "cert_back",
  };
}

// ---------- The report (NR) ----------

export const SITE_PROBLEMS = ["rep_p_blank", "rep_p_looks", "rep_p_dead", "rep_p_media", "rep_p_signin", "rep_p_refused", "rep_p_slow", "rep_p_other"];
export const BROWSER_PROBLEMS = ["rep_b_closed", "rep_b_looks", "rep_b_setting", "rep_p_other"];
export const TICKS = ["page", "blocked", "lists", "asked", "engine"];
export const TEXT_LIMIT = 1000;
export const BLOCKED_LIMIT = 200;

// NR6: an address as a report may hold it. No user name or password, nothing
// after a "?" and nothing after a "#".
export function shorten(address) {
  let url;
  try {
    url = new URL(address);
  } catch {
    return text("rw_unreadable");
  }
  if (url.protocol === "data:" || url.protocol === "blob:") return `${url.protocol}…`;
  url.username = "";
  url.password = "";
  url.search = "";
  url.hash = "";
  return url.href;
}

const MODE_WORDS = { "user-friendly": "User-friendly", "privacy-first": "Privacy first" }; // the names of the first-run screen
const COOKIE_WORDS = { partitioned: "rw_cookies_apart", blocked: "rw_cookies_blocked" };
const BLOCKING_WORDS = { on: "rw_block_on", "off-site": "rw_block_off_site", "off-all": "rw_block_off_all", broken: "rw_block_broken" };

// NR7: one line, and no longer than the limit. A line break and a control
// character become a space. Characters that cannot be seen and are no part of
// a word, and the ones that turn the direction of the text round, are taken
// out, so that the report reads as it is. The two joiners that some scripts
// and some pictures need (U+200C, U+200D) stay. The limit counts characters,
// so that none is cut in half. It is applied to what the person writes and to
// the engine's words.
const TURNING = /[\u00ad\u061c\u200b\u200e\u200f\u202a-\u202e\u2060-\u206f\ufeff]/g;
const cut = (words) => Array.from(words).slice(0, TEXT_LIMIT).join("");
export const tidy = (written) => cut((written ?? "").replace(TURNING, "").replace(/[\u0000-\u001f\u007f-\u009f\u2028\u2029]+/g, " ").replace(/ {2,}/g, " ").trim()).trimEnd();

// NR7: the engine's words, as a page of ours and a report hold them: one
// line, with each address in them shortened as NR6 says.
const ADDRESS = /\b(?:data|blob):\S+|\b[a-z][a-z0-9+.-]*:\/\/[^\s"'<>]+/gi;
export const engineWords = (said) => tidy(tidy(said).replace(ADDRESS, (address) => shorten(address)));

// NR8: which ticks the page offers. A tick is offered only when there is
// something behind it.
export function ticksOffered(facts) {
  if (facts.kind === "browser") return [];
  const behind = {
    page: true,
    blocked: (facts.blocked ?? []).length > 0,
    lists: Boolean(facts.listsDate),
    asked: (facts.asked ?? []).length > 0,
    engine: Boolean(engineWords(facts.engineSaid)),
  };
  return TICKS.filter((tick) => behind[tick]);
}

// NR2 to NR9: the text of a report. `facts` is what the browser knows about
// the tab at the moment the report is opened (NR3); `choices` is what the
// person did on the report page. A tick that is not offered counts for nothing.
export function buildReport(facts, choices = {}) {
  const ticks = (choices.ticks ?? []).filter((tick) => ticksOffered(facts).includes(tick));
  const description = tidy(choices.description);
  const lines = [];
  if (facts.kind === "browser") {
    lines.push(text("rt_head_browser"));
    lines.push(choices.problem ? fill("rt_problem", { problem: text(choices.problem) }) : text("rt_problem_none"));
    if (description) lines.push(fill("rt_description", { description }));
    lines.push(fill("rt_browser", { version: VERSION, platform: PLATFORM }));
    return lines.join("\n");
  }
  lines.push(text("rt_head_site"));
  lines.push(fill("rt_site", { host: facts.host }));
  lines.push(choices.problem ? fill("rt_problem", { problem: text(choices.problem) }) : text("rt_problem_none"));
  if (description) lines.push(fill("rt_description", { description }));
  if (facts.shown) lines.push(fill("rt_shown", { sentence: facts.shown }));
  lines.push(fill("rt_browser", { version: VERSION, platform: PLATFORM }));
  lines.push(
    fill("rt_protection", {
      mode: MODE_WORDS[facts.mode],
      cookies: text(COOKIE_WORDS[facts.cookies]),
      http: text(facts.httpsOnly ? "rw_http_asked" : "rw_http_opened"),
      close: text(facts.clearOnClose ? "rw_close_deleted" : "rw_close_kept"),
    }),
  );
  lines.push(fill("rt_blocking", { blocking: text(BLOCKING_WORDS[facts.blocking]) }));
  if (ticks.includes("page")) lines.push(fill("rt_page", { address: shorten(facts.address) }));
  if (ticks.includes("blocked")) {
    const different = [...new Set(facts.blocked.map(shorten))];
    const listed = different.slice(0, BLOCKED_LIMIT);
    lines.push(fill("rt_blocked", { count: facts.blocked.length === 1 ? text("rw_requests_one") : fill("rw_requests", { n: facts.blocked.length }) }));
    for (const address of listed) lines.push(`  ${address}`);
    if (different.length > listed.length) lines.push(`  ${fill("rw_more", { n: different.length - listed.length })}`);
  }
  if (ticks.includes("lists")) lines.push(fill("rt_lists", { date: facts.listsDate }));
  if (ticks.includes("asked")) lines.push(fill("rt_asked", { kinds: facts.asked.join(", ") }));
  if (ticks.includes("engine")) lines.push(fill("rt_engine", { text: engineWords(facts.engineSaid) }));
  return lines.join("\n");
}

// NW1 to NW6: what each act on the report page causes. Three acts cause a
// request, and none of the three requests holds anything of the report.
export const ACTS = [
  { act: "Open the report page", sends: null },
  { act: "Choose what goes wrong", sends: null },
  { act: "Write a description", sends: null },
  { act: "Tick or untick a part", sends: null },
  { act: "Select text of the report", sends: null },
  { act: "Press \"Copy the report\"", sends: null, also: "The report's text is put on the clipboard of this computer" },
  { act: "Press \"Open the public form\"", sends: { to: FORM_HOST, address: FORM_ADDRESS } },
  { act: "Press \"Open the public list of sites\"", sends: { to: FORM_HOST, address: LIST_ADDRESS } },
  { act: "Press \"Open the private form\" (a report about the browser)", sends: { to: FORM_HOST, address: PRIVATE_FORM_ADDRESS } },
  { act: "Close the report page", sends: null, also: "Nothing is kept" },
];

// The address that a press of "Open the public form" loads. It is a constant:
// whatever this function is handed, the report included, is not used.
export const formAddress = () => FORM_ADDRESS;

// ---------- The public list of sites (NL) ----------

export const CAUSES = ["the engine", "the blocker", "refuses this browser", "the site itself"];
export const STATES = ["confirmed", "site contacted", "fixed"];

// NL2: what a row of the public list holds. Nothing about who reported.
export const LIST_COLUMNS = ["site", "what does not work", "cause", "state", "since", "issue", "fixed in"];

// NL3, NL4: what the makers do with one report that was posted.
export function triage({ site, reproduced, cause, alreadyListed }) {
  if (alreadyListed) return { row: "none added: the site is listed", next: "The report is joined to the row's issue and closed" };
  if (!reproduced) return { row: "none", next: "The person is asked for more in the form; no row until someone has seen the fault" };
  const next = {
    "the engine": "An issue for the engine; the row links to it",
    "the blocker": "A rule in the makers' own list that lets the request go, and a report to the writers of the list that broke the site (rule BL7 of the blocker's lists)",
    "refuses this browser": "The site's owners are written to; the row's state becomes \"site contacted\" on that day",
    "the site itself": "The row says so; the site's owners are told if a way to reach them is found",
  }[cause];
  if (!next) throw new Error(`no cause ${cause}`);
  return { row: `${site}, ${cause}, confirmed`, next };
}

// NL6: the copy of the list that a version of the browser carries. Only what
// the browser shows: no issue number, no dates, and no row that is fixed.
export function listCopy(list) {
  return list.filter((row) => row.state !== "fixed").map((row) => ({ site: row.site, cause: row.cause, state: row.state }));
}

export const knownSite = (copy, host) => copy.find((row) => row.site === siteName(host)) ?? null;

// ---------- Drawings ----------

const WIDTH = 78;

function wrap(sentence, width) {
  const lines = [];
  let line = "";
  const words = sentence.split(" ").flatMap((word) => word.match(new RegExp(`.{1,${width}}`, "g")) ?? [""]);
  for (const word of words) {
    if (line && (line + " " + word).length > width) {
      lines.push(line);
      line = word;
    } else {
      line = line ? line + " " + word : word;
    }
  }
  if (line) lines.push(line);
  return lines;
}

const frame = (rows) => {
  const edge = `+${"-".repeat(WIDTH)}+`;
  return [edge, ...rows.map((row) => `| ${row.padEnd(WIDTH - 2)} |`), edge].join("\n");
};

const button = (id, values) => `[ ${fill(id, values)} ]`;

// A row of buttons. Where they do not fit in one row they go on in the next,
// and a button that is wider than a row wraps like a sentence.
function buttonRows(ids, values, width) {
  const rows = [];
  for (const drawn of ids.map((id) => button(id, values))) {
    if (rows.length && `${rows.at(-1)}   ${drawn}`.length <= width) rows[rows.length - 1] += `   ${drawn}`;
    else rows.push(...wrap(drawn, width));
  }
  return rows;
}

// NM3: the line is one row where its sentence fits, and wraps where it does
// not. It is never cut.
export function drawLine(line) {
  const controls = line.buttons.map((id) => button(id)).join(" ");
  const room = WIDTH - 4 - controls.length;
  const [first, ...rest] = wrap(line.sentence, room);
  return frame([`${first.padEnd(room)}  ${controls}`, ...rest]);
}

export function drawFailure(page, open = false) {
  const rows = [...wrap(page.heading, WIDTH - 2), ""];
  rows.push(...wrap(page.happened, WIDTH - 2), ...wrap(page.toTry, WIDTH - 2));
  if (page.buttons.length) rows.push("", ...buttonRows(page.buttons, {}, WIDTH - 2));
  if (open) rows.push(...page.details.flatMap((line) => wrap(line, WIDTH - 4)).map((row) => `  ${row}`));
  return frame(rows);
}

// Both warnings: the heading, the sentences, the buttons that are there when
// the page opens, and then what stands under them, in order.
export function drawWarning(page, values) {
  const rows = [...wrap(page.heading, WIDTH - 2), ""];
  for (const line of page.lines) rows.push(...wrap(line, WIDTH - 2));
  rows.push("");
  const under = page.items.filter((item) => item.button).map((item) => item.button);
  rows.push(...buttonRows(page.buttons.filter((id) => !under.includes(id)), values, WIDTH - 2));
  for (const item of page.items) {
    if (item.line) rows.push(...wrap(item.line, WIDTH - 4).map((row) => `  ${row}`));
    else rows.push(...wrap(button(item.button, values), WIDTH - 4).map((row) => `  ${row}`));
  }
  return frame(rows);
}

export function drawReport(facts, choices = {}) {
  const browser = facts.kind === "browser";
  const rows = [text(browser ? "rep_title_browser" : "rep_title_site"), ""];
  rows.push(...wrap(text("rep_intro"), WIDTH - 2));
  if (!browser && facts.known) rows.push(...wrap(fill("rep_known", { site: siteName(facts.host) }), WIDTH - 2));
  if (!browser && facts.windowKind === "private") rows.push(...wrap(text("rep_private_window"), WIDTH - 2));
  rows.push("", text("rep_problem"));
  for (const id of browser ? BROWSER_PROBLEMS : SITE_PROBLEMS) rows.push(`  (${choices.problem === id ? "o" : " "}) ${text(id)}`);
  rows.push(text("rep_describe"));
  rows.push(`  [ ${tidy(choices.description).padEnd(WIDTH - 8).slice(0, WIDTH - 8)} ]`); // a field of one line (NR7)
  rows.push(...wrap(text("rep_describe_note"), WIDTH - 4).map((row) => `  ${row}`));
  const offered = ticksOffered(facts);
  if (offered.length) {
    rows.push(text("rep_add"));
    for (const tick of offered) {
      const [first, ...rest] = wrap(text(`rep_t_${tick}`), WIDTH - 8);
      rows.push(`  [${(choices.ticks ?? []).includes(tick) ? "x" : " "}] ${first}`, ...rest.map((row) => `      ${row}`));
    }
  }
  rows.push("", text("rep_text"));
  for (const line of buildReport(facts, choices).split("\n")) rows.push(...wrap(line, WIDTH - 6).map((row) => `  : ${row}`));
  rows.push(...wrap(text("rep_text_note"), WIDTH - 4).map((row) => `  ${row}`));
  rows.push(button("rep_copy"));
  rows.push(...wrap(fill("rep_form_note", { form_host: FORM_HOST }), WIDTH - 4).map((row) => `  ${row}`));
  rows.push(button("rep_form"));
  if (browser) {
    rows.push(...wrap(fill("rep_security", { form_host: FORM_HOST }), WIDTH - 4).map((row) => `  ${row}`));
    rows.push(button("rep_private"));
  } else {
    rows.push(...wrap(fill("rep_list_note", { form_host: FORM_HOST }), WIDTH - 4).map((row) => `  ${row}`));
    rows.push(button("rep_list"));
  }
  return frame(rows);
}

// ---------- What a screen reader is given (NA) ----------

// Each row: the thing, its type, its name, and the strings that are its
// description or that are said (`says`); `also` holds strings that the row
// covers in another way, which its note says. A name may end in "*" or hold
// one, and then stands for every string whose name fits. `shows` picks the
// strings that the table of section 13 prints for such a row.
export const SPOKEN = [
  { thing: "The line, when it appears", type: "Status", name: null, says: ["line_video", "line_calls", "line_screen", "line_pdf", "line_scheme", "line_refused*"], shows: ["line_video"], note: "(the line's sentence, whichever it is; said once, and focus does not move)" },
  { thing: "\"Copy the address\", on the line for a kind of address", type: "Button", name: "line_copy", says: [] },
  { thing: "After it is pressed", type: "Status", name: null, says: ["line_copied"] },
  { thing: "The line's button \"Close\"", type: "Button", name: "line_close_name", says: [], also: ["line_close"], note: "The one button whose name is longer than its words, so that it says what it closes" },
  { thing: "The reload button while a page loads", type: "Button", name: "load_stop", says: [] },
  { thing: "A load starts", type: "Status", name: null, says: ["load_status"] },
  { thing: "A load ends", type: "Status", name: null, says: ["load_done"] },
  { thing: "The person stops a load", type: "Status", name: null, says: ["load_stopped"] },
  { thing: "A page for a load that failed, when it appears", type: "Document", name: "fail_*_h", says: ["fail_*_b", "fail_empty_b_means", "fail_*_t"], shows: ["fail_unreadable_h", "fail_unreadable_b", "fail_unreadable_t"], note: "(its heading is its name; what happened and what to try are its description)" },
  { thing: "\"Try again\"", type: "Button", name: "fail_try", says: [] },
  { thing: "\"Report this site\"", type: "Button", name: "fail_report", says: [], note: "It opens the report in a new tab and sends nothing (NR1)" },
  { thing: "\"Details\"", type: "Button", name: "fail_details", says: ["fail_details_note"], note: "(and whether it is open; the engine's words follow it as text that can be read and selected)" },
  { thing: "The certificate warning, when it appears", type: "Document", name: "cert_h", says: ["cert_b", "cert_dates", "cert_name", "cert_self", "cert_issuer", "cert_other", "cert_nothing"], shows: ["cert_h", "cert_b", "cert_dates", "cert_nothing"], note: "(the reason is whichever applies)" },
  { thing: "\"Go back\"", type: "Button", name: "cert_back", says: [] },
  { thing: "\"More\"", type: "Button", name: "cert_more", says: ["cert_details"], note: "(and whether it is open; the description is given once it is. The engine's words, where there are some, follow under their sentence as text that can be read and selected)" },
  { thing: "\"Report this site\", under \"More\"", type: "Button", name: "fail_report", says: ["cert_report"] },
  { thing: "The button to go on", type: "Button", name: "cert_go", says: ["cert_go_note"], note: "(with the words for the kind of window)" },
  { thing: "Where there is no way past: said when \"More\" opens", type: "Status", name: null, says: ["cert_hsts"] },
  { thing: "The page that asks, when it appears", type: "Document", name: "http_h", says: ["http_b_none", "http_b_cert", "http_why_typed", "http_why_setting"], shows: ["http_h", "http_b_none", "http_why_setting"], note: "(whichever two apply)" },
  { thing: "Its third button", type: "Button", name: "http_go", says: ["http_risk", "http_holds"], note: "(with the words for the kind of window)" },
  { thing: "\"Report this site\", on the page that asks", type: "Button", name: "fail_report", says: ["http_report"] },
  { thing: "The report page", type: "Document", name: "rep_title_*", says: ["rep_intro", "rep_known", "rep_private_window"], shows: ["rep_title_site", "rep_intro", "rep_known", "rep_private_window"], note: "(the second only when the site is on the list, the third only from a private window)" },
  { thing: "The choices", type: "RadioGroup", name: "rep_problem", says: [], also: ["rep_p_*", "rep_b_*"], note: "Each choice is a `RadioButton` with its words as its name" },
  { thing: "The description", type: "TextInput", name: "rep_describe", says: ["rep_describe_note"] },
  { thing: "The ticks", type: "Group", name: "rep_add", says: [], also: ["rep_t_*"], note: "Each tick is a `CheckBox` with its words as its name" },
  { thing: "The report's text", type: "MultilineTextInput", name: "rep_text", says: ["rep_text_note"], note: "(read-only; its value is the report, and it changes without being said)" },
  { thing: "\"Copy the report\"", type: "Button", name: "rep_copy", says: [] },
  { thing: "After it is pressed", type: "Status", name: null, says: ["rep_copied"] },
  { thing: "\"Open the public form\"", type: "Button", name: "rep_form", says: ["rep_form_note"] },
  { thing: "\"Open the public list of sites\"", type: "Button", name: "rep_list", says: ["rep_list_note"] },
  { thing: "\"Open the private form\"", type: "Button", name: "rep_private", says: ["rep_security"] },
];

// ---------- Keys (NK) ----------

// The stops of the Tab key on each screen, in order. Text that is not a
// control is no stop (NA2 gives it to a description instead).
export function stops(screen, state = {}) {
  if (screen === "line") return [...state.line.buttons];
  if (screen === "failure") return [...state.page.buttons];
  if (screen === "certificate") return [...certificateWarning(state).buttons];
  if (screen === "ask") return [...askPage({ host: "example.org", why: "typed", met: "none" }).buttons];
  if (screen === "report") {
    const browser = state.facts.kind === "browser";
    return [
      "rep_problem",
      "rep_describe",
      ...ticksOffered(state.facts).map((tick) => `rep_t_${tick}`),
      "rep_text",
      "rep_copy",
      "rep_form",
      browser ? "rep_private" : "rep_list",
    ];
  }
  throw new Error(`no screen ${screen}`);
}

// Presses keys on a screen and says where focus ends. Tab and Shift+Tab go
// round; Enter or Space on "More" or "Details" opens or closes it and keeps
// focus there (NK3); on another button they press it, which ends the run.
export function press(screen, state, keys, start) {
  let current = { ...state };
  let order = stops(screen, current);
  let at = order.indexOf(start);
  let detailsOpen = false;
  if (at < 0) throw new Error(`${start} is no stop of ${screen}`);
  for (const key of keys) {
    if (key === "Tab") at = (at + 1) % order.length;
    else if (key === "Shift+Tab") at = (at - 1 + order.length) % order.length;
    else if (key !== "Enter" && key !== "Space") throw new Error(`no key ${key}`);
    else if (order[at] === "cert_more") {
      current = { ...current, open: !current.open };
      order = stops(screen, current);
      at = order.indexOf("cert_more");
    } else if (order[at] === "fail_details") detailsOpen = !detailsOpen;
    else return { focus: order[at] === "line_close" ? "the page" : order[at], pressed: order[at], open: Boolean(current.open), detailsOpen }; // NK5: the line is gone, and focus is on the page
  }
  return { focus: order[at], pressed: null, open: Boolean(current.open), detailsOpen };
}
