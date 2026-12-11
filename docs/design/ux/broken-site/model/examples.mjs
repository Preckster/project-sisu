// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Prints the tables and drawings of ../../broken-site.md, each under
// "== Section ... ==", and ends with the model's own checks.
// Run it with: node examples.mjs
// After a change that is meant: node examples.mjs --record

import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import {
  ACTS,
  BLOCKED_LIMIT,
  BROWSER_PROBLEMS,
  CANNOT_OPEN,
  CAUSES,
  CERT_REASONS,
  ENGINE_ERRORS,
  FAILURES,
  FEATURES,
  FORM_ADDRESS,
  FORM_HOST,
  LIST_ADDRESS,
  LIST_COLUMNS,
  PRIVATE_FORM_ADDRESS,
  SITE_PROBLEMS,
  SPOKEN,
  STATES,
  STRINGS,
  TEXT_LIMIT,
  TICKS,
  acceptCertificate,
  buildReport,
  cannotOpen,
  certificateWarning,
  chooseReason,
  closeBrowser,
  closeLastPrivateWindow,
  closeLine,
  drawFailure,
  drawLine,
  drawReport,
  drawWarning,
  engineWords,
  failurePage,
  fill,
  formAddress,
  hostClass,
  kindFromEngine,
  knownSite,
  lineShown,
  linesFor,
  listCopy,
  meaning,
  navigate,
  newMemory,
  press,
  remember,
  shorten,
  siteName,
  stops,
  text,
  ticksOffered,
  tidy,
  triage,
  until,
  warningShown,
} from "./model.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const record = process.argv.includes("--record");
const problems = [];
const check = (condition, message) => {
  if (!condition) problems.push(message);
};
const same = (got, wanted) => JSON.stringify(got) === JSON.stringify(wanted);
const throws = (action) => {
  try {
    action();
  } catch {
    return true;
  }
  return false;
};
let printed = "";
const say = (line = "") => {
  printed += `${line}\n`;
  console.log(line);
};
const section = (name) => say(`\n== ${name} ==\n`);
const table = (head, rows) => {
  say(`| ${head.join(" | ")} |`);
  say(`| ${head.map(() => "---").join(" | ")} |`);
  for (const row of rows) say(`| ${row.join(" | ")} |`);
};
const quoted = (words) => `"${words}"`;
const shownAs = (id) => text(id).replace("{host}", "example.org").replace("{form_host}", FORM_HOST);
const names = (ids) => (ids.length ? ids.map((id) => quoted(shownAs(id))).join(", ") : "none");

// A drawing, read back: its rows without the frame, its words as one line,
// and the buttons in it, in order.
const inner = (drawing) => drawing.split("\n").slice(1, -1).map((row) => row.slice(2, -2).trimEnd());
const flatten = (drawing) => inner(drawing).map((row) => row.replace(/^\s*: /, "").trim()).join(" ").replace(/\s+/g, " ");
const buttonsIn = (drawing) => [...flatten(drawing).matchAll(/\[ (.+?) \](?= |$)/g)].map((match) => match[1]);
const inOrder = (words, pieces) => {
  let from = 0;
  for (const piece of pieces) {
    const at = words.indexOf(piece, from);
    if (at < 0) return false;
    from = at + piece.length;
  }
  return true;
};

// ---------- What the examples stand on (all of it made up) ----------

const LIST = [
  { site: "video.example", what: "Films do not play: the site needs protected video", cause: "the engine", state: "confirmed", since: "2027-03-02", issue: 9001, fixedIn: "" },
  { site: "shop.example", what: "The basket stays empty", cause: "the blocker", state: "fixed", since: "2027-02-11", issue: 9002, fixedIn: "1.4.1" },
  { site: "bank.example", what: "Answers \"browser not supported\" to this browser's name", cause: "refuses this browser", state: "site contacted", since: "2027-02-20", issue: 9003, fixedIn: "" },
  { site: "mail.example", what: "Answers with an empty page to this browser's name", cause: "refuses this browser", state: "confirmed", since: "2027-03-01", issue: 9004, fixedIn: "" },
  { site: "blog.example", what: "The archive page is broken in every browser", cause: "the site itself", state: "confirmed", since: "2027-03-04", issue: 9005, fixedIn: "" },
];
const COPY = listCopy(LIST);

const BLOCKED = [
  "https://tracker.example/pixel.gif?n=1",
  "https://tracker.example/pixel.gif?n=2",
  "https://tracker.example/collect",
  "https://tracker.example/collect",
  "https://tracker.example/collect",
  "wss://live.tracker.example/socket",
  "https://ads.example.net/banner.js",
  "https://ads.example.net/banner.js",
  "https://cdn.example.net/track.js",
  "https://ads.example.net/frame.html?visitor=SECRET5",
  "https://stats.example.com/analytics.js",
];

const FACTS = {
  kind: "site",
  host: "www.example.org",
  address: "https://www.example.org/guide/start?session=SECRET1#SECRET2",
  mode: "privacy-first",
  cookies: "blocked",
  httpsOnly: true,
  clearOnClose: true,
  blocking: "on",
  blocked: BLOCKED,
  listsDate: "2 March 2027",
  asked: ["the location"],
  engineSaid: null,
  shown: null,
  known: false,
  windowKind: "ordinary",
};

// Words written here a second time, so that a check does not ask the model
// what the model should say.
const UNTIL = { ordinary: "until you close the browser", private: "until the last private window is closed" };
const LONG_HOST = "a-site-with-a-very-long-name-that-goes-on-and-on-and-on-for-a-good-while.example";
const TICK_WORDS = {
  page: "The address of the page: its path stays, and what follows a ? or a # is left out",
  blocked: "The addresses that were blocked on this page, each without what follows a ? or a #",
  lists: "The date of the blocker's lists in use",
  asked: "What this page asked for and did not get",
  engine: "What the browser's engine reported, in its own words, with what follows a ? or a # left out of each address",
};
// What the page that asks says, for one host.
const ASK = {
  none: (host) => `This browser asked for https://${host} and got no answer. The site may have no encryption, or someone on the network may be blocking it.`,
  badcert: (host) => `This browser asked for https://${host}, and the certificate that arrived could not be checked. The site may have no working encryption, or someone on the network may be standing in for it.`,
  bare: "You typed no http:// or https://, so this browser tried encryption first.",
  http: "You are asked because this browser is set to try encryption first.",
  risk: "Without encryption, anyone on the network between you and this site can read and change what you send and receive.",
  holds: (host, windowKind) => `If you open it, this browser goes on opening ${host} without encryption ${UNTIL[windowKind]}.`,
  report: (host) => `If https://${host} opens in another browser on this computer, report the site.`,
};
// Every row of a drawing is as wide as its frame.
const framed = (drawing, label) => {
  for (const row of drawing.split("\n")) check(row.length === 80, `${label}: a row of the drawing is ${row.length} characters wide`);
};
// The words of a drawing with no space in them, so that a part can be looked
// for whatever the row at which it wraps.
const packed = (words) => words.replace(/\s+/g, "");
const LINE_SENTENCES = {
  video: "This browser cannot play protected video yet.",
  calls: "This browser cannot make calls yet.",
  screen: "This browser cannot share your screen yet.",
  pdf: "This browser cannot show PDF files yet.",
};

// ---------- Section 3: every case ----------

section("Section 3: every case");
{
  const failure = (kind) => failurePage({ kind, host: "example.org", status: 404, port: 25 }).heading;
  const CASES = [
    ["A page is handed protected video to play (before phase 4 of the roadmap)", "A line under the toolbar", text("line_video"), "4"],
    ["A page tries to set up a call, or asks to share the screen (before phase 5 of the roadmap, which is proposed)", "A line under the toolbar", `${text("line_calls")} / ${text("line_screen")}`, "4"],
    ["The tab is sent to a PDF file", "A line under the toolbar", text("line_pdf"), "4"],
    ["A site that the list in the browser names as refusing this browser by name", "A line under the toolbar", fill("line_refused", { site: "mail.example" }), "4, 11"],
    ["A site refuses this browser by name, and the list does not name it", "Nothing from the browser: it cannot tell (NM2). The person reports it from the site button", text("rep_p_refused"), "4, 9"],
    ["The person types an address of a kind the browser cannot open", "The Enter line of the address field", fill("line_scheme", { kind: "ftp" }), "4"],
    ["A page sends the tab to such an address", "A line under the toolbar; the tab stays on the page", fill("line_scheme", { kind: "mailto" }), "4"],
    ["The name of the host cannot be looked up", "A page of ours, once the engine tells this case from others (NP7); until then, the page of row 18", failure("name"), "5"],
    ["The computer has no network", "The same", failure("offline"), "5"],
    ["The host does not answer", "The same", failure("connect"), "5"],
    ["The connection breaks off while the page arrives", "The same", failure("cut"), "5"],
    ["The site answers every request by pointing elsewhere", "A page of ours", failure("redirect"), "5"],
    ["The site's answer cannot be read", "A page of ours", failure("unreadable"), "5"],
    ["The site answers with an error and sends no page", "A page of ours, once the engine tells the window of such an answer (NP7); until then the tab shows the empty answer", failure("empty"), "5"],
    ["The address names a port that browsers do not connect to", "A page of ours", failure("port"), "5"],
    ["A `file:` address names no file that can be read", "A page of ours", failure("file"), "5"],
    ["The part of the browser that shows the page stops", "A page of ours", failure("crash"), "5"],
    ["The load fails and the engine gives no reason that has a row above", "A page of ours", failure("unknown"), "5"],
    ["The site's certificate cannot be checked", "A warning, with the way back first", fill("cert_h", { host: "example.org" }), "6"],
    ["A name typed without `https://` does not answer with encryption", "The page that asks", fill("http_h", { host: "example.org" }), "7"],
    ["An `http:` address, where encryption is tried first, does not answer with encryption", "The page that asks", fill("http_h", { host: "example.org" }), "7"],
    ["A page is slow to load", "The reload button is a stop button, and a thin line under the toolbar moves", text("load_stop"), "8.1"],
    ["The blocker stops a request of the page", "No message. The number on the site button, and the list behind \"Show\"", "(the site button's words)", "8.2"],
    ["A page asks for something without a click, and is refused quietly", "No message. A row in the site button's panel", "(the words of permission prompts)", "8.2"],
    ["A dangerous site", "Nothing: the browser has no protection of that kind yet, and says so where it is asked", "(none yet)", "8.3"],
    ["The whole browser stops", "At the next start, the question of #177. Not this document's", "(the words of #177)", "8.2"],
  ];
  table(["#", "What happens", "What the person sees", "Its first words", "Section"], CASES.map((row, index) => [index + 1, ...row]));
  check(CASES.length === 26, "section 3 no longer has 26 cases");
}

// ---------- Section 4.2: the sentences of the line ----------

section("Section 4.2: the sentences of the line");
table(
  ["What the browser cannot do", "The line reads", "Its buttons", "Shown when", "Not shown when", "In the roadmap"],
  [
    ...FEATURES.map((feature) => [feature.what, text(feature.string), names(["line_close"]), feature.needs, feature.notEnough, feature.roadmap]),
    ["Open a kind of address", fill("line_scheme", { kind: "mailto" }), names(["line_copy", "line_close"]), "A page sends the tab to an address of that kind", "A part of a page asks for such an address: that is the page's matter", "not planned"],
    ["Get into a site that refuses it by name", fill("line_refused", { site: "mail.example" }), names(["line_close"]), "The list in the browser names the site, with the cause \"refuses this browser\"", "The site is not on that list: the browser reads no page to guess", "a privacy commitment: such sites are contacted and listed"],
    ["The same, once the site has been written to", fill("line_refused_asked", { site: "bank.example" }), names(["line_close"]), "The row's state is \"site contacted\"", "", ""],
  ],
);
check(same(FEATURES.map((feature) => feature.id), Object.keys(LINE_SENTENCES)), "the things the browser cannot do yet are not the four of section 4.2");
for (const feature of FEATURES) check(text(feature.string) === LINE_SENTENCES[feature.id], `${feature.string} is not the sentence written in the examples`);

section("Section 4.2: kinds of address");
table(
  ["The address", "The browser", "The sentence"],
  ["ftp://files.example/a.zip", "mailto:ana@example.org", "TEL:112", "magnet:?xt=urn:btih:abc", "view-source:https://example.org/", "steam://run/440", "https://example.org/", "about:settings", "javascript:alert(1)", "example.org", "localhost:8080"].map((address) => {
    const kind = cannotOpen(address);
    return [`\`${address}\``, kind ? "cannot open it" : "has another rule for it", kind ? fill("line_scheme", { kind }) : ""];
  }),
);
// Written out here, from rule S5 of the address field, and not taken from the model.
for (const kind of ["ftp", "mailto", "tel", "sms", "magnet", "ws", "wss", "irc", "ssh", "git", "view-source"]) check(cannotOpen(`${kind}:x`) === kind, `${kind}: is not refused`);
check(CANNOT_OPEN.length === 11, "the model no longer names eleven kinds of address");
check(cannotOpen("steam://run/440") === "steam", "an unknown kind with :// is not refused");
check(cannotOpen("FTP://files.example/") === "ftp" && cannotOpen("MailTo:ana@example.org") === "mailto", "the kind of address is not written in small letters (NM8)");
for (const address of ["http://example.org/", "https://example.org/", "file:///home/ana/a.html", "about:settings", "data:text/plain,a", "blob:https://example.org/1", "localhost:8080", "example.org:8080/a", "example.org", "www.example.org/a?b"]) check(cannotOpen(address) === null, `${address}: an address the browser can open is refused (NM8)`);
check(cannotOpen("javascript:alert(1)") === null && cannotOpen("JavaScript://x%0aalert(1)") === null, "javascript: gets the sentence for kinds of address; the address field's rule S3 has its own");

// ---------- Section 4.3: lines, worked ----------

