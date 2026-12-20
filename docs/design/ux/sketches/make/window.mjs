// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The window and what hangs from it: sketches 1 to 6. Every word that a
// sketch shows is taken from the specification that the index page names
// for it; numbers and names of sites are made up to show the layout.

import { drawWindow, GREY, Sketch, WIDTH } from "./kit.mjs";

const THREE_TABS = [
  { name: "Example Domain", shown: true },
  { name: "The Rust Programming Language" },
  { name: "OpenStreetMap" },
];

function mainWindow() {
  const s = new Sketch(
    1,
    "The main window",
    "A window with the system's title bar, a row of three tabs under it, one toolbar and the page. " +
      "The toolbar holds Back, Forward and Reload, then the address field with the site button at its left end " +
      "and the bookmark star at its right end, then the downloads button and the menu button. " +
      "Below the window, the address field is drawn six more times, once for each state of the site button.",
    690,
  );
  const g = drawWindow(s, {
    h: 380,
    tabs: THREE_TABS,
    count: 11,
    downloads: "Downloads 45%",
  });
  s.pageOfTheWeb(g.x + 1, g.pageTop, g.w - 2, g.pageHeight);

  s.note(g.x + g.w - 150, g.titleBar.y + 14);
  s.note(g.tabs[0].x + g.tabs[0].w - 34, g.tabs[0].y + 4);
  s.note(g.newTab.x + g.newTab.w + 14, g.newTab.y + 14);
  s.note(g.back.x + 52, g.back.y + 38);
  s.note(g.site.x + 13, g.site.y + 38);
  s.note(g.addressX + 80, g.field.y + 41);
  s.note(g.star.x + 14, g.star.y + 38);
  s.note(g.downloads.x + 50, g.downloads.y + 41);
  s.note(g.menu.x + 16, g.menu.y + 41);

  // The same field in its other states.
  let y = 446;
  s.text(20, y, "The address field in each state of the site button", { size: 14, bold: true });
  s.note(380, y - 5, 10);
  y += 14;
  const states = [
    ["Blocking is on, nothing blocked yet", { site: "shield" }],
    ["Blocking is on, 11 requests blocked", { site: "shield", count: 11 }],
    [
      "Blocking is off for this site",
      { site: "struck", address: [["shop.example.net", "strong"], ["/basket", "dim"]] },
    ],
    ["The connection is not encrypted", { site: "warning", address: [["example.com", "strong"], ["/login", "dim"]] }],
    ["Not from a site: a page of the browser's own, or a file", { site: "page", address: [["about:settings", "plain"]], star: "grey" }],
    [
      "The camera is in use: one press stops it",
      {
        site: "shield",
        count: 11,
        beside: [{ words: "Camera in use" }, { words: "Stop", button: true }],
        address: [["meet.example.net", "strong"], ["/room/blue", "dim"]],
      },
    ],
  ];
  states.forEach(([words, options], index) => {
    const column = index % 2;
    const row = Math.floor(index / 2);
    const x = 20 + column * 470;
    const top = y + row * 74;
    s.text(x, top + 16, words, { size: 12, fill: GREY.dim });
    miniField(s, x, top + 24, 450, options);
  });
  return ["01-main-window.svg", s];
}

// The address field by itself, as the toolbar draws it.
function miniField(s, x, y, w, { site, count = null, beside = [], address = [["example.org", "strong"], ["/guide/start", "dim"]], star = "star" }) {
  s.rect(x, y, w, 32, { fill: GREY.paper, stroke: GREY.line, rx: 6 });
  let ax = x + 6;
  s.rect(ax, y + 3, 26, 26, { fill: GREY.chrome, stroke: GREY.soft, rx: 4 });
  s.icon(site, ax + 13, y + 16);
  ax += 32;
  if (count !== null) {
    s.text(ax, y + 21, String(count), { size: 13, bold: true });
    ax += 24;
  }
  if (site === "warning") {
    s.text(ax, y + 21, "Not secure", { size: 13, bold: true });
    ax += 80;
  }
  for (const item of beside) {
    if (item.button) {
      ax += s.button(ax, y + 4, item.words, { h: 24, size: 12 }) + 10;
    } else {
      s.text(ax, y + 21, item.words, { size: 13 });
      ax += 96;
    }
  }
  s.text(ax + 2, y + 21, address, { size: 14 });
  s.icon("star", x + w - 18, y + 16, { grey: star === "grey" });
}

