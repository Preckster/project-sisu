// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Works the examples of ../../site-button.md through model.mjs and prints
// them as the tables of that document. Run it as README.md says, and compare
// with expected.txt.

import {
  BUTTON_NAME,
  blockedList,
  blockingFor,
  button,
  connectionKind,
  connectionLines,
  count,
  countRow,
  flip,
  waitingLine,
} from "./model.mjs";

const row = (cells) => `| ${cells.join(" | ")} |`;
const code = (text) => `\`${text}\``;

// ---------- Section 3.4: the button ----------

const on = { blocker: "on", offSites: new Set(["example.net"]) };
const offEverywhere = { blocker: "off", offSites: new Set() };
const unavailable = { blocker: "unavailable", offSites: new Set() };

// [number, address, site key, tls, blocked, settings, note]
const pages = [
  [1, "https://example.org/guide/start", "example.org", "secure", 0, on],
  [2, "https://example.org/guide/start", "example.org", "secure", 1, on],
  [3, "https://example.org/guide/start", "example.org", "secure", 11, on],
  [4, "https://news.example.co.uk/world", "example.co.uk", "secure", 140, on],
  [5, "https://shop.example.net/basket", "example.net", "secure", 0, on],
  [6, "http://example.com/login", "example.com", null, 3, on],
  [7, "http://www.example.net/", "example.net", null, 0, on],
  [8, "https://example.org/", "example.org", "override", 2, on],
  [9, "https://example.org/", "example.org", "weak", 0, on],
  [10, "http://192.168.1.1/admin", "192.168.1.1", null, 0, on],
  [11, "http://127.0.0.1:8000/", "127.0.0.1", null, 0, on],
  [12, "http://localhost:3000/", "localhost", null, 4, on],
  [13, "https://example.org/", "example.org", "secure", 0, offEverywhere],
  [14, "https://example.org/", "example.org", "secure", 0, unavailable],
  [15, "https://example.com.evil.test/login", "evil.test", "secure", 5, on],
  [16, "https://xn--bcher-kva.example/", "xn--bcher-kva.example", "secure", 0, on],
  [17, "blob:https://example.org/3f1c6b1e-8a52-4d0e-9f0b-2f6a1c7d9e10", "example.org", "secure", 2, on],
  [18, "blob:http://example.com/3f1c6b1e-8a52-4d0e-9f0b-2f6a1c7d9e10", "example.com", null, 0, on],
  [19, "blob:null/3f1c6b1e-8a52-4d0e-9f0b-2f6a1c7d9e10", null, null, 0, on],
  [20, "file:///home/ana/notes/draft.html", null, null, 0, on],
  [21, "about:settings", null, null, 0, on],
  [22, "about:newtab", null, null, 0, on],
  [23, "about:blank", null, null, 0, on],
  [24, "data:text/html,<h1>https://example.com/login</h1>", null, null, 0, on],
  [25, "https://example.org/", "example.org", null, 0, on, "failed"],
];

const blockingWords = {
  on: "on",
  "off-here": "off for this site",
  "off-everywhere": "off for all sites",
  unavailable: "not working",
};

console.log("== Section 3.4: the button ==");
console.log(
  row(["#", "Page on screen", "Connection", "Blocking", "Blocked", "Shape", "Number", "Words beside it", "Description"]),
);
console.log(row(["---", "---", "---", "---", "---", "---", "---", "---", "---"]));
for (const [number, address, siteKey, tls, blocked, settings, note] of pages) {
  const page = { address, siteKey, tls, count: blocked, failed: note === "failed" };
  const result = button(page, settings);
  console.log(
    row([
      number,
      code(address) + (note === "failed" ? ", which did not load" : ""),
      result.kind,
      result.blocking ? blockingWords[result.blocking] : "",
      result.blocking ? blocked : "",
      result.form,
      result.number ?? "",
      result.label ?? "",
      result.description,
    ]),
  );
}
console.log("");
console.log(`The name of the button is always "${BUTTON_NAME}".`);

// ---------- Section 4.2: the words about the connection ----------