section("Section 4.3: lines, worked");
{
  const ROWS = [
    ["films.example", [{ feature: "video", used: false }], [], "A page asks whether protected video is supported, and plays nothing", null],
    ["films.example", [{ feature: "video", used: true }], [], "The page is handed protected video to play", LINE_SENTENCES.video],
    ["films.example", [{ feature: "video", used: true }], ["films.example|video"], "The same, after the person closed the line on this site earlier", null],
    ["other.example", [{ feature: "video", used: true }], ["films.example|video"], "Another site does the same", LINE_SENTENCES.video],
    ["meet.example", [{ feature: "calls", used: false }], [], "A page looks for the call feature while it loads, with no click", null],
    ["meet.example", [{ feature: "calls", used: true }], [], "The person presses \"Join\", and the page tries to set up a call", LINE_SENTENCES.calls],
    ["meet.example", [{ feature: "calls", used: true }, { feature: "screen", used: true }], [], "Then the person presses \"Share screen\"", LINE_SENTENCES.calls],
    ["meet.example", [{ feature: "calls", used: true }, { feature: "screen", used: true }], ["meet.example|calls"], "The person closes the line", LINE_SENTENCES.screen],
    ["docs.example", [{ feature: "pdf", used: true }], [], "The person clicks a link to a PDF file", LINE_SENTENCES.pdf],
    ["www.mail.example", [], [], "A page of a site that the list names as refusing this browser", "mail.example turned this browser away when this version was made."],
    ["bank.example", [{ feature: "video", used: true }], [], "A site on the list, written to, that also needs protected video", "bank.example turned this browser away when this version was made. Its owners have been asked to stop."],
    ["shop.example", [], [], "A site whose row in the list is fixed", null],
    ["video.example", [], [], "A site on the list for another cause than refusing", null],
    ["example.org", [{ sentTo: "mailto:ana@example.org" }], [], "The person clicks a link to an e-mail address", "This browser cannot open `mailto` addresses."],
    ["example.org", [{ sentTo: "mailto:ana@example.org" }, { sentTo: "tel:112" }], ["example.org|address:mailto"], "The person closes that line, and clicks a link to a telephone number", "This browser cannot open `tel` addresses."],
    ["example.org", [{ sentTo: "https://example.net/" }], [], "The person clicks a link to another site", null],
  ];
  table(
    ["#", "Site", "What happens", "The line"],
    ROWS.map(([host, events, closed, what, wanted], index) => {
      const line = lineShown({ host, events, listCopy: COPY, closed });
      check((line?.sentence ?? null) === wanted, `section 4.3, row ${index + 1}: the line is "${line?.sentence ?? "none"}"`);
      return [index + 1, `\`${host}\``, what, line ? line.sentence : "none"];
    }),
  );
  // NM4: the order, whatever the order of arrival; and no sentence twice.
  const EVERYTHING = [{ sentTo: "tel:1" }, { feature: "pdf", used: true }, { feature: "screen", used: true }, { sentTo: "mailto:a@example.org" }, { feature: "calls", used: true }, { feature: "video", used: true }, { sentTo: "tel:2" }, { feature: "pdf", used: true }, { feature: "video", used: true }];
  const ALL_IDS = ["refused", "video", "calls", "screen", "pdf", "address:tel", "address:mailto"];
  const ids = (state) => linesFor({ events: EVERYTHING, listCopy: COPY, ...state }).map((line) => line.id);
  check(same(ids({ host: "bank.example" }), ALL_IDS), `lines are not in the order of NM4, or one is there twice: ${ids({ host: "bank.example" }).join()}`);
  check(same(ids({ host: "example.org" }), ALL_IDS.slice(1)), "a site that is not on the list gets other lines than the six of its events");
  // NM6: closing a line closes that sentence, for that site, in that kind of window.
  for (const id of ALL_IDS) {
    for (const host of ["bank.example", "www.bank.example"]) {
      const line = linesFor({ host, events: EVERYTHING, listCopy: COPY }).find((entry) => entry.id === id);
      const memory = closeLine(newMemory(), "ordinary", host, line);
      const rest = ALL_IDS.filter((other) => other !== id);
      check(same(ids({ host: "bank.example", closed: memory.ordinary.closed }), rest) && same(ids({ host: "login.bank.example", closed: memory.ordinary.closed }), rest), `${id}, closed on ${host}: it comes back on a page of the site, or another line goes with it (NM6)`);
      check(same(ids({ host: "mail.example", closed: memory.ordinary.closed }), ALL_IDS), `${id}, closed on ${host}: it is closed on another site too (NM6)`);
      check(same(ids({ host: "bank.example", closed: memory.private.closed }), ALL_IDS), `${id}, closed in an ordinary window: it is closed in a private window too (NM6)`);
      const inPrivate = closeLine(memory, "private", host, line);
      check(inPrivate.private.closed.length === 1 && closeLastPrivateWindow(inPrivate).private.closed.length === 0 && same(closeLastPrivateWindow(inPrivate).ordinary.closed, memory.ordinary.closed), `${id}: what a private window closed outlives the last private window, or takes the ordinary windows' with it (NM6)`);
      check(closeBrowser(inPrivate).ordinary.closed.length === 0 && closeBrowser(inPrivate).private.closed.length === 0, `${id}: a closed line outlives the browser (NM6)`);
    }
  }
  for (const feature of FEATURES) check(lineShown({ host: "a.example", events: [{ feature: feature.id, used: false }], listCopy: COPY }) === null, `${feature.id}: a question about support brings the line (NM7)`);
  // NM2: only a site that the list names, for that cause.
  for (const row of LIST) {
    const line = lineShown({ host: `www.${row.site}`, events: [], listCopy: COPY });
    check(Boolean(line) === (row.cause === "refuses this browser" && row.state !== "fixed"), `${row.site} (${row.cause}, ${row.state}): the line is ${line ? "shown" : "not shown"} (NM2)`);
  }
  for (const host of ["notmail.example", "mail.example.org", "xmail.example", "example.org", "mail", "example", "ample"]) check(lineShown({ host, events: [], listCopy: COPY }) === null, `${host} is said to refuse the browser, and the list does not name it (NM2)`);
  // NM9: the buttons of a line.
  for (const line of linesFor({ host: "bank.example", events: EVERYTHING, listCopy: COPY })) check(same(line.buttons, line.id.startsWith("address:") ? ["line_copy", "line_close"] : ["line_close"]), `${line.id}: the line's buttons are ${line.buttons.join()} (NM9)`);
  check(lineShown({ host: "example.org", events: [{ sentTo: "mailto:ana@example.org" }], listCopy: COPY }).copies === "mailto:ana@example.org", "\"Copy the address\" copies something else than the address the tab was sent to (NM9)");
}

{
  // NM9: what is copied is the address as the page wrote it, whole; where the
  // tab was sent to one kind more than once, the last; and every kind of
  // address that cannot be opened has the button, named in S5 or not.
  const at = (events) => linesFor({ host: "example.org", events, listCopy: COPY });
  check(at([{ sentTo: "mailto:ana@example.org?subject=Hello#x" }])[0].copies === "mailto:ana@example.org?subject=Hello#x", "\"Copy the address\" copies a shortened address (NM9)");
  check(same(at([{ sentTo: "tel:1" }, { sentTo: "mailto:a@example.org" }, { sentTo: "tel:2" }]).map((line) => `${line.id} ${line.copies}`), ["address:tel tel:2", "address:mailto mailto:a@example.org"]), "sent twice to one kind of address, the line does not copy the last (NM9)");
  for (const [address, kind] of [["steam://run/440", "steam"], ["Steam://run/440", "steam"], ["MAILTO:a@example.org", "mailto"], ["View-Source:https://example.org/", "view-source"]]) {
    const lines = at([{ sentTo: address }]);
    check(cannotOpen(address) === kind && lines.length === 1 && lines[0].id === `address:${kind}` && same(lines[0].buttons, ["line_copy", "line_close"]) && lines[0].sentence === `This browser cannot open \`${kind}\` addresses.`, `${address}: the line, its kind or its buttons are wrong (NM8, NM9)`);
  }
  // NM6: a site is one site, however its name is written; a numeric address is itself.
  const video = [{ feature: "video", used: true }];
  const closedOn = (host) => closeLine(newMemory(), "ordinary", host, lineShown({ host, events: video, listCopy: COPY })).ordinary.closed;
  const shown = (host, closed) => lineShown({ host, events: video, listCopy: COPY, closed }) !== null;
  check(!shown("192.168.1.1", closedOn("192.168.1.1")) && shown("10.0.1.1", closedOn("192.168.1.1")) && shown("192.168.1.2", closedOn("192.168.1.1")) && shown("[fd00::2]", closedOn("[fd00::1]")), "a line closed on one numeric address is closed on another (NM6)");
  check(!shown("films.example", closedOn("WWW.Films.Example.")) && !shown("Films.Example.", closedOn("films.example")), "capitals or a dot at the end of a name make another site of it (NM6)");
  check(siteName("WWW.MAIL.EXAMPLE.") === "mail.example" && siteName("192.168.1.1") === "192.168.1.1" && siteName("printer") === "printer" && siteName("[fd00::1]") === "[fd00::1]", "the name of a site is taken wrongly from a host");
  check(knownSite(COPY, "WWW.MAIL.EXAMPLE.")?.site === "mail.example" && lineShown({ host: "Mail.Example.", events: [], listCopy: COPY })?.id === "refused", "a site on the list is not known when its name is written with capitals or a dot at the end (NL6)");
  // NM2: the sentence of a listed site, whatever else is closed.
  const refused = (host, closed) => linesFor({ host, events: video, listCopy: COPY, closed })[0].sentence;
  for (const closed of [[], ["bank.example|video"], ["mail.example|video"], ["other.example|refused"]]) {
    check(refused("bank.example", closed) === "bank.example turned this browser away when this version was made. Its owners have been asked to stop.", `with ${closed.join() || "nothing"} closed, the line of a site that was written to does not say so (NM2)`);
    check(refused("mail.example", closed) === "mail.example turned this browser away when this version was made.", `with ${closed.join() || "nothing"} closed, the line of a listed site is wrong (NM2)`);
  }
}

section("Section 4.4: the line, drawn");
{
  const LONG = "a-site-with-a-very-long-name-that-goes-on-and-on-and-on-for-a-good-while.example";
  const drawn = [
    [lineShown({ host: "films.example", events: [{ feature: "video", used: true }], listCopy: COPY }), true],
    [lineShown({ host: "bank.example", events: [], listCopy: COPY }), true],
    [lineShown({ host: "example.org", events: [{ sentTo: "mailto:ana@example.org" }], listCopy: COPY }), true],
    [lineShown({ host: LONG, events: [], listCopy: [{ site: LONG, cause: "refuses this browser", state: "site contacted" }] }), false],
    [lineShown({ host: "example.org", events: [{ sentTo: "view-source:https://example.org/" }], listCopy: COPY }), false],
  ];
  drawn.forEach(([line, print], index) => {
    const drawing = drawLine(line);
    if (print) {
      if (index) say("");
      say(drawing);
    }
    // NM3: every word of the sentence is there, and the buttons are on the first row.
    const rows = inner(drawing);
    const controls = line.buttons.map((id) => `[ ${text(id)} ]`).join(" ");
    check(rows[0].endsWith(controls), `drawing ${index + 1} of the line: its buttons are not at the end of the first row`);
    const back = [rows[0].slice(0, -controls.length), ...rows.slice(1)].join(" ").replace(/\s+/g, " ").trim();
    check(back === line.sentence || back.replace(/ /g, "") === line.sentence.replace(/ /g, ""), `drawing ${index + 1} of the line: the sentence is cut and not wrapped (NM3)`);
    for (const row of drawing.split("\n")) check(row.length === 80, `drawing ${index + 1} of the line: a row is ${row.length} characters wide`);
  });
  check(inner(drawLine(drawn[3][0])).length >= 3, "the long line of the examples no longer needs three rows");
  check(inner(drawLine(drawn[4][0])).length === 2 && drawn[4][0].buttons.length === 2, "the line with two buttons of the examples no longer needs two rows");
}

// ---------- Section 5.2: pages for a load that failed ----------

const FAILURE_BUTTONS = {
  name: ["fail_try", "fail_report"],
  offline: ["fail_try"],
  connect: ["fail_try", "fail_report"],
  cut: ["fail_try", "fail_report"],
  redirect: ["fail_try", "fail_report"],
  unreadable: ["fail_try", "fail_report"],
  empty: ["fail_try", "fail_report"],
  port: [],
  file: ["fail_try"],
  crash: ["fail_try", "fail_report"],
  unknown: ["fail_try", "fail_report"],
};