function suggestions() {
  const s = new Sketch(
    2,
    "The address field, open, with what it suggests",
    "The address field has the keyboard and holds the typed words rust bo. A list hangs from it, as wide as the field. " +
      "Its first line says what Enter does: search with Qwant for the typed words. Under it are three rows from this computer, " +
      "each with a title, an address and its kind in words at the right: Switch to tab, Bookmark, History.",
    430,
  );
  const g = drawWindow(s, { h: 370, tabs: THREE_TABS, count: 11, typed: "rust bo" });
  s.pageOfTheWeb(g.x + 1, g.pageTop, g.w - 2, g.pageHeight);
  s.ring(g.field.x, g.field.y, g.field.w, g.field.h);

  const px = g.field.x;
  const pw = g.field.w;
  const py = g.field.y + g.field.h + 8;
  s.panel(px, py, pw, 190);
  s.rect(px + 6, py + 6, pw - 12, 36, { fill: GREY.chrome, stroke: GREY.line, rx: 4 });
  s.text(px + 18, py + 29, [["Enter: ", "strong"], ['search with Qwant for "rust bo"', "plain"]], { size: 14 });
  const rows = [
    ["The Rust Book", [["doc.rust-lang.org", "strong"], ["/book", "dim"]], "Switch to tab"],
    ["Rust by Example", [["doc.rust-lang.org", "strong"], ["/rust-by-example", "dim"]], "Bookmark"],
    ["Rust book reviews", [["example.org", "strong"], ["/reviews/rust", "dim"]], "History"],
  ];
  rows.forEach(([name, address, kind], index) => {
    const ry = py + 52 + index * 44;
    if (index > 0) s.rule(px + 12, ry, pw - 24);
    s.text(px + 18, ry + 27, name, { size: 14 });
    s.text(px + 250, ry + 27, address, { size: 14 });
    s.text(px + pw - 18, ry + 27, kind, { size: 13, fill: GREY.dim, anchor: "end" });
  });

  s.note(g.field.x + 150, g.field.y - 2);
  s.note(px - 2, py + 24);
  s.note(px - 2, py + 118);
  s.note(px + pw + 2, py + 74);
  return ["02-address-field-suggestions.svg", s];
}

function sitePanel() {
  const s = new Sketch(
    3,
    "The site button's panel",
    "A panel hangs from the site button, under the toolbar, and covers the left part of the page. From top to bottom it has: " +
      "the site's name and the host; a sentence on the connection; the switch that blocks ads and trackers on this site, " +
      "the number of requests blocked, and the protection mode with a button that changes it; what this site may do; " +
      "two steps for a site that is not working; and two last lines, for clearing the site's data and for the settings of all sites.",
    730,
  );
  const g = drawWindow(s, {
    h: 670,
    tabs: THREE_TABS,
    count: 11,
    address: [["www.", "dim"], ["example.org", "strong"], ["/guide/start", "dim"]],
  });
  s.pageOfTheWeb(g.x + 1, g.pageTop, g.w - 2, g.pageHeight);
  s.rect(g.site.x - 2, g.site.y - 2, g.site.w + 4, g.site.h + 4, { stroke: GREY.ink, sw: 3, rx: 5 });

  const px = g.site.x;
  const pw = 470;
  const py = g.field.y + g.field.h + 10;
  s.panel(px, py, pw, 520);
  const lx = px + 18;
  const rx = px + pw - 18;
  let y = py + 30;
  s.text(lx, y, "example.org", { size: 17, bold: true });
  y += 22;
  s.text(lx, y, "You are on www.example.org", { size: 13, fill: GREY.dim });
  y += 14;
  s.rule(px + 1, y, pw - 2);

  y += 24;
  s.text(lx, y, "The connection is encrypted.", { size: 14, bold: true });
  y = s.lines(lx, y + 20, ["What you send and receive cannot be read or changed on", "the way. This says nothing about who runs the site."], {
    size: 13,
    gap: 18,
    fill: GREY.dim,
  });
  y -= 6;
  s.rule(px + 1, y, pw - 2);

  y += 26;
  s.text(lx, y, "Block ads and trackers on this site", { size: 14, bold: true });
  s.toggle(rx, y - 17, "On");
  y += 20;
  s.text(lx, y, "Changing this reloads the page.", { size: 13, fill: GREY.dim });
  y += 26;
  s.text(lx, y, "11 requests blocked on this page", { size: 14 });
  s.button(rx, y - 18, "Show", { h: 26, right: true });
  y += 30;
  s.text(lx, y, "Protection mode: Privacy first", { size: 14 });
  s.button(rx, y - 18, "Change mode", { h: 26, right: true });
  y += 16;
  s.rule(px + 1, y, pw - 2);

  y += 24;
  s.text(lx, y, "What this site may do", { size: 14, bold: true });
  y += 26;
  s.text(lx + 12, y, [["Use your location", "plain"], ["   allowed this time, in this tab", "dim"]], { size: 14 });
  s.button(rx, y - 18, "Remove", { h: 26, right: true });
  y += 16;
  s.rule(px + 1, y, pw - 2);

  y += 24;
  s.text(lx, y, "Site not working?", { size: 14, bold: true });
  y += 10;
  s.button(lx + 12, y, "1. Turn blocking off for this site and reload", { h: 28 });
  y += 34;
  s.button(lx + 12, y, "2. Still not working? Tell us about it", { h: 28 });
  y += 40;
  s.rule(px + 1, y, pw - 2);

  y += 10;
  s.button(lx, y, "Clear this site's cookies and data", { h: 28 });
  y += 34;
  s.button(lx, y, "Settings for all sites", { h: 28 });

  // The line that names the mode, in the other mode.
  const nx = px + pw + 40;
  const nw = WIDTH - 20 - nx - 30;
  s.rect(nx, py + 150, nw, 86, { fill: GREY.paper, stroke: GREY.line, dash: "5 4", rx: 6 });
  s.text(nx + 14, py + 174, "The same line in the other mode", { size: 12, fill: GREY.dim });
  s.text(nx + 14, py + 200, "Protection mode: User-friendly", { size: 14 });
  s.button(nx + 14, py + 208, "Change mode", { h: 22, size: 12 });

  s.note(px + pw + 2, py + 30);
  s.note(px + pw + 2, py + 84);
  s.note(px + pw + 2, py + 150);
  s.note(px + pw + 2, py + 270);
  s.note(px + pw + 2, py + 340);
  s.note(px + pw + 2, py + 434);
  return ["03-site-panel.svg", s];
}