console.log("");
console.log("== Section 4.2: the words about the connection ==");
console.log(row(["Kind", "First line", "Second line"]));
console.log(row(["---", "---", "---"]));
for (const kind of [
  "encrypted",
  "not-encrypted",
  "this-computer",
  "unverified",
  "weak",
  "file",
  "browser",
  "data",
  "unknown-maker",
  "failed",
]) {
  const [first, second] = connectionLines(kind, "example.org");
  console.log(row([kind, first, second]));
}

// ---------- Section 5.4: the row under the switch ----------

console.log("");
console.log("== Section 5.4: the row under the switch ==");
console.log(row(["Blocking", "Blocked on this page", "The row reads", "Show"]));
console.log(row(["---", "---", "---", "---"]));
for (const [blocking, n] of [
  ["on", 0],
  ["on", 1],
  ["on", 11],
  ["on", 1204],
  ["off-here", 0],
  ["off-everywhere", 0],
  ["unavailable", 0],
]) {
  const result = countRow(blocking, n);
  console.log(row([blockingWords[blocking], blocking === "on" ? n : "", result.text, result.show ? "yes" : "no"]));
}

// ---------- Section 6.3: what the count counts ----------

const request = (from, answer, address, site, kind) => ({ type: "request", from, answer, address, site, kind });
const ad = (from = "page") => request(from, "stop", "https://ads.example.net/banner.js", "example.net", "script");
const pixel = (n) => request("page", "stop", `https://tracker.example/pixel.gif?n=${n}`, "tracker.example", "image");
const beacon = () => request("page", "stop", "https://tracker.example/collect", "tracker.example", "background request");
const standIn = () => request("page", "stand-in", "https://stats.example.com/analytics.js", "example.com", "script");
const passed = () => request("page", "pass", "https://example.org/style.css", "example.org", "style");
const changed = () => request("page", "changed", "https://example.org/article?utm_source=x", "example.org", "document");
const mixed = () => ({ ...request("page", "pass", "http://example.net/old.js", "example.net", "script"), blockedBy: "engine" });

const scenarios = [
  ["A page that asks for nothing the blocker stops", [{ type: "load" }, passed(), passed()]],
  ["Two requests stopped, one let through", [{ type: "load" }, ad(), passed(), pixel(1)]],
  ["The same address asked for three times", [{ type: "load" }, beacon(), beacon(), beacon()]],
  ["A request stopped and answered with a harmless local copy", [{ type: "load" }, standIn()]],
  ["A request sent with part of its address removed", [{ type: "load" }, changed()]],
  ["A request the browser's engine stopped as mixed content", [{ type: "load" }, mixed()]],
  ["Requests from a frame and from a worker of the page", [{ type: "load" }, ad("frame"), ad("worker"), ad()]],
  ["A request from a service worker that belongs to no tab", [{ type: "load" }, ad(), ad("service-worker")]],
  ["Reload: the count starts again", [{ type: "load" }, ad(), pixel(1), { type: "reload" }, ad()]],
  ["A link to another page: the count starts again", [{ type: "load" }, ad(), { type: "load" }]],
  [
    "The address changes and the document stays",
    [{ type: "load" }, ad(), { type: "same-document" }, pixel(1)],
  ],
  [
    "Back to a document that was kept as it was left",
    [{ type: "load" }, ad(), pixel(1), { type: "leave" }, { type: "load" }, ad(), { type: "return" }],
  ],
  [
    "Blocking turned off for the site, and the page reloaded",
    [{ type: "load" }, ad(), pixel(1), { type: "switch", to: "off" }, { type: "reload" }, ad(), pixel(2)],
  ],
];

console.log("");
console.log("== Section 6.3: what the count counts ==");
console.log(row(["#", "What happens in the tab", "Blocked on this page", "Added to the total of all tabs"]));
console.log(row(["---", "---", "---", "---"]));
scenarios.forEach(([what, events], index) => {
  const result = count(events);
  console.log(row([index + 1, what, result.onThisPage, result.total]));
});