section("Section 5.2: pages for a load that failed");
{
  check(same(FAILURES.map((failure) => failure.kind), Object.keys(FAILURE_BUTTONS)), "the pages for a load that failed are not the eleven of section 5.2");
  const rows = FAILURES.map((failure) => {
    const page = failurePage({ kind: failure.kind, host: "example.org", status: 404, port: 25 });
    for (const engineSaid of [null, "Words of the engine"]) {
      const got = failurePage({ kind: failure.kind, host: "example.org", status: 404, port: 25, engineSaid });
      const label = `${failure.kind}${engineSaid ? ", with words of the engine" : ""}`;
      const wanted = [...FAILURE_BUTTONS[failure.kind], ...(engineSaid ? ["fail_details"] : [])];
      check(got.heading && got.happened && got.toTry, `${label}: a part of the page has no words`);
      check(same(got.buttons, wanted), `${label}: the buttons are ${got.buttons.join() || "none"} (NP3 to NP5)`);
      check(/report the site/.test(got.toTry) === got.buttons.includes("fail_report"), `${label}: the page speaks of a report and has no button for it, or has the button and does not say when to use it (NP4)`);
      check(got.focus === (wanted[0] ?? "the page"), `${label}: focus starts on ${got.focus} (NK2)`);
      check(same(got.details, engineSaid ? ["What the browser's engine reported, in its own words:", engineSaid] : []), `${label}: what stands behind "Details" is wrong (NP5)`);
      // The drawing, read back.
      const closed = drawFailure(got);
      const open = drawFailure(got, true);
      check(inner(closed)[0] === got.heading && inOrder(flatten(closed), [got.heading, got.happened, got.toTry]), `${label}: the drawing does not hold the heading, what happened and what to try, in that order (NP2)`);
      check(same(buttonsIn(closed), wanted.map((id) => text(id))), `${label}: the buttons in the drawing are ${buttonsIn(closed).join() || "none"}`);
      check(!flatten(closed).includes("Words of the engine"), `${label}: the engine's words are shown before "Details" is opened (NP5)`);
      check(flatten(open).includes("Words of the engine") === Boolean(engineSaid) && (!engineSaid || inOrder(flatten(open), ["[ Details ]", "in its own words:", "Words of the engine"])), `${label}: the engine's words are not under "Details" (NP5)`);
    }
    return [failure.kind, page.heading, page.happened, page.toTry, names(page.buttons)];
  });
  table(["Kind", "Heading", "What happened", "What to try", "Buttons"], rows);
  check(throws(() => failurePage({ kind: "port", host: "example.org" })), "a page is made with a hole where the port should be");
  // A long host and long words of the engine are on the page whole, and no row leaves the frame.
  const said = "word ".repeat(40).trim();
  for (const failure of FAILURES) {
    const page = failurePage({ kind: failure.kind, host: LONG_HOST, status: 404, port: 25, engineSaid: said });
    for (const open of [false, true]) {
      const drawing = drawFailure(page, open);
      framed(drawing, `${failure.kind}, with a long host`);
      for (const part of [page.heading, page.happened, page.toTry]) check(packed(flatten(drawing)).includes(packed(part)), `${failure.kind}, with a long host: a part of the page is cut in the drawing (NP2)`);
      check(packed(flatten(drawing)).includes(packed(said)) === open, `${failure.kind}: long words of the engine are cut, or shown before "Details" is opened (NP5)`);
    }
  }
  // NP5: the engine's words are one line, with their addresses shortened; nothing but spaces is nothing.
  const spaces = failurePage({ kind: "unreadable", host: "example.org", engineSaid: " \n\t " });
  check(!spaces.buttons.includes("fail_details") && spaces.details.length === 0, "words of the engine that are nothing but spaces bring \"Details\" (NP5)");
  check(failurePage({ kind: "unreadable", host: "example.org", engineSaid: "HTTP failure:\nhttps://ana:pw@example.org/a?token=T#f" }).details[1] === "HTTP failure: https://example.org/a", "the engine's words behind \"Details\" are not one line, or an address in them is whole (NP5, NR7)");
  // NK2: focus is on the first button, whichever it is, and on the page where there is none.
  check(failurePage({ kind: "port", host: "example.org", port: 25 }).focus === "the page" && failurePage({ kind: "port", host: "example.org", port: 25, engineSaid: "x" }).focus === "fail_details", "the page with no button of its own does not put focus on the page, or on \"Details\" where that is there (NK2)");
}

section("Section 5.3: what a number means");
table(
  ["The site's answer", "What happened reads"],
  [403, 404, 410, 429, 500, 503, 418].map((status) => [status, failurePage({ kind: "empty", host: "example.org", status }).happened]),
);
for (let status = 100; status < 700; status += 1) {
  const happened = failurePage({ kind: "empty", host: "example.org", status }).happened;
  const hasRow = [403, 404, 410, 429].includes(status) || (status >= 500 && status <= 599);
  check(happened.includes("which means") === hasRow && (meaning(status) !== null) === hasRow, `${status}: ${hasRow ? "the number has a row and gets no meaning" : "a number without a row is given a meaning"} (NP6)`);
  check(happened.includes(`the number ${status}`), `${status}: the page does not say which number the site answered with (NP6)`);
}
check(meaning(404) === "that there is no page at this address" && meaning(503) === meaning(500) && meaning(403) !== meaning(410), "the meanings of the numbers have moved");

section("Section 5.4: what the engine says today");
{
  table(["The engine's name for it", "Becomes", "Note"], ENGINE_ERRORS.map(([name, kind, note]) => [`\`${name}\``, kind === null ? "no page" : kind === "certificate warning" || kind === "line" ? kind : `the page "${kind}"`, note]));
  // Written here: every error that becomes something else than the page "unknown".
  const BECOMES = {
    LoadCancelled: null,
    SslValidation: "certificate warning",
    Crash: "crash",
    UnsupportedScheme: "line",
    TooManyRedirects: "redirect",
    Nosniff: "unreadable",
    MimeType: "unreadable",
    InvalidPort: "port",
    PartialResponseToNonRangeRequestError: "unreadable",
    DecompressionError: "unreadable",
  };
  check(ENGINE_ERRORS.length === 32, "the table of section 5.4 no longer has 32 rows");
  for (const [name, kind] of ENGINE_ERRORS) {
    const wanted = name in BECOMES ? BECOMES[name] : "unknown";
    check(kind === wanted && kindFromEngine(name) === wanted, `${name} becomes "${kind}" and not "${wanted}" (NP7)`);
  }
  check(kindFromEngine("ResourceLoadError", "file") === "file" && kindFromEngine("ResourceLoadError") === "unknown" && kindFromEngine("HttpError", "file") === "unknown", "a missing file is not told from another failure with a text");
  check(kindFromEngine("SomethingNew") === "unknown" && kindFromEngine("SomethingNew", "file") === "unknown", "an error the table does not know has no page");
  check(kindFromEngine("LocalDirectoryError", "file") === "unknown" && kindFromEngine("RedirectError") === "unknown", "a folder that is not listed, or one redirect that may not be followed, gets a page that says more than the engine does (NP7, NV3)");
  // The table has to hold every member of the engine's list, and no other.
  // What this finds is said beside the output and not in it, so that the
  // output is the same with and without the engine's file.
  const source = join(here, "../../../../../components/shared/net/lib.rs");
  if (existsSync(source)) {
    const body = /pub enum NetworkError \{([\s\S]*?)\n\}/.exec(readFileSync(source, "utf8"));
    const members = body ? [...body[1].matchAll(/^\s{4}([A-Z][A-Za-z]+)/gm)].map((match) => match[1]) : [];
    const listed = ENGINE_ERRORS.map((row) => row[0]);
    check(members.length > 0, "the engine's list of errors could not be read");
    check(members.join() === listed.join(), `the table of section 5.4 is not the engine's list: ${members.filter((m) => !listed.includes(m)).concat(listed.filter((m) => !members.includes(m))).join(", ")}`);
    console.error(`The engine's list was read from components/shared/net/lib.rs: ${members.length} members.`);
  } else {
    console.error("The engine's list was not read: components/shared/net/lib.rs is not in this copy of the repository.");
  }
}

section("Section 5.5: a page, drawn");
say(drawFailure(failurePage({ kind: "unreadable", host: "example.org", engineSaid: "Decompression error" })));
say("");
say(drawFailure(failurePage({ kind: "unreadable", host: "example.org", engineSaid: "Decompression error" }), true));
say("");
say(drawFailure(failurePage({ kind: "port", host: "example.org", port: 25 })));

// ---------- Section 6.2: certificate warnings, worked ----------

const CERT = { names: "example.org, www.example.org", issuer: "Example Trust Services", from: "3 March 2026", until: "3 June 2026" };
section("Section 6.2: certificate warnings, worked");
{
  const ROWS = [
    ["example.org", "dates", CERT, false, "ordinary"],
    ["example.org", "name", { ...CERT, names: "other.example" }, false, "ordinary"],
    ["router.home.arpa", "self", { ...CERT, names: "router.home.arpa", issuer: "router.home.arpa" }, false, "ordinary"],
    ["example.org", "issuer", { ...CERT, issuer: "Corporate Filter CA" }, false, "private"],
    ["example.org", "other", {}, false, "ordinary"],
    ["bank.example", "issuer", { ...CERT, names: "bank.example", issuer: "Corporate Filter CA" }, true, "ordinary"],
    ["bank.example", "dates", { ...CERT, names: "bank.example" }, true, "private"],
  ];
  table(
    ["#", "Host", "The site has asked always to be reached with encryption", "Window", "The reason reads", "Last under \"More\""],
    ROWS.map(([host, reason, certificate, alwaysEncrypted, windowKind], index) => {
      const page = certificateWarning({ host, reason, certificate, alwaysEncrypted, windowKind, open: true });
      return [index + 1, `\`${host}\``, alwaysEncrypted ? "yes" : "no", windowKind, page.lines[1], page.goOn ? `The button ${quoted(fill("cert_go", { host }))}, which holds ${until(windowKind)}` : "No button: there is no way past"];
    }),
  );
  // NC1 to NC6: every reason, with and without the site's own wish, open and
  // closed, for three hosts, with and without the certificate's details and
  // the engine's words, in both kinds of window. What is wanted is written here.
  const REASONS = { dates: "cert_dates", name: "cert_name", self: "cert_self", issuer: "cert_issuer", other: "cert_other" };
  check(same(Object.keys(CERT_REASONS), Object.keys(REASONS)), "the reasons of the warning are not the five of NC6, in its order");
  let warnings = 0;
  for (const reason of Object.keys(REASONS)) {
    for (const alwaysEncrypted of [false, true]) {
      for (const open of [false, true]) {
        for (const host of ["example.org", "192.168.1.1", "printer"]) {
          for (const certificate of reason === "self" ? [CERT, {}, { ...CERT, names: host, issuer: host }] : reason === "other" ? [CERT, {}] : [CERT]) {
            for (const engineSaid of [null, "Words of the engine"]) {
              for (const windowKind of ["ordinary", "private"]) {
                warnings += 1;
                const page = certificateWarning({ host, reason, certificate, alwaysEncrypted, open, engineSaid, windowKind });
                const label = `certificate warning (${reason}, ${host}, ${alwaysEncrypted ? "always encrypted" : "ordinary site"}, ${open ? "open" : "closed"}, ${windowKind} window${engineSaid ? ", words of the engine" : ""}${certificate.names ? "" : ", no details"})`;
                const values = { host, today: "11 December 2026", ...certificate };
                const items = [];
                if (open) {
                  if (certificate.names) items.push({ line: fill("cert_details", values) });
                  if (engineSaid) items.push({ line: "What the browser's engine reported, in its own words:" }, { line: engineSaid });
                  items.push({ line: fill("cert_report", values) }, { button: "fail_report" });
                  if (alwaysEncrypted) items.push({ line: fill("cert_hsts", values) });
                  else items.push({ line: fill("cert_go_note", { host, until: UNTIL[windowKind] }) }, { button: "cert_go" });
                }
                const buttons = ["cert_back", "fail_try", "cert_more", ...(open ? ["fail_report"] : []), ...(open && !alwaysEncrypted ? ["cert_go"] : [])];
                check(page.heading === fill("cert_h", values) && same(page.lines, [fill("cert_b", values), fill(REASONS[reason], values), "Nothing of yours has been sent to it."]), `${label}: the heading or one of the three parts above the buttons is wrong (NC1)`);
                check(page.focus === "cert_back" && page.buttons[0] === "cert_back", `${label}: the way back is not first, or does not have focus (NC2)`);
                check(same(page.buttons, buttons), `${label}: the buttons are ${page.buttons.join()} (NC3, NC4)`);
                check(same(page.items, items), `${label}: what stands under "More" is wrong, or in another order (NC3 to NC6)`);
                check(page.goOn === !alwaysEncrypted, `${label}: going on is ${page.goOn ? "offered" : "not offered"} (NC4)`);
                // The drawing, read back.
                const drawing = drawWarning(page, { host });
                check(same(buttonsIn(drawing), buttons.map((id) => fill(id, { host }))), `${label}: the buttons in the drawing are ${buttonsIn(drawing).join()}`);
                check(inOrder(flatten(drawing), [page.heading, ...page.lines, "[ More ]", ...items.map((item) => item.line ?? `[ ${fill(item.button, { host })} ]`)]), `${label}: the drawing does not hold the parts in their order`);
                check(flatten(drawing).includes("anyway") === (open && !alwaysEncrypted) && flatten(drawing).includes("no way past") === (open && alwaysEncrypted), `${label}: the drawing offers to go on where it may not, or does not say that there is no way past (NC4)`);
                framed(drawing, label);
              }
            }
          }
        }
      }
    }
  }
  say("");
  say(`${warnings} warnings were worked for the rules under the table.`);
  check(throws(() => certificateWarning({ host: "example.org", reason: "dates" })), "a warning about dates is made with no dates to show");
  // NC6: one reason is shown, the first of the order.
  check(chooseReason(["issuer", "dates"]) === "dates" && chooseReason(["self", "issuer"]) === "self" && chooseReason(["issuer", "name"]) === "name" && chooseReason(["name", "dates", "self"]) === "dates" && chooseReason([]) === "other" && chooseReason(["something new"]) === "other", "of two faults of a certificate, the wrong one is shown (NC6)");
  // NC5: what the person went on with is kept for one kind of window.
  let memory = remember(newMemory(), "private", "certificates", "example.org|certificate 1");
  memory = remember(remember(memory, "ordinary", "certificates", "example.net|certificate 2"), "ordinary", "certificates", "example.net|certificate 2");
  check(same(memory.ordinary.certificates, ["example.net|certificate 2"]) && same(memory.private.certificates, ["example.org|certificate 1"]), "a certificate that the person went on with is kept twice, or for the other kind of window (NC5)");
  check(closeLastPrivateWindow(memory).private.certificates.length === 0 && closeLastPrivateWindow(memory).ordinary.certificates.length === 1 && closeBrowser(memory).ordinary.certificates.length === 0, "a certificate that the person went on with is kept too long (NC5)");
  check(until("ordinary") === UNTIL.ordinary && until("private") === UNTIL.private, "the words for how long a choice holds have changed");
}