function permissionQuestion() {
  const s = new Sketch(
    4,
    "A permission question",
    "A small panel hangs from the site button and covers a strip at the left of the page under the toolbar. " +
      "It says: example.org wants to know your location. Under the sentence are three answers drawn alike: " +
      "Block, Allow this time, Always allow. A last line says that the answer can be changed later, in Site information. " +
      "Beside the site button, in the address field, a label repeats the question: Use your location?",
    400,
  );
  const g = drawWindow(s, {
    h: 340,
    tabs: THREE_TABS,
    count: 11,
    beside: [{ words: "Use your location?", button: true, name: "label" }],
  });
  s.pageOfTheWeb(g.x + 1, g.pageTop, g.w - 2, g.pageHeight);

  const px = g.site.x;
  const pw = 480;
  const py = g.field.y + g.field.h + 10;
  s.panel(px, py, pw, 150);
  s.text(px + 18, py + 32, "example.org wants to know your location.", { size: 15 });
  const widths = [130, 150, 150];
  let bx = px + 18;
  ["Block", "Allow this time", "Always allow"].forEach((words, index) => {
    s.button(bx, py + 56, words, { w: widths[index], h: 34, size: 14 });
    bx += widths[index] + 7;
  });
  s.text(px + 18, py + 124, "You can change your answer later, in Site information.", { size: 13, fill: GREY.dim });

  s.note(g.label.x + g.label.w / 2, g.label.y - 4);
  s.note(px + pw + 2, py + 28);
  s.note(px + pw + 2, py + 73);
  s.note(px + pw + 2, py + 120);
  return ["04-permission-question.svg", s];
}