// ---------- Section 8.2: the list behind "Show" ----------

const listed = count([
  { type: "load" },
  ad(),
  pixel(1),
  pixel(2),
  beacon(),
  beacon(),
  beacon(),
  standIn(),
  ad("frame"),
  passed(),
  request("page", "stop", "https://cdn.example.net/track.js", "example.net", "script"),
  request("page", "stop", "wss://live.tracker.example/socket", "tracker.example", "connection"),
  request("frame", "stop", "https://ads.example.net/frame.html", "example.net", "frame"),
]);
const list = blockedList(listed.blocked);

console.log("");
console.log("== Section 8.2: the list behind Show ==");
console.log(list.summary);
for (const group of list.groups) {
  console.log(`${group.site}   ${group.count}`);
  for (const address of group.addresses) {
    console.log(`    ${address.kind}   ${address.address}${address.times > 1 ? `   ${address.times} times` : ""}`);
  }
}
const one = blockedList(count([{ type: "load" }, ad()]).blocked);
console.log(one.summary);

// ---------- Section 7.3: the switch, and what it reloads ----------

const tabsOf = () => [
  { id: 1, window: "ordinary", siteKey: "example.org", loadedWith: "on" },
  { id: 2, window: "ordinary", siteKey: "example.org", loadedWith: "on" },
  { id: 3, window: "ordinary", siteKey: "example.com", loadedWith: "on" },
  { id: 4, window: "private", siteKey: "example.org", loadedWith: "on" },
];
const describe = (world, results) =>
  results.map((result) => {
    const tab = world.tabs.find((t) => t.id === result.id);
    const line = waitingLine(tab, result.now);
    return row([
      `${tab.id}: ${tab.siteKey}, ${tab.window} window`,
      blockingWords[result.now],
      result.reloaded ? "reloaded" : `not reloaded: ${result.why}`,
      line ?? "",
    ]);
  });
const heading = () => {
  console.log(row(["Tab", "Blocking is now", "What happens to it", "Line in its panel"]));
  console.log(row(["---", "---", "---", "---"]));
};


const kept = (world) => `Kept in the profile: ${[...world.settings.offSites].join(", ") || "nothing"}.`;
const newWorld = () => ({ settings: { blocker: "on", offSites: new Set() }, tabs: tabsOf() });
const show = (title, world, results, after = []) => {
  console.log("");
  console.log(`**${title}**`);
  console.log("");
  heading();
  describe(world, results).forEach((line) => console.log(line));
  if (after.length) {
    console.log("");
    console.log(after.join(" "));
  }
};

console.log("");
console.log("== Section 7.3: the switch, and what it reloads ==");

let world = newWorld();
show("Case 1: the switch is turned off in tab 1.", world, flip(world, 1), [kept(world)]);

show("Case 2: after case 1, the switch is turned on again in tab 2.", world, flip(world, 2), [kept(world)]);

world = newWorld();
world.tabs[0].form = true;
show(
  "Case 3: the switch is turned off in tab 1, whose page is the answer to a form that was sent.",
  world,
  flip(world, 1),
  [kept(world)],
);

world = newWorld();
world.tabs[0].asks = true;
show(
  "Case 4: the switch is turned off in tab 1, whose page asks before it is left, and the person stays.",
  world,
  flip(world, 1, { stays: true }),
  [kept(world)],
);

world = newWorld();
const privateResults = flip(world, 4);
const afterwards = blockingFor(
  "example.org",
  { ...world.settings, privateOff: new Set(), privateOn: new Set() },
  "private",
);
show("Case 5: the switch is turned off in tab 4, in a private window.", world, privateResults, [
  kept(world),
  `After the last private window is closed, blocking for example.org in a new private window is ${blockingWords[afterwards]}.`,
]);

// A check on the examples themselves: every kind of connection is used.
const used = new Set(pages.map(([, address, , tls, , , note]) => connectionKind({ address, tls, failed: note === "failed" })));
console.log("");
console.log("== Check ==");
console.log(`Kinds of connection in the examples of section 3.4: ${used.size} of 10.`);