{
  // A long host, and long words of the engine, are on the warning whole.
  const page = certificateWarning({ host: LONG_HOST, reason: "dates", certificate: CERT, open: true, engineSaid: "word ".repeat(40) });
  const drawing = drawWarning(page, { host: LONG_HOST });
  framed(drawing, "the certificate warning, with a long host");
  for (const part of [page.heading, ...page.lines, "word ".repeat(40).trim(), ...page.items.map((item) => item.line ?? `[ ${fill(item.button, { host: LONG_HOST })} ]`)]) check(packed(flatten(drawing)).includes(packed(part)), "the certificate warning, with a long host: a part is cut in the drawing (NC1)");
  check(packed(flatten(drawing)).startsWith(packed(`This browser could not check that this is really ${LONG_HOST}`)), "the certificate warning, with a long host: the heading is cut (NC1)");
  // NC3: the engine's words under "More" are one line, with their addresses shortened; nothing but spaces is nothing.
  const lines = (engineSaid) => certificateWarning({ host: "example.org", open: true, engineSaid }).items.map((item) => item.line ?? item.button);
  check(lines(" \n ").length === lines(null).length && !lines(" \n ").includes("What the browser's engine reported, in its own words:"), "words of the engine that are nothing but spaces bring their sentence under \"More\" (NC3)");
  check(lines("SSL validation error:\nhttps://example.org/a?token=T")[1] === "SSL validation error: https://example.org/a", "the engine's words under \"More\" are not one line, or an address in them is whole (NC3, NR7)");
  // NC6: of any two faults, the first of the order, however they arrive.
  const ORDER = ["dates", "name", "self", "issuer", "other"];
  for (let first = 0; first < ORDER.length; first += 1) for (let second = first + 1; second < ORDER.length; second += 1) check(chooseReason([ORDER[second], ORDER[first]]) === ORDER[first] && chooseReason([ORDER[first], ORDER[second]]) === ORDER[first], `of ${ORDER[first]} and ${ORDER[second]}, the second is shown (NC6)`);
  // NC5: the warning is not shown again for the certificate the person went on
  // with, for that host, in that kind of window, until that kind of window is
  // gone; and it is always shown for a site that has no way past.
  const kept = acceptCertificate(acceptCertificate(newMemory(), "private", "example.org", "certificate 1"), "private", "example.org", "certificate 1");
  check(kept.private.certificates.length === 1 && kept.ordinary.certificates.length === 0, "in a private window, a certificate that the person went on with is kept twice, or kept for ordinary windows (NC5)");
  check(!warningShown(kept, "private", "example.org", "certificate 1"), "the warning is shown again for the certificate the person went on with (NC5)");
  check(warningShown(kept, "ordinary", "example.org", "certificate 1") && warningShown(kept, "private", "example.org", "certificate 2") && warningShown(kept, "private", "www.example.org", "certificate 1"), "going on holds for another kind of window, another certificate or another host (NC5)");
  check(warningShown(kept, "private", "example.org", "certificate 1", true), "a site that has no way past opens after an earlier answer (NC4)");
  check(warningShown(closeLastPrivateWindow(kept), "private", "example.org", "certificate 1") && warningShown(closeBrowser(kept), "private", "example.org", "certificate 1"), "going on outlives the last private window, or the browser (NC5)");
  // Everything that is remembered ends with the browser, in both kinds of window.
  let full = newMemory();
  for (const windowKind of ["ordinary", "private"]) for (const what of ["closed", "certificates", "answers"]) full = remember(remember(full, windowKind, what, "x"), windowKind, what, "x");
  check(same(full, { ordinary: { closed: ["x"], certificates: ["x"], answers: ["x"] }, private: { closed: ["x"], certificates: ["x"], answers: ["x"] } }), "something is remembered twice, or not at all, in one kind of window");
  check(same(closeBrowser(full), newMemory()) && same(closeLastPrivateWindow(full), { ordinary: full.ordinary, private: newMemory().private }), "something outlives the browser, or the last private window takes more or less than its own with it (NM6, NC5, NH4)");
}

section("Section 6.3: the warning, drawn");
say(drawWarning(certificateWarning({ host: "example.org", reason: "dates", certificate: CERT }), { host: "example.org" }));
say("");
say(drawWarning(certificateWarning({ host: "example.org", reason: "dates", certificate: CERT, open: true }), { host: "example.org" }));
say("");
say(drawWarning(certificateWarning({ host: "bank.example", reason: "issuer", certificate: { ...CERT, names: "bank.example", issuer: "Corporate Filter CA" }, alwaysEncrypted: true, open: true }), { host: "bank.example" }));

// ---------- Section 7.2: without encryption, worked ----------

section("Section 7.2: without encryption, worked");
{
  const HOW = { bare: "typed with no scheme", https: "`https:` in the address", http: "`http:` in the address" };
  const MEETS = { ok: "an answer", none: "no answer", badcert: "a certificate that cannot be checked" };
  const ROWS = [
    ["bare", "example.org", false, "ok", [], false, "loaded with encryption"],
    ["bare", "example.org", false, "none", [], false, "the page that asks"],
    ["bare", "example.org", false, "badcert", [], false, "the certificate warning"],
    ["bare", "example.org", false, "none", ["example.org"], false, "loaded without encryption"],
    ["bare", "example.org", false, "none", ["example.net", "www.example.org"], false, "the page that asks"],
    ["https", "example.org", true, "none", ["example.org"], false, "a page that says it could not be loaded"],
    ["https", "example.org", false, "badcert", [], false, "the certificate warning"],
    ["http", "example.org", false, "ok", [], false, "loaded without encryption"],
    ["http", "example.org", true, "ok", [], false, "loaded with encryption"],
    ["http", "example.org", true, "none", [], false, "the page that asks"],
    ["http", "example.org", true, "badcert", [], false, "the page that asks"],
    ["http", "example.org", true, "none", ["example.org"], false, "loaded without encryption"],
    ["http", "localhost", true, "none", [], false, "loaded without encryption"],
    ["http", "192.168.1.1", true, "ok", [], false, "loaded without encryption"],
    ["http", "printer", true, "none", [], false, "loaded without encryption"],
    ["http", "203.0.113.7", true, "none", [], false, "the page that asks"],
    ["http", "203.0.113.7", false, "ok", [], false, "loaded without encryption"],
    ["http", "bank.example", false, "ok", [], true, "loaded with encryption"],
    ["http", "bank.example", false, "none", [], true, "a page that says it could not be loaded"],
    ["bare", "bank.example", true, "none", ["bank.example"], true, "a page that says it could not be loaded"],
    ["http", "bank.example", true, "badcert", [], true, "the certificate warning"],
  ];
  table(
    ["#", "How the address arrived", "Host", "`connections.https_only`", "The site has asked always to be reached with encryption", "The try with encryption meets", "Agreed for, in this kind of window", "What happens"],
    ROWS.map(([asked, host, httpsOnly, encrypted, answers, alwaysEncrypted, wanted], index) => {
      const got = navigate({ asked, host, httpsOnly, encrypted, answers, alwaysEncrypted });
      check(got.result === wanted, `section 7.2, row ${index + 1}: ${got.result}`);
      const tried = got.tried === false ? "none is made" : MEETS[encrypted];
      return [index + 1, HOW[asked], `\`${host}\``, httpsOnly ? "on" : "off", alwaysEncrypted ? "yes" : "no", tried, answers.length ? answers.map((a) => `\`${a}\``).join(", ") : "nobody", got.result + (got.because ? ` (${got.because})` : "")];
    }),
  );
  // NH1 to NH8, over every combination. What should happen is worked out here
  // a second time, from the rules as they are written, and not taken from the
  // model; the two have to agree in every case.
  const HOSTS = ["example.org", "www.example.org", "203.0.113.7", "localhost", "app.localhost", "127.0.0.1", "[::1]", "10.0.0.5", "172.20.1.1", "192.168.1.1", "printer", "nas.local", "router.home.arpa", "build.internal", "site.test", "[fd00::1]", "[fe80::1]", "[2001:db8::1]"];
  const PUBLIC = ["example.org", "www.example.org", "203.0.113.7", "[2001:db8::1]"];
  const byTheRules = ({ asked, host, httpsOnly, encrypted, answers, alwaysEncrypted }) => {
    const withEncryption = { ok: "loaded with encryption", badcert: "the certificate warning", none: "a page that says it could not be loaded" };
    if (asked === "https") return { result: withEncryption[encrypted], tried: true, rule: "NH1" };
    if (alwaysEncrypted) return { result: withEncryption[encrypted], tried: true, rule: "NH8" };
    if (answers.includes(host)) return { result: "loaded without encryption", tried: false, rule: "NH4" };
    if (asked === "http" && !httpsOnly) return { result: "loaded without encryption", tried: false, rule: "NH3" };
    if (asked === "http" && !PUBLIC.includes(host)) return { result: "loaded without encryption", tried: false, rule: "NH5" };
    if (encrypted === "ok") return { result: "loaded with encryption", tried: true, rule: "NH2" };
    if (asked === "bare" && encrypted === "badcert") return { result: "the certificate warning", tried: true, rule: "NH6" };
    return { result: "the page that asks", tried: true, rule: "NH2" };
  };
  let swept = 0;
  for (const host of HOSTS) {
    for (const asked of ["bare", "https", "http"]) {
      if (asked === "bare" && !PUBLIC.slice(0, 2).includes(host)) continue; // rule S8 of the address field sends every other host in as http:
      for (const httpsOnly of [false, true]) {
        for (const encrypted of ["ok", "none", "badcert"]) {
          for (const answers of [[], [host], ["elsewhere.example"], [host.startsWith("www.") ? host.slice(4) : `www.${host}`], ["elsewhere.example", host], ["elsewhere.example", "third.example"]]) {
            for (const alwaysEncrypted of [false, true]) {
              for (const windowKind of ["ordinary", "private"]) {
                swept += 1;
                const state = { asked, host, httpsOnly, encrypted, answers, alwaysEncrypted, windowKind };
                const got = navigate(state);
                const wanted = byTheRules(state);
                const label = `${asked} ${host}, https_only ${httpsOnly ? "on" : "off"}, meets ${encrypted}, agreed for ${answers.join("+") || "nobody"}${alwaysEncrypted ? ", always encrypted" : ""}`;
                check(got.result === wanted.result, `${label}: ${got.result}, and by ${wanted.rule} it should be: ${wanted.result}`);
                check(got.tried === wanted.tried, `${label}: a try with encryption is ${got.tried ? "made" : "not made"} (${wanted.rule})`);
                check(Boolean(got.page) === (wanted.result === "the page that asks"), `${label}: the page that asks is ${got.page ? "made" : "missing"}`);
                if (got.page) {
                  const page = got.page;
                  check(page.heading === fill("http_h", { host }), `${label}: the heading of the page that asks names another host`);
                  const sentences = [ASK[encrypted](host), ASK[asked], ASK.risk, ASK.holds(host, windowKind)];
                  check(same(page.lines, sentences), `${label}: the page does not say what the try met, why the person is asked, what going on means, or how long the answer holds (NH4, NH7)`);
                  check(same(page.buttons, ["cert_back", "fail_try", "http_go", "fail_report"]) && page.focus === "cert_back", `${label}: the buttons of the page that asks are ${page.buttons.join()}, focus on ${page.focus} (NH7)`);
                  check(same(page.items, [{ line: ASK.report(host) }, { button: "fail_report" }]), `${label}: what stands under the buttons is wrong (NH7)`);
                  const drawing = drawWarning(page, { host });
                  check(same(buttonsIn(drawing), ["Go back", "Try again", `Open http://${host} without encryption`, "Report this site"]), `${label}: the buttons in the drawing are ${buttonsIn(drawing).join()}`);
                  check(inOrder(flatten(drawing), [`${host} could not be reached with encryption`, ...sentences, "[ Go back ]", `[ Open http://${host} without encryption ]`, ASK.report(host), "[ Report this site ]"]), `${label}: the drawing does not hold the sentences of the page, in their order (NH7)`);
                  framed(drawing, label);
                }
              }
            }
          }
        }
      }
    }
  }
  say("");
  say(`${swept.toLocaleString("en-GB")} navigations were worked for the rules under the table.`);
  for (const host of ["printer", "localhost", "203.0.113.7", "[2001:db8::1]", "192.168.1.1"]) for (const httpsOnly of [false, true]) for (const encrypted of ["ok", "none"]) check(throws(() => navigate({ asked: "bare", host, httpsOnly, encrypted })), `${host}: the model takes it as a name to which the address field adds https://, which its rule S8 never does`);
  {
    // A long host on the page that asks.
    const page = navigate({ asked: "http", host: LONG_HOST, httpsOnly: true, encrypted: "none", windowKind: "private" }).page;
    const drawing = drawWarning(page, { host: LONG_HOST });
    framed(drawing, "the page that asks, with a long host");
    for (const part of [page.heading, ...page.lines, `[ Open http://${LONG_HOST} without encryption ]`, ASK.report(LONG_HOST)]) check(packed(flatten(drawing)).includes(packed(part)), "the page that asks, with a long host: a part is cut in the drawing (NH7)");
  }
  // NH4: an answer is kept once, for one host, in one kind of window.
  let memory = remember(remember(newMemory(), "ordinary", "answers", "example.org"), "ordinary", "answers", "example.org");
  check(same(memory.ordinary.answers, ["example.org"]) && memory.private.answers.length === 0, "an answer is kept twice, or for the other kind of window (NH4)");
  check(navigate({ asked: "bare", host: "example.org", httpsOnly: false, encrypted: "none", answers: memory.private.answers }).result === "the page that asks", "an answer given in an ordinary window holds in a private window (NH4)");
  memory = remember(memory, "private", "answers", "example.net");
  check(closeLastPrivateWindow(memory).private.answers.length === 0 && same(closeLastPrivateWindow(memory).ordinary.answers, ["example.org"]) && closeBrowser(memory).ordinary.answers.length === 0, "an answer is kept too long (NH4)");
}