function newTabPage() {
  const s = new Sketch(
    5,
    "The new tab page",
    "A new tab, in front of two others. The address field is empty, has the keyboard and says: Search or enter an address. " +
      "The page under it has the heading Your sites, a button with a plus sign and the line: Nothing is here until you pin a site. " +
      "Under that, two lines count what was blocked in the last 7 days and say that the count is kept on this computer and never sent anywhere.",
    420,
  );
  const g = drawWindow(s, {
    h: 360,
    title: "New tab",
    tabs: [{ name: "Example Domain" }, { name: "The Rust Programming Language" }, { name: "New tab", shown: true }],
    site: "page",
    typed: "",
    star: "grey",
    back: false,
    reload: false,
  });
  s.ring(g.field.x, g.field.y, g.field.w, g.field.h);
  s.text(g.addressX + 10, g.field.y + 21, "Search or enter an address", { size: 14, fill: GREY.dim });
  s.rect(g.x + 1, g.pageTop, g.w - 2, g.pageHeight, { fill: GREY.page, stroke: "none" });

  const lx = g.x + 70;
  let y = g.pageTop + 54;
  s.text(lx, y, "Your sites", { size: 18, bold: true });
  y += 22;
  s.iconButton("plus", lx, y, { size: 40 });
  s.text(lx + 56, y + 26, "Nothing is here until you pin a site.", { size: 14 });
  y += 84;
  s.text(lx, y, "Blocked in the last 7 days: 214 requests on 37 sites.", { size: 14 });
  s.text(lx, y + 22, "Counted on this computer. Never sent anywhere.", { size: 13, fill: GREY.dim });

  s.note(g.addressX + 240, g.field.y + 16);
  s.note(g.site.x + 13, g.site.y + 38);
  s.note(lx - 22, g.pageTop + 96);
  s.note(lx - 22, y - 4);
  s.text(g.x + g.w - 16, g.y + g.h - 14, "a page of the browser's own: opening it asks no server for anything", {
    size: 12,
    fill: GREY.dim,
    anchor: "end",
    italic: true,
  });
  return ["05-new-tab-page.svg", s];
}

function menu() {
  const s = new Sketch(
    6,
    "The menu",
    "The menu hangs from the button at the right end of the toolbar, which carries a dot because an update is waiting. " +
      "Its first line says that version 1.4.3 has been downloaded and is installed at the next start. " +
      "Then four groups: Open a new tab, New window, New private window; Bookmarks, History, Downloads; " +
      "Zoom with a minus button, 100% and a plus button, Find in page, Print; Settings, About. Commands that have keys show them at the right. " +
      "The menu is drawn complete; an entry whose command is not built yet is left out until it is.",
    650,
  );
  const g = drawWindow(s, { h: 590, tabs: THREE_TABS, count: 11, menuDot: true });
  s.pageOfTheWeb(g.x + 1, g.pageTop, g.w - 2, g.pageHeight);
  s.ring(g.menu.x, g.menu.y, g.menu.w, g.menu.h);

  const pw = 340;
  const px = g.menu.x + g.menu.w - pw;
  const py = g.menu.y + g.menu.h + 10;
  s.panel(px, py, pw, 440);
  const lx = px + 18;
  const rx = px + pw - 18;
  let y = py + 14;
  s.rect(px + 8, y - 4, pw - 16, 52, { fill: GREY.chrome, stroke: GREY.soft, rx: 4 });
  s.lines(lx, y + 16, ["Version 1.4.3 has been downloaded. It is", "installed when you next start the browser."], { size: 13, gap: 18 });
  y += 62;

  const groups = [
    [
      ["Open a new tab", "Ctrl+T"],
      ["New window", ""],
      ["New private window", ""],
    ],
    [
      ["Bookmarks", "Ctrl+Shift+O"],
      ["History", "Ctrl+H"],
      ["Downloads", "Ctrl+J"],
    ],
    [
      ["Zoom", "zoom"],
      ["Find in page", "Ctrl+F"],
      ["Print", ""],
    ],
    [
      ["Settings", "Ctrl+,"],
      ["About", ""],
    ],
  ];
  groups.forEach((group, index) => {
    if (index > 0) {
      s.rule(px + 1, y - 2, pw - 2);
      y += 8;
    }
    for (const [words, keys] of group) {
      s.text(lx, y + 18, words, { size: 14 });
      if (keys === "zoom") {
        s.button(rx - 122, y, "-", { w: 30, h: 26, size: 15 });
        s.text(rx - 61, y + 18, "100%", { size: 13, anchor: "middle" });
        s.button(rx - 30, y, "+", { w: 30, h: 26, size: 15 });
      } else if (keys) {
        s.text(rx, y + 18, keys, { size: 13, fill: GREY.dim, anchor: "end" });
      }
      y += 30;
    }
    y += 4;
  });

  s.note(g.menu.x + 16, g.menu.y - 8);
  s.note(px - 2, py + 36);
  s.note(px - 2, py + 92);
  s.note(px - 2, py + 284);
  s.note(px - 2, py + 410);
  return ["06-menu.svg", s];
}

export const WINDOW_SKETCHES = [mainWindow, suggestions, sitePanel, permissionQuestion, newTabPage, menu];