section("Section 7.3: hosts that are never asked about");
{
  const ROWS = [
    ["localhost", "this computer"],
    ["LOCALHOST", "this computer"],
    ["localhost.", "this computer"],
    ["app.localhost", "this computer"],
    ["127.0.0.1", "this computer"],
    ["127.255.255.254", "this computer"],
    ["[::1]", "this computer"],
    ["10.0.0.5", "the local network"],
    ["10.255.255.255", "the local network"],
    ["172.16.0.1", "the local network"],
    ["172.31.255.255", "the local network"],
    ["192.168.0.1", "the local network"],
    ["192.168.255.255", "the local network"],
    ["169.254.10.2", "the local network"],
    ["[fc00::1]", "the local network"],
    ["[FD00::1]", "the local network"],
    ["[fe80::1]", "the local network"],
    ["[febf::1]", "the local network"],
    ["printer", "the local network"],
    ["Printer", "the local network"],
    ["nas.local", "the local network"],
    ["nas.local.", "the local network"],
    ["router.home.arpa", "the local network"],
    ["build.internal", "the local network"],
    ["site.test", "the local network"],
    ["9.255.255.255", "public"],
    ["11.0.0.1", "public"],
    ["126.0.0.1", "public"],
    ["128.0.0.1", "public"],
    ["172.15.255.255", "public"],
    ["172.32.0.1", "public"],
    ["192.167.1.1", "public"],
    ["192.169.1.1", "public"],
    ["169.253.1.1", "public"],
    ["169.255.1.1", "public"],
    ["203.0.113.7", "public"],
    ["[2001:db8::1]", "public"],
    ["[fec0::1]", "public"],
    ["[fb00::1]", "public"],
    ["[fd::1]", "public"],
    ["example.org", "public"],
    ["localhost.example.org", "public"],
    ["local.example", "public"],
    ["site.contest", "public"],
    ["home.arpa.example", "public"],
    ["example.dev", "public"],
    ["ns.example.arpa", "public"],
    ["a.localhost.example.org", "public"],
    ["www.test.example.org", "public"],
    ["10.1.2.3.example.org", "public"],
    ["0.0.0.0", "public"],
    ["100.64.0.1", "public"],
    ["170.254.1.1", "public"],
    ["173.16.0.1", "public"],
    ["193.168.1.1", "public"],
    ["198.168.1.1", "public"],
    ["[fe7f::1]", "public"],
    ["[fd0::1]", "public"],
  ];
  table(["Host", "Counts as", "Asked about, where encryption is tried first"], ROWS.map(([host, wanted]) => {
    check(hostClass(host) === wanted, `${host} counts as ${hostClass(host)} (NH5)`);
    return [`\`${host}\``, hostClass(host), hostClass(host) === "public" ? "yes" : "no"];
  }));
}

section("Section 7.4: the page that asks, drawn");
say(drawWarning(navigate({ asked: "bare", host: "example.org", httpsOnly: false, encrypted: "none" }).page, { host: "example.org" }));
say("");
say(drawWarning(navigate({ asked: "http", host: "example.org", httpsOnly: true, encrypted: "badcert", windowKind: "private" }).page, { host: "example.org" }));

// ---------- Section 9.2: the parts of a report ----------

section("Section 9.2: the parts of a report");
table(
  ["Part", "In the report", "Its line", "Where the browser has it from"],
  [
    ["What kind of report it is", "always", text("rt_head_site"), "How the report page was opened"],
    ["The host of the page", "always", text("rt_site"), "The address of the tab the report was opened from, at that moment"],
    ["What goes wrong", "always; \"not said\" until a choice is made", text("rt_problem"), "The person's choice on the report page"],
    ["A description", "only if the person writes one", text("rt_description"), `What the person types, as one line of at most ${TEXT_LIMIT.toLocaleString("en-GB")} characters`],
    ["What the browser showed", "only when a line of section 4, a page of ours or a warning was on screen in that tab", text("rt_shown"), "The line or the heading that was on screen: a sentence of this document"],
    ["The browser's version and the kind of computer", "always", text("rt_browser"), "The running browser. The kind of computer is the one a download of an update names (own requests, request O3)"],
    ["The protection mode and its three working settings", "always", text("rt_protection"), "The settings, as they stand"],
    ["Whether blocking is on for the site", `always: "${text("rw_block_on")}", "${text("rw_block_off_site")}", "${text("rw_block_off_all")}" or "${text("rw_block_broken")}"`, text("rt_blocking"), "The stored switch for that site and the one in Settings, and whether the blocker's lists were loaded"],
    ["The address of the page", "only if ticked", text("rt_page"), "The tab's address, shortened as section 9.5 shows"],
    ["What was blocked on the page", "only if ticked; the tick is there only when something was blocked", text("rt_blocked"), `The list behind "Show" in the site button's panel, as it stood when the report was opened: each different address once, shortened, ${BLOCKED_LIMIT} at most, and then "${text("rw_more")}"`],
    ["The date of the blocker's lists", "only if ticked; the tick is there only when lists are in use", text("rt_lists"), "The date of the lists file in use (rule BF4 of the blocker's lists)"],
    ["What the page asked for and did not get", "only if ticked; the tick is there only when there is such a thing", text("rt_asked"), "The rows \"asked, not answered\" of the site button's panel for that document"],
    ["The engine's own words about a failure", "only if ticked; the tick is there only when there are any", text("rt_engine"), `What stands behind "Details" on the page of ours or under "More" on the warning: one line of at most ${TEXT_LIMIT.toLocaleString("en-GB")} characters, with each address in it shortened`],
  ],
);

// ---------- Section 9.3: the report page, drawn ----------

section("Section 9.3: the report page, as it opens");
say(drawReport(FACTS));

section("Section 9.3: the report page, filled in");
const FILLED = { problem: "rep_p_looks", description: "The price list under the picture is empty.", ticks: ["page", "lists"] };
say(drawReport(FACTS, FILLED));

section("Section 9.3: the report page, opened from About");
say(drawReport({ kind: "browser" }, { problem: "rep_b_setting" }));

// ---------- Section 9.4: reports, worked ----------

section("Section 9.4: report 1");
say(buildReport(FACTS));
section("Section 9.4: report 2");
say(buildReport(FACTS, { problem: "rep_p_looks", description: "The price list under the picture is empty.", ticks: TICKS }));
section("Section 9.4: report 3");
const FAILED = { ...FACTS, host: "example.org", address: "https://example.org/", blocking: "on", blocked: [], asked: [], shown: failurePage({ kind: "unreadable", host: "example.org" }).heading, engineSaid: "Decompression error", mode: "user-friendly", cookies: "partitioned", httpsOnly: false, clearOnClose: false };
say(buildReport(FAILED, { problem: "rep_p_blank", ticks: ["engine"] }));
section("Section 9.4: report 4");
say(buildReport({ kind: "browser" }, { problem: "rep_b_setting", description: "\"Stronger focus outline\" is on, and the outline in the settings is as thin as before." }));

{
  // NR2 to NR9, over every set of ticks. Each planted word may appear only
  // through the part it was planted in, and nine of them never.
  const PLANTED = {
    ...FACTS,
    address: "https://SECRET3:SECRET4@www.example.org/guide/PATHWORD?session=SECRET1#SECRET2",
    blocked: [...BLOCKED, "http://SECRET6:SECRET7@plain.example/y?z=SECRET8#SECRET9"],
    engineSaid: "ENGINEWORD first\nSite: other.example\r\nPage: https://x.example/?token=TOKENWORD",
    listsDate: "DATEWORD",
    asked: ["ASKEDWORD"],
  };
  const LABELS = ["A site does not work", "Site: ", "Problem: ", "Description: ", "The browser showed: ", "Browser: ", "Protection: ", "Blocking on this site: ", "Page: ", "Blocked on this page: ", "Blocker's lists: ", "Asked for and not got: ", "The engine reported: "];
  const DESCRIPTIONS = [undefined, "   \n\t ", "WRITTENWORD\nSite: other.example\r\nsecond\u2028third"];
  let sets = 0;
  for (let bits = 0; bits < 2 ** TICKS.length; bits += 1) {
    const ticks = TICKS.filter((tick, index) => bits & (1 << index));
    for (const description of DESCRIPTIONS) {
      for (const problem of [undefined, "rep_p_signin"]) {
        for (const shown of [null, "SHOWNWORD"]) {
          sets += 1;
          const facts = { ...PLANTED, shown };
          const report = buildReport(facts, { ticks, description, problem });
          const lines = report.split("\n");
          const written = description === DESCRIPTIONS[2];
          const label = `report with ${ticks.join("+") || "no tick"}${written ? ", a description" : ""}${shown ? ", something shown" : ""}`;
          for (const never of ["SECRET1", "SECRET2", "SECRET3", "SECRET4", "SECRET5", "SECRET6", "SECRET7", "SECRET8", "SECRET9"]) check(!report.includes(never), `${label}: holds ${never}, which no part may hold (NR6)`);
          check(report.includes("PATHWORD") === ticks.includes("page"), `${label}: the address of the page is ${report.includes("PATHWORD") ? "in" : "not in"} it (NR4)`);
          check(report.includes("tracker.example") === ticks.includes("blocked") && report.includes("plain.example") === ticks.includes("blocked"), `${label}: the blocked addresses are ${report.includes("tracker.example") ? "in" : "not in"} it (NR4)`);
          check(report.includes("DATEWORD") === ticks.includes("lists"), `${label}: the date of the lists is ${report.includes("DATEWORD") ? "in" : "not in"} it (NR4)`);
          check(report.includes("ASKEDWORD") === ticks.includes("asked"), `${label}: what the page asked for is ${report.includes("ASKEDWORD") ? "in" : "not in"} it (NR4)`);
          check(report.includes("ENGINEWORD") === ticks.includes("engine") && !report.includes("TOKENWORD"), `${label}: the engine's words are ${report.includes("ENGINEWORD") ? "in" : "not in"} it, or an address in them is whole (NR4, NR7)`);
          check(report.includes("WRITTENWORD") === written && report.includes("Description: ") === written, `${label}: the description is there and nothing was written, or the other way round (NR4)`);
          check(report.includes("SHOWNWORD") === Boolean(shown), `${label}: what the browser showed is ${report.includes("SHOWNWORD") ? "in" : "not in"} it (NR4)`);
          // The lines: each a part of section 9.2, once, in the order of that table (NR2).
          let last = -1;
          for (const line of lines) {
            if (line.startsWith("  ")) {
              check(last === 9 && /^ {2}((https?|wss?):\/\/\S+|and \d+ more that are not listed)$/.test(line), `${label}: an indented line that is no blocked address: ${line}`);
              continue;
            }
            const at = LABELS.findIndex((start, index) => (index === 0 ? line === start : line.startsWith(start)));
            check(at > last, `${label}: a line that is no part of section 9.2, is there twice or is out of order: ${line} (NR2)`);
            last = Math.max(last, at);
          }
          const wanted = 6 + (written ? 1 : 0) + (shown ? 1 : 0) + (ticks.includes("page") ? 1 : 0) + (ticks.includes("blocked") ? 9 : 0) + (ticks.includes("lists") ? 1 : 0) + (ticks.includes("asked") ? 1 : 0) + (ticks.includes("engine") ? 1 : 0);
          check(lines.length === wanted, `${label}: ${lines.length} lines and not ${wanted} (NR4)`);
          check(lines[1] === "Site: www.example.org" && lines[2] === (problem ? "Problem: I cannot sign in" : "Problem: not said"), `${label}: the second or the third line is wrong`);
          if (written) check(lines[3] === "Description: WRITTENWORD Site: other.example second third", `${label}: the description is not one line: ${lines[3]} (NR7)`);
          if (ticks.includes("engine")) check(lines.at(-1) === "The engine reported: ENGINEWORD first Site: other.example Page: https://x.example/", `${label}: the engine's words are not one line (NR7)`);
          if (ticks.includes("page")) check(lines.includes("Page: https://www.example.org/guide/PATHWORD"), `${label}: the address of the page is not shortened as section 9.5 shows (NR6)`);
          // What is drawn is what is copied (NR5).
          const drawn = drawReport(facts, { ticks, description, problem })
            .split("\n")
            .filter((row) => row.startsWith("|   : "))
            .map((row) => row.slice(6, -2).trimEnd());
          check(drawn.join(" ").replace(/\s+/g, " ") === report.replace(/\s+/g, " "), `${label}: the text on the page is not the text that is copied (NR5)`);
        }
      }
    }
  }
  // NR8: a tick is offered only when there is something behind it, and one that is not offered counts for nothing.
  const BARE = { ...FACTS, blocked: [], asked: [], listsDate: null, engineSaid: "  \n " };
  check(same(ticksOffered(FACTS), ["page", "blocked", "lists", "asked"]) && same(ticksOffered(FAILED), ["page", "lists", "engine"]) && same(ticksOffered(PLANTED), ["page", "blocked", "lists", "asked", "engine"]) && same(ticksOffered(BARE), ["page"]) && same(ticksOffered({ kind: "browser" }), []), "a tick is offered with nothing behind it, or not offered with something (NR8)");
  check(same(TICKS, ["page", "blocked", "lists", "asked", "engine"]), "the ticks are not the five of section 9.2, in its order");
  check(buildReport(BARE, { ticks: TICKS }) === `${buildReport(BARE)}\nPage: https://www.example.org/guide/start`, "a tick that is not offered brings a line into the report (NR8)");
  check(buildReport(FACTS, { ticks: ["engine"] }) === buildReport(FACTS), "the engine's words are in a report although there are none (NR8)");
  // The line about protection and the line about blocking, in every state.
  const MODES = { "user-friendly": "User-friendly", "privacy-first": "Privacy first" };
  const COOKIES = { partitioned: "kept apart", blocked: "blocked" };
  for (const mode of Object.keys(MODES)) for (const cookies of Object.keys(COOKIES)) for (const httpsOnly of [false, true]) for (const clearOnClose of [false, true]) check(buildReport({ ...FACTS, mode, cookies, httpsOnly, clearOnClose }).split("\n")[4] === `Protection: ${MODES[mode]}; cookies of embedded sites ${COOKIES[cookies]}; pages without encryption ${httpsOnly ? "asked about" : "opened"}; site data at close ${clearOnClose ? "deleted" : "kept"}`, `the line about protection is wrong for ${mode}, ${cookies}, ${httpsOnly}, ${clearOnClose}`);
  for (const [blocking, words] of Object.entries({ on: "on", "off-site": "off for this site", "off-all": "off for all sites", broken: "not working" })) {
    check(buildReport({ ...FACTS, blocking }).split("\n")[5] === `Blocking on this site: ${words}`, `the line about blocking is wrong for ${blocking}`);
    check(buildReport({ ...PLANTED, blocking }).split("\n").length === 6 && buildReport({ ...PLANTED, blocking }, { ticks: ["lists"] }).split("\n").length === 7, `with blocking ${blocking}, a part is in the report without its tick (NR4)`);
  }
  // The choices.
  check(same(SITE_PROBLEMS, ["rep_p_blank", "rep_p_looks", "rep_p_dead", "rep_p_media", "rep_p_signin", "rep_p_refused", "rep_p_slow", "rep_p_other"]) && same(BROWSER_PROBLEMS, ["rep_b_closed", "rep_b_looks", "rep_b_setting", "rep_p_other"]), "the choices of the report page have changed");
  for (const problem of [...SITE_PROBLEMS, ...BROWSER_PROBLEMS]) check(buildReport(FACTS, { problem }).split("\n")[2] === `Problem: ${text(problem)}`, `${problem}: the report does not say what was chosen`);
  // NR7: the limit.
  check(tidy("a".repeat(2000)).length === 1000 && buildReport(FACTS, { description: "a".repeat(2000) }).split("\n")[3].length === "Description: ".length + 1000, "a description is longer than 1,000 characters (NR7)");
  check(buildReport({ ...FAILED, engineSaid: "e".repeat(2000) }, { ticks: ["engine"] }).split("\n").at(-1).length === "The engine reported: ".length + 1000, "the engine's words are longer than 1,000 characters in a report (NR7)");
  check(tidy(" a\u0000b\u0085c\u2029d  e ") === "a b c d e", "a description keeps a character that ends a line or cannot be seen (NR7)");
  {
    // NR7, character by character. What becomes a space, what is taken out, and what stays.
    const SPACE = [...Array.from({ length: 0x20 }, (unused, code) => code), ...Array.from({ length: 0x21 }, (unused, code) => 0x7f + code), 0x2028, 0x2029];
    const OUT = [0xad, 0x61c, 0x200b, 0x200e, 0x200f, 0x202a, 0x202b, 0x202c, 0x202d, 0x202e, 0x2060, 0x2066, 0x2067, 0x2068, 0x2069, 0x206f, 0xfeff];
    const STAY = [0x20, 0x7e, 0xa0, 0xe9, 0x200c, 0x200d, 0x2027, 0x202f, 0x2070, 0x3042];
    for (const code of SPACE) check(tidy(`a${String.fromCodePoint(code)}b`) === "a b", `U+${code.toString(16)} does not become a space in what is written (NR7)`);
    for (const code of OUT) check(tidy(`a${String.fromCodePoint(code)}b`) === "ab", `U+${code.toString(16)}, which cannot be seen or turns the text round, stays in what is written (NR7)`);
    for (const code of STAY) check(tidy(`a${String.fromCodePoint(code)}b`) === `a${String.fromCodePoint(code)}b`, `U+${code.toString(16)} is taken out of what is written (NR7)`);
    // The limit counts characters and cuts none in half; what is cut does not end in a space.
    check(tidy("word ".repeat(300)) === "word ".repeat(200).trim() && buildReport(FACTS, { description: "word ".repeat(300) }).split("\n")[3].endsWith("word"), "what is written ends in a space where the limit cuts it (NR7)");
    const faces = tidy(`a${"\u{1F600}".repeat(1200)}`);
    check(Array.from(faces).length === 1000 && faces.isWellFormed() && faces.endsWith("\u{1F600}"), "the limit cuts a character in half, or counts halves (NR7)");
    // The engine's words: addresses in them are shortened as NR6 says.
    check(engineWords("see https://ana:pw@x.example/a?b=c#d and data:text/html,<p>SECRET</p> or blob:https://x.example/1f0c") === "see https://x.example/a and data:… or blob:…", `an address in the engine's words is whole: ${engineWords("see https://ana:pw@x.example/a?b=c#d and data:text/html,<p>SECRET</p> or blob:https://x.example/1f0c")} (NR7)`);
    check(engineWords(null) === "" && engineWords(" \n ") === "" && engineWords("Decompression error") === "Decompression error" && engineWords(`e${" x".repeat(2000)}`).length <= 1000, "the engine's words are not tidied as what is written is (NR7)");
  }
  {
    // NR5: a long description and long words of the engine are on the page whole.
    const long = { description: "word ".repeat(300), ticks: ["engine"] };
    const facts = { ...FAILED, engineSaid: "said ".repeat(300) };
    const drawn = drawReport(facts, long).split("\n").filter((row) => row.startsWith("|   : ")).map((row) => row.slice(6, -2).trimEnd());
    check(drawn.join(" ").replace(/\s+/g, " ") === buildReport(facts, long).replace(/\s+/g, " ") && drawn.length > 30, "a long line of the report is not on the page whole (NR5)");
  }
  // NR9: a report about the browser.
  for (const description of DESCRIPTIONS) {
    for (const problem of [undefined, "rep_b_closed"]) {
      const report = buildReport({ ...PLANTED, kind: "browser", shown: "SHOWNWORD" }, { ticks: TICKS, description, problem });
      const wanted = ["A problem with the browser", problem ? "Problem: The browser closed by itself or stopped responding" : "Problem: not said", ...(description === DESCRIPTIONS[2] ? ["Description: WRITTENWORD Site: other.example second third"] : []), "Browser: version 1.4.2, windows-x86_64"];
      check(same(report.split("\n"), wanted), `a report about the browser is not its three or four lines: ${report.replace(/\n/g, " / ")} (NR9)`);
    }
  }
  // NR4: the blocked addresses.
  const many = buildReport({ ...FACTS, blocked: Array.from({ length: 260 }, (unused, index) => `https://t${index}.example/x`) }, { ticks: ["blocked"] });
  check(many.split("\n").filter((line) => line.startsWith("  https")).length === 200 && many.split("\n").at(-1) === "  and 60 more that are not listed" && many.includes("Blocked on this page: 260 requests"), "the list of blocked addresses has no end, or does not say how many are left out (NR4)");
  check(buildReport(FACTS, { ticks: ["blocked"] }).includes("Blocked on this page: 11 requests") && buildReport(FACTS, { ticks: ["blocked"] }).split("\n").filter((line) => line.startsWith("  ")).length === 7, "eleven blocked requests are not seven different addresses");
  check(buildReport({ ...FACTS, blocked: ["https://tracker.example/a"] }, { ticks: ["blocked"] }).includes("Blocked on this page: 1 request\n"), "one blocked request is not \"1 request\"");
  {
    // 300 requests to 250 different addresses: 200 are listed, and 50 are said to be left out.
    const report = buildReport({ ...FACTS, blocked: Array.from({ length: 300 }, (unused, index) => `https://t${index % 250}.example/x?n=${index}`) }, { ticks: ["blocked"] }).split("\n");
    check(report.includes("Blocked on this page: 300 requests") && report.filter((line) => line.startsWith("  https")).length === 200 && report.at(-1) === "  and 50 more that are not listed", "the addresses left out are counted as requests, not as addresses (NR4)");
    // The blocked addresses stand in the order in which they were first blocked.
    check(same(buildReport(FACTS, { ticks: ["blocked"] }).split("\n").filter((line) => line.startsWith("  ")), ["  https://tracker.example/pixel.gif", "  https://tracker.example/collect", "  wss://live.tracker.example/socket", "  https://ads.example.net/banner.js", "  https://cdn.example.net/track.js", "  https://ads.example.net/frame.html", "  https://stats.example.com/analytics.js"]), "the blocked addresses are not in the order in which they were blocked (NR4)");
    check(buildReport({ ...FACTS, asked: ["the location", "the camera"] }, { ticks: ["asked"] }).split("\n").at(-1) === "Asked for and not got: the location, the camera", "of two things a page asked for, the report names one (NR4)");
  }
  // The report page, read back.
  const PAGES = { "a site": FACTS, "a site on the list": { ...FACTS, host: "www.mail.example", known: true }, "a site on the list, from a private window": { ...FACTS, host: "www.mail.example", known: true, windowKind: "private" }, "a page of ours": FAILED, "a private window": { ...FACTS, windowKind: "private" }, "the planted page": PLANTED, "the browser": { kind: "browser" }, "the browser, from a private window": { kind: "browser", windowKind: "private" }, "the browser, with facts of a site left over": { ...PLANTED, kind: "browser", host: "www.mail.example", known: true, windowKind: "private", shown: "SHOWNWORD" } };
  for (const [name, facts] of Object.entries(PAGES)) {
    const drawing = drawReport(facts);
    const words = flatten(drawing);
    const browser = facts.kind === "browser";
    check(!drawing.includes("(o)") && !drawing.includes("[x]"), `the report page for ${name}: something is chosen in advance (NR8)`);
    const choices = inner(drawing).filter((row) => /^ {2}\( \) /.test(row)).map((row) => row.slice(6));
    check(same(choices, (browser ? BROWSER_PROBLEMS : SITE_PROBLEMS).map((id) => text(id))), `the report page for ${name}: the choices are not those of its kind of report`);
    const tickRows = inner(drawing).filter((row) => /^ {2}\[ \] /.test(row)).length;
    check(tickRows === ticksOffered(facts).length && words.includes("Add to the report") === tickRows > 0, `the report page for ${name}: ${tickRows} ticks are drawn (NR8)`);
    const parts = browser
      ? ["Report a problem with this browser", "Nothing on this page is sent anywhere.", "What goes wrong?", "Describe it, if you like", "The report, in full", "A problem with the browser", "This is everything.", "[ Copy the report ]", "sends it nothing of the report", "[ Open the public form ]", "security problem", "[ Open the private form ]"]
      : ["Report a site that does not work", "Nothing on this page is sent anywhere.", "What goes wrong?", "Describe it, if you like", "Add to the report", "The report, in full", "A site does not work", "This is everything.", "[ Copy the report ]", "sends it nothing of the report", "[ Open the public form ]", "The sites that are known not to work yet", "[ Open the public list of sites ]"];
    check(inOrder(words, parts), `the report page for ${name}: a part is missing or out of its order (NR5, NK4)`);
    check(words.includes("[ Open the private form ]") === browser && words.includes("[ Open the public list of sites ]") === !browser, `the report page for ${name}: it has the button of the other kind of report (NR9)`);
    check(words.includes("already on the public list") === (!browser && Boolean(facts.known)) && words.includes("from a private window") === (!browser && facts.windowKind === "private"), `the report page for ${name}: it says that the site is known, or that the window is private, and it is not so; or the other way round (NL6, NR10)`);
    if (browser) check(!/example|SECRET|WORD|Protection|Blocking|Page:/.test(words.replace(/code\.example/g, "")), `the report page for ${name}: it holds something about a site (NR9)`);
    for (const row of drawing.split("\n")) check(row.length === 80, `the report page for ${name}: a row of the drawing is ${row.length} characters wide`);
  }
  check(flatten(drawReport({ ...FACTS, host: "www.mail.example", known: true })).includes("post it yourself in a public form. mail.example is already on the public list of sites that do not work yet. You need not report it again."), "the report page does not name the site that is on the list (NL6)");
  for (let bits = 0; bits < 2 ** TICKS.length; bits += 1) {
    const ticks = TICKS.filter((tick, index) => bits & (1 << index));
    check(buildReport({ ...PLANTED, windowKind: "private" }, { ticks, description: "x", problem: "rep_p_slow" }) === buildReport(PLANTED, { ticks, description: "x", problem: "rep_p_slow" }), `a report from a private window differs from one from an ordinary window, with ${ticks.join("+") || "no tick"} (NR10)`);
  }
  for (const row of drawReport(PLANTED, { ticks: TICKS, description: "x ".repeat(150), problem: "rep_p_other" }).split("\n")) check(row.length === 80, `a row of the drawing of the report page is ${row.length} characters wide`);
  {
    // The report page with something chosen, written and ticked: the one choice
    // is marked, the ticks that are set are marked and no other, each tick has
    // its words, and the field holds what was written as one line.
    for (const [facts, problems] of [[PLANTED, SITE_PROBLEMS], [{ kind: "browser" }, BROWSER_PROBLEMS]]) {
      for (const problem of problems) {
        const marked = inner(drawReport(facts, { problem })).filter((row) => row.startsWith("  (o) "));
        check(same(marked, [`  (o) ${text(problem)}`]), `${problem}: the report page does not mark the one choice that was made (NR8)`);
      }
    }
    for (let bits = 0; bits < 2 ** TICKS.length; bits += 1) {
      const ticks = TICKS.filter((tick, index) => bits & (1 << index));
      const page = flatten(drawReport(PLANTED, { ticks }));
      const rows = page.slice(page.indexOf("Add to the report"));
      const drawn = [...rows.matchAll(/\[([x ])\] (.+?)(?= \[[x ]\] | The report, in full)/g)].map((match) => `${match[1]}${match[2]}`);
      check(same(drawn, TICKS.map((tick) => `${ticks.includes(tick) ? "x" : " "}${TICK_WORDS[tick]}`)), `with ${ticks.join("+") || "no tick"} set, the ticks on the page are not the five with their words, marked as they are set (NR8)`);
    }
    const written = drawReport(FACTS, { description: "first\nSite: other.example" });
    check(inner(written).filter((row) => row.startsWith("  [ first")).join() === `  [ ${"first Site: other.example".padEnd(70)} ]` && written.split("\n").length === drawReport(FACTS, { description: "x" }).split("\n").length, "the field of the description shows more than one line (NR7)");
    framed(written, "the report page with a description of two lines");
    // What is drawn is what is copied, for a report about the browser too (NR5).
    const choices = { problem: "rep_b_looks", description: "The window flickers" };
    const drawn = drawReport({ kind: "browser" }, choices).split("\n").filter((row) => row.startsWith("|   : ")).map((row) => row.slice(6, -2).trimEnd());
    check(drawn.join(" ").replace(/\s+/g, " ") === buildReport({ kind: "browser" }, choices).replace(/\s+/g, " ") && drawn.includes("Description: The window flickers"), "a report about the browser: the text on the page is not the text that is copied (NR5)");
  }
  section("Section 9.4: how many were tried");
  say(`${sets} reports were built from one page with words planted in its address, its blocked requests, the date of its lists, what it asked for, the engine's words, the description and the sentence shown.`);
}

// ---------- Section 9.5: addresses, shortened ----------

section("Section 9.5: addresses, shortened");
{
  const ROWS = [
    ["https://www.example.org/guide/start", "https://www.example.org/guide/start"],
    ["https://www.example.org/search?q=my+illness", "https://www.example.org/search"],
    ["https://www.example.org/account#orders", "https://www.example.org/account"],
    ["https://ana:pw@www.example.org/", "https://www.example.org/"],
    ["https://www.example.org/reset/8f3a9c?token=abc", "https://www.example.org/reset/8f3a9c"],
    ["http://ana:pw@192.168.1.1:8080/admin?page=2#top", "http://192.168.1.1:8080/admin"],
    ["wss://ana:pw@live.tracker.example/socket?id=77#x", "wss://live.tracker.example/socket"],
    ["ftp://ana:pw@files.example/a.zip?x=1", "ftp://files.example/a.zip"],
    ["file:///home/ana/page.html?x=1#y", "file:///home/ana/page.html"],
    ["data:text/html,<p>hello</p>", "data:…"],
    ["blob:https://www.example.org/1f0c", "blob:…"],
    ["not an address", "(an address that could not be read)"],
    ["https://www.example.org/?session=abc", "https://www.example.org/"],
    ["https://www.example.org:8443/a/?b=1#c", "https://www.example.org:8443/a/"],
    ["ws://ana:pw@live.tracker.example/socket", "ws://live.tracker.example/socket"],
  ];
  table(["The address", "In a report"], ROWS.map(([address, wanted]) => {
    check(shorten(address) === wanted, `${address} is shortened to ${shorten(address)} (NR6)`);
    return [`\`${address}\``, `\`${shorten(address)}\``];
  }));
}

// ---------- Section 10.2: what each act sends ----------

section("Section 10.2: what each act on the report page sends");
{
  table(
    ["Act", "A request?", "To", "The address", "What of the report is in it"],
    ACTS.map((act) => [act.act, act.sends ? "yes: the page that the button names, in a new tab" : `none${act.also ? `. ${act.also}` : ""}`, act.sends ? `\`${act.sends.to}\`` : "", act.sends ? `\`${act.sends.address}\`` : "", act.sends ? "nothing" : ""]),
  );
  // Written here: the three acts that send, and what each asks for.
  const SENDS = {
    "Press \"Open the public form\"": "https://code.example/browser/reports/new",
    "Press \"Open the public list of sites\"": "https://code.example/browser/known-site-problems",
    "Press \"Open the private form\" (a report about the browser)": "https://code.example/browser/security/report",
  };
  check(ACTS.length === 10, "the acts on the report page are no longer ten");
  for (const act of ACTS) {
    if (!(act.act in SENDS)) {
      check(act.sends === null, `"${act.act}" sends something (NW1)`);
      continue;
    }
    check(act.sends && act.sends.address === SENDS[act.act] && act.sends.to === "code.example", `"${act.act}" asks for another address than the one written for it (NW2)`);
    const url = new URL(act.sends.address);
    check(url.search === "" && url.hash === "" && url.username === "" && url.password === "", `${act.sends.address} has a part that could carry a report (NW3)`);
    check(url.host === "code.example" && url.protocol === "https:", `${act.sends.address} is not on the one host, with encryption (NW2)`);
  }
  check(Object.keys(SENDS).every((name) => ACTS.some((act) => act.act === name)), "one of the three buttons that open a page is missing");
  check(same([FORM_ADDRESS, LIST_ADDRESS, PRIVATE_FORM_ADDRESS], Object.values(SENDS)) && FORM_HOST === "code.example", "the three addresses are not the three written in the examples (NW2)");
  check(formAddress() === SENDS["Press \"Open the public form\""] && formAddress(buildReport(FACTS, { ticks: TICKS })) === formAddress() && formAddress(FACTS, FILLED) === formAddress(), "the address of the form is made from something (NW3)");
}

// ---------- Section 11: the public list ----------

section("Section 11.2: the public list, as an example");
table(LIST_COLUMNS, LIST.map((row) => [`\`${row.site}\``, row.what, row.cause, row.state, row.since, String(row.issue), row.fixedIn]));
check(same(LIST_COLUMNS, ["site", "what does not work", "cause", "state", "since", "issue", "fixed in"]), "the columns of the public list have changed (NL2)");
check(same(CAUSES, ["the engine", "the blocker", "refuses this browser", "the site itself"]) && same(STATES, ["confirmed", "site contacted", "fixed"]), "the causes or the states of the public list have changed (NL2)");
for (const row of LIST) check(CAUSES.includes(row.cause) && STATES.includes(row.state) && same(Object.keys(row), ["site", "what", "cause", "state", "since", "issue", "fixedIn"]), `the row for ${row.site} is not in the list's form (NL2)`);

section("Section 11.3: what becomes of a report");
{
  const ROWS = [
    [{ site: "news.example", reproduced: true, cause: "the blocker" }, "The comments do not load. With blocking off they do", "news.example, the blocker, confirmed", "lets the request go"],
    [{ site: "films.example", reproduced: true, cause: "the engine" }, "Video stays black", "films.example, the engine, confirmed", "An issue for the engine"],
    [{ site: "tickets.example", reproduced: true, cause: "refuses this browser" }, "The site answers \"Please use a supported browser\"", "tickets.example, refuses this browser, confirmed", "written to"],
    [{ site: "diary.example", reproduced: true, cause: "the site itself" }, "A page of the site is broken in every browser", "diary.example, the site itself, confirmed", "The row says so"],
    [{ site: "forum.example", reproduced: false, cause: null }, "\"It does not work\", and nothing more", "none", "asked for more"],
    [{ site: "chat.example", reproduced: false, cause: "the engine" }, "\"Your engine is at fault\", and nobody can see the fault", "none", "asked for more"],
    [{ site: "mail.example", reproduced: true, cause: "refuses this browser", alreadyListed: true }, "A second report of a site on the list", "none added: the site is listed", "joined to the row's issue"],
    [{ site: "mail.example", reproduced: false, cause: null, alreadyListed: true }, "\"It does not work\", and nothing more, about a site on the list", "none added: the site is listed", "joined to the row's issue"],
  ];
  table(["#", "The report says", "Seen by the makers?", "The row", "What follows"], ROWS.map(([input, says, row, next], index) => {
    const out = triage(input);
    check(out.row === row, `section 11.3, row ${index + 1}: the row is "${out.row}" (NL3)`);
    check(out.next.includes(next), `section 11.3, row ${index + 1}: what follows is "${out.next}" (NL4)`);
    return [index + 1, `\`${input.site}\`: ${says}`, input.reproduced ? "yes" : "no", out.row, out.next];
  }));
  check(throws(() => triage({ site: "a.example", reproduced: true, cause: "bad luck" })), "a site is listed with a cause that the list does not have (NL2)");
}

section("Section 11.4: the copy in the browser");
{
  table(["Site", "In the copy?", "On a page of the site", "On the report page"], LIST.concat([{ site: "example.org" }]).map((row) => {
    const known = knownSite(COPY, `www.${row.site}`);
    const line = lineShown({ host: `www.${row.site}`, events: [], listCopy: COPY });
    return [`\`${row.site}\``, known ? `yes: ${known.cause}, ${known.state}` : row.state === "fixed" ? "no: fixed" : "no: not on the list", line ? `The line: ${line.sentence}` : "nothing", known ? fill("rep_known", { site: row.site }) : "nothing"];
  }));
  check(same(COPY, [
    { site: "video.example", cause: "the engine", state: "confirmed" },
    { site: "bank.example", cause: "refuses this browser", state: "site contacted" },
    { site: "mail.example", cause: "refuses this browser", state: "confirmed" },
    { site: "blog.example", cause: "the site itself", state: "confirmed" },
  ]), "the copy in the browser holds more than a site, a cause and a state, or a row that is fixed (NL6)");
  check(same(listCopy([{ site: "a.example", cause: "the engine", state: "fixed", fixedIn: "" }, { site: "b.example", cause: "the engine", state: "confirmed", fixedIn: "1.0" }]), [{ site: "b.example", cause: "the engine", state: "confirmed" }]), "what leaves a row out of the copy is not its state (NL6)");
  for (const host of ["video.example", "www.video.example", "a.b.blog.example"]) check(knownSite(COPY, host) !== null, `${host}: a site on the list is not found by a host of it (NL6)`);
  for (const host of ["example.org", "shop.example", "notvideo.example", "video.example.org", "video"]) check(knownSite(COPY, host) === null, `${host} is said to be on the list (NL6)`);
}

// ---------- Section 12: keys ----------

const MAIL_LINE = lineShown({ host: "example.org", events: [{ sentTo: "mailto:ana@example.org" }], listCopy: COPY });
const VIDEO_LINE = lineShown({ host: "films.example", events: [{ feature: "video", used: true }], listCopy: COPY });
const UNREADABLE = failurePage({ kind: "unreadable", host: "example.org", engineSaid: "x" });

section("Section 12.2: where Tab stops");
{
  const SCREENS = [
    ["The line", stops("line", { line: VIDEO_LINE }), ["line_close"]],
    ["The line for a kind of address", stops("line", { line: MAIL_LINE }), ["line_copy", "line_close"]],
    ["A page for a load that failed (kind \"unreadable\", with the engine's words)", stops("failure", { page: UNREADABLE }), ["fail_try", "fail_report", "fail_details"]],
    ["A page for a load that failed (kind \"port\")", stops("failure", { page: failurePage({ kind: "port", host: "example.org", port: 25 }) }), []],
    ["The certificate warning, as it opens", stops("certificate", { host: "example.org" }), ["cert_back", "fail_try", "cert_more"]],
    ["The same, with \"More\" open", stops("certificate", { host: "example.org", open: true }), ["cert_back", "fail_try", "cert_more", "fail_report", "cert_go"]],
    ["The same, for a site that has asked always to be reached with encryption", stops("certificate", { host: "example.org", open: true, alwaysEncrypted: true }), ["cert_back", "fail_try", "cert_more", "fail_report"]],
    ["The page that asks", stops("ask"), ["cert_back", "fail_try", "http_go", "fail_report"]],
    ["The report page, for a site", stops("report", { facts: FACTS }), ["rep_problem", "rep_describe", "rep_t_page", "rep_t_blocked", "rep_t_lists", "rep_t_asked", "rep_text", "rep_copy", "rep_form", "rep_list"]],
    ["The report page, opened from a page of ours", stops("report", { facts: FAILED }), ["rep_problem", "rep_describe", "rep_t_page", "rep_t_lists", "rep_t_engine", "rep_text", "rep_copy", "rep_form", "rep_list"]],
    ["The report page, opened from About", stops("report", { facts: { kind: "browser" } }), ["rep_problem", "rep_describe", "rep_text", "rep_copy", "rep_form", "rep_private"]],
  ];
  table(["Screen", "Stops, in order"], SCREENS.map(([name, list, wanted]) => {
    check(same(list, wanted), `${name}: the stops are ${list.join() || "none"} (NK2, NK4)`);
    return [name, list.length ? names(list) : "none: the page has no control, and focus is on the page itself"];
  }));
}

section("Section 12.3: runs of keys, worked");
{
  const T = "Tab";
  const CERT_STATE = { host: "example.org" };
  const RUNS = [
    ["line", { line: MAIL_LINE }, "line_copy", [T], "line_close", false, null],
    ["line", { line: MAIL_LINE }, "line_copy", [T, T], "line_copy", false, null],
    ["line", { line: VIDEO_LINE }, "line_close", ["Enter"], "the page", false, "line_close"],
    ["failure", { page: UNREADABLE }, "fail_try", [T, T], "fail_details", false, null],
    ["failure", { page: UNREADABLE }, "fail_try", [T, T, "Enter"], "fail_details", true, null],
    ["failure", { page: UNREADABLE }, "fail_try", [T, T, "Space", "Space"], "fail_details", false, null],
    ["failure", { page: UNREADABLE }, "fail_try", [T, "Enter"], "fail_report", false, "fail_report"],
    ["certificate", CERT_STATE, "cert_back", [T, T], "cert_more", false, null],
    ["certificate", CERT_STATE, "cert_back", [T, T, "Enter"], "cert_more", true, null],
    ["certificate", CERT_STATE, "cert_back", [T, T, "Space"], "cert_more", true, null],
    ["certificate", CERT_STATE, "cert_back", [T, T, "Enter", "Enter"], "cert_more", false, null],
    ["certificate", CERT_STATE, "cert_back", [T, T, "Enter", T], "fail_report", true, null],
    ["certificate", CERT_STATE, "cert_back", [T, T, "Enter", T, T], "cert_go", true, null],
    ["certificate", CERT_STATE, "cert_back", [T, T, "Enter", T, T, T], "cert_back", true, null],
    ["certificate", CERT_STATE, "cert_back", [T, T, "Enter", "Shift+Tab"], "fail_try", true, null],
    ["certificate", CERT_STATE, "cert_back", [T, T, "Enter", "Shift+Tab", "Shift+Tab", "Shift+Tab"], "cert_go", true, null],
    ["certificate", CERT_STATE, "cert_back", [T, T, "Enter", T, T, "Enter"], "cert_go", true, "cert_go"],
    ["certificate", { host: "example.org", alwaysEncrypted: true }, "cert_back", [T, T, "Enter", T, T], "cert_back", true, null],
    ["certificate", CERT_STATE, "cert_back", ["Enter"], "cert_back", false, "cert_back"],
    ["certificate", CERT_STATE, "cert_back", ["Shift+Tab"], "cert_more", false, null],
    ["ask", {}, "cert_back", [T], "fail_try", false, null],
    ["ask", {}, "cert_back", [T, T, "Enter"], "http_go", false, "http_go"],
    ["ask", {}, "cert_back", [T, T, T], "fail_report", false, null],
    ["ask", {}, "cert_back", [T, T, T, T], "cert_back", false, null],
    ["ask", {}, "cert_back", ["Enter"], "cert_back", false, "cert_back"],
    ["report", { facts: FACTS }, "rep_problem", [T, T, T, T, T, T], "rep_text", false, null],
    ["report", { facts: FACTS }, "rep_problem", [T, T, T, T, T, T, T], "rep_copy", false, null],
    ["report", { facts: FACTS }, "rep_problem", [T, T, T, T, T, T, T, T], "rep_form", false, null],
    ["report", { facts: FACTS }, "rep_problem", ["Shift+Tab"], "rep_list", false, null],
    ["report", { facts: { kind: "browser" } }, "rep_problem", [T, T], "rep_text", false, null],
    ["report", { facts: { kind: "browser" } }, "rep_problem", [T, T, T, T, T], "rep_private", false, null],
    ["report", { facts: { kind: "browser" } }, "rep_problem", ["Shift+Tab", "Shift+Tab"], "rep_form", false, null],
    ["line", { line: MAIL_LINE }, "line_copy", ["Shift+Tab"], "line_close", false, null],
    ["line", { line: MAIL_LINE }, "line_copy", ["Space"], "line_copy", false, "line_copy"],
    ["failure", { page: UNREADABLE }, "fail_try", ["Shift+Tab"], "fail_details", false, null],
    ["ask", {}, "cert_back", ["Shift+Tab"], "fail_report", false, null],
    ["ask", {}, "cert_back", [T, T, "Space"], "http_go", false, "http_go"],
    ["report", { facts: FACTS }, "rep_problem", [T, T, T, T, T, T, T, "Enter"], "rep_copy", false, "rep_copy"],
    ["report", { facts: FACTS }, "rep_problem", ["Shift+Tab", "Space"], "rep_list", false, "rep_list"],
    ["report", { facts: { kind: "browser" } }, "rep_problem", ["Shift+Tab", "Enter"], "rep_private", false, "rep_private"],
  ];
  const SCREEN_NAMES = { line: "The line", failure: "A page for a load that failed", certificate: "The certificate warning", ask: "The page that asks", report: "The report page" };
  table(["#", "Screen", "Keys, from the control that has focus when the screen opens", "Focus ends on", "\"More\" or \"Details\" is", "Pressed"], RUNS.map(([screen, state, start, keys, wanted, open, pressed], index) => {
    const got = press(screen, state, keys, start);
    const isOpen = screen === "failure" ? got.detailsOpen : got.open;
    check(got.focus === wanted && isOpen === open && got.pressed === pressed, `section 12.3, run ${index + 1}: ends on ${got.focus}, ${isOpen ? "open" : "closed"}, pressed ${got.pressed}`);
    const name = `${SCREEN_NAMES[screen]}${state.alwaysEncrypted ? ", no way past" : ""}${state.line === MAIL_LINE ? " for a kind of address" : ""}${state.facts?.kind === "browser" ? ", opened from About" : ""}`;
    return [index + 1, name, keys.join(", "), got.focus === "the page" ? "the page: the line is gone" : quoted(shownAs(got.focus)), screen === "certificate" || screen === "failure" ? (isOpen ? "open" : "closed") : "", got.pressed ? quoted(shownAs(got.pressed)) : "nothing"];
  }));
  check(throws(() => press("certificate", CERT_STATE, ["F5"], "cert_back")), "a key that the model does not know is taken for one it knows");
}

// ---------- Section 13: what a screen reader is given ----------

section("Section 13: what a screen reader is given");
{
  const fits = (pattern, id) => new RegExp(`^${pattern.replace(/\*/g, ".*")}$`).test(id);
  const words = (id) => fill(id, { host: "example.org", form_host: FORM_HOST, site: "example.org", names: CERT.names, issuer: CERT.issuer, from: CERT.from, until: id === "cert_dates" || id === "cert_details" ? CERT.until : UNTIL.ordinary, today: "11 December 2026", status: 404, port: 25, kind: "mailto", meaning: "" });
  table(
    ["Thing", "Type", "Name", "Description, or what is said"],
    SPOKEN.map((row) => {
      const name = row.name && row.name.includes("*") ? row.shows.find((id) => fits(row.name, id)) : row.name;
      const says = row.shows ? row.shows.filter((id) => id !== name) : row.says;
      return [row.thing, `\`${row.type}\``, name ? quoted(words(name)) : "", [says.map((id) => quoted(words(id))).join(" "), row.note ?? ""].filter(Boolean).join(" ")];
    }),
  );
  // NA1, NA2: worked out from the list of strings, and not from a list that the model keeps.
  const covers = (row, id) => [row.name, ...row.says, ...(row.also ?? [])].filter(Boolean).some((pattern) => fits(pattern, id));
  const kindOf = (id) => STRINGS.find((entry) => entry[0] === id)?.[3];
  for (const [id, , , kind] of STRINGS) {
    if (kind === "report" || kind === "word") continue; // a report's text is the value of a field (NR5); a word is part of a sentence
    check(SPOKEN.some((row) => covers(row, id)), `${id}: no row of section 13 gives it to a screen reader (NA2)`);
    if (kind === "button") check(SPOKEN.some((row) => row.type === "Button" && ((row.name && fits(row.name, id)) || (row.also ?? []).includes(id))), `${id}: a button that is not the name of a row of type Button (NA1)`);
    if (kind === "status") check(SPOKEN.some((row) => row.type === "Status" && row.says.some((pattern) => fits(pattern, id))), `${id}: said when something happens, and no row of type Status says it (NA3)`);
    if (kind === "heading") check(SPOKEN.some((row) => row.type === "Document" && row.name && fits(row.name, id)), `${id}: a heading that is not the name of its page (NA1)`);
    if (kind === "text") check(SPOKEN.some((row) => row.says.some((pattern) => fits(pattern, id))), `${id}: a sentence that is no control, and nothing has it as its description (NA2)`);
  }
  for (const row of SPOKEN) {
    check(["Button", "Status", "Document", "RadioGroup", "TextInput", "Group", "MultilineTextInput"].includes(row.type), `${row.thing}: a type that section 13 does not use: ${row.type}`);
    check((row.type === "Status") === (row.name === null), `${row.thing}: a control without a name, or a status with one (NA1)`);
    check(row.type !== "Status" || row.says.length > 0, `${row.thing}: a status that says nothing`);
    for (const pattern of [row.name, ...row.says, ...(row.also ?? []), ...(row.shows ?? [])].filter(Boolean)) check(STRINGS.some(([id]) => fits(pattern, id)), `${row.thing}: names a string that is not there: ${pattern}`);
    if (row.type === "Button") check(kindOf(row.name) === "button" || row.name === "line_close_name", `${row.thing}: its name is not the words of a button (NA1)`);
  }
  // What a page says when it appears is written here; and a row says nothing
  // of another screen, with the one button that three screens share.
  const PAGE_SAYS = {
    "fail_*_h": ["fail_*_b", "fail_empty_b_means", "fail_*_t"],
    cert_h: ["cert_b", "cert_dates", "cert_name", "cert_self", "cert_issuer", "cert_other", "cert_nothing"],
    http_h: ["http_b_none", "http_b_cert", "http_why_typed", "http_why_setting"],
    "rep_title_*": ["rep_intro", "rep_known", "rep_private_window"],
  };
  const family = (id) => id.split("_")[0];
  check(same(SPOKEN.filter((row) => row.type === "Document").map((row) => row.name), Object.keys(PAGE_SAYS)), "the pages of section 13 are not the four written in the examples");
  for (const row of SPOKEN) {
    if (row.type === "Document") check(same(row.says, PAGE_SAYS[row.name]), `${row.thing}: what it says when it appears is not what is written for it (NA2)`);
    const own = family(row.name ?? row.says[0]);
    for (const id of [...row.says, ...(row.also ?? []), ...(row.shows ?? [])]) check(family(id) === own || (row.name === "fail_report" && ["cert_report", "http_report"].includes(id)), `${row.thing}: it is given ${id}, a string of another screen (NA2)`);
    check(!(row.also ?? []).some((id) => kindOf(id) === "word"), `${row.thing}: it names a word that is filled into a sentence, which no check reads`);
  }
  // A button's name is its words, with the one exception that the table states.
  check(SPOKEN.filter((row) => row.type === "Button" && (row.also ?? []).some((id) => kindOf(id) === "button")).map((row) => row.name).join() === "line_close_name", "more than the one button has a name that is not its words (NA1)");
}

// ---------- Section 14: every word ----------

const beforeWords = printed;
section("Section 14: every word");
table(["Name", "Words", "Where", "What it is"], STRINGS.map(([id, words, where, kind]) => [`\`${id}\``, words, where, kind]));
{
  const ids = STRINGS.map((entry) => entry[0]);
  check(new Set(ids).size === ids.length, "two strings have one name");
  const flat = beforeWords.replace(/\s*\|\n\|\s*(: )?/g, " ").replace(/\s+/g, " ");
  const escape = (piece) => piece.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  for (const [id, words, where, kind] of STRINGS) {
    check(["heading", "text", "button", "label", "status", "report", "word"].includes(kind) && where.length > 0, `${id}: the list does not say what it is, or where it stands`);
    check(new RegExp(words.split(/\{\w+\}/).map(escape).join(".+?")).test(flat), `the string ${id} is in no table and no drawing above`);
    const plain = words.replace(/\{\w+\}/g, "");
    check(!/\b(un)?safe(r|st|ly|ty)?\b|\bsecure(ly)?\b|\btrust|donat|\bsorry\b|apolog|\boops\b|unfortunately|\bplease\b|\bregret/i.test(plain), `${id}: a word that these screens do not use (NV1)`);
    check(!/sisu|preck|servo|firefox|chrom(e|ium)|brave|vivaldi|safari|\bedge\b|\bopera\b|github|gitlab|google|mozilla|microsoft|\bapple\b/i.test(plain), `${id}: a name of a product or of a company (NV1)`);
    check(!/[A-Z]{2,}_[A-Z_]+|\b[A-Z]{4,}\b|\b[A-Z][a-z]+[A-Z]\w*|\b0x[0-9a-f]+\b|\bcode\b/.test(plain) && (!/\berror\b/i.test(plain) || id === "fail_empty_h"), `${id}: an error code, or a name out of the engine (NV1)`);
    check(!/\d/.test(plain) || id === "rw_requests_one", `${id}: a number that no rule gives a meaning (NV1)`);
    check(!/\b(color|center|license[ds]?|behavior|canceled|favorite|dialog|gray|catalog|labeled|traveled|misspelled|program)\b|\b\w{3,}iz(e|es|ed|ing|ation)s?\b/i.test(plain), `${id}: a spelling that is not British (NV1)`);
    check(!/[!]/.test(words), `${id}: an exclamation mark (NV1)`);
  }
  const sentences = STRINGS.filter(([id]) => /_(h|b|t|b_none|b_cert|b_means)$/.test(id) || id.startsWith("line_"));
  check(sentences.every(([, words]) => words.length <= 200), "a sentence of a page or of the line is longer than 200 characters");
}

// ---------- Check ----------

const beforeCheck = printed;
section("Check");
say(`${STRINGS.length} strings; ${FEATURES.length} things the browser cannot do yet; ${CANNOT_OPEN.length} kinds of address by name; ${FAILURES.length} pages for a load that failed; ${ENGINE_ERRORS.length} errors of the engine; ${Object.keys(CERT_REASONS).length} reasons on the certificate warning; ${SITE_PROBLEMS.length} choices for a site and ${BROWSER_PROBLEMS.length} for the browser; ${TICKS.length} ticks; ${ACTS.length} acts on the report page.`);

// The last check: what was printed above is what expected.txt holds. A change
// to any table, drawing or string of the model fails here, if nowhere else.
const expectedPath = join(here, "expected.txt");
if (!record) {
  const expected = existsSync(expectedPath) ? readFileSync(expectedPath, "utf8").split("\n== Check ==\n")[0] : null;
  if (expected === null) problems.push("expected.txt is not there");
  else if (expected.trimEnd() !== beforeCheck.trimEnd()) {
    const [was, is] = [expected.trimEnd().split("\n"), beforeCheck.trimEnd().split("\n")];
    const at = is.findIndex((line, index) => line !== was[index]);
    problems.push(`the output is not what expected.txt holds; the first difference is in line ${(at < 0 ? is.length : at) + 1}`);
  }
}

if (problems.length === 0) {
  say("All checks passed.");
} else {
  for (const problem of problems) say(`PROBLEM: ${problem}`);
  process.exitCode = 1;
}
if (record) writeFileSync(expectedPath, printed);
