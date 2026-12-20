// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A small drawing kit for rough sketches of the window: boxes, greys and
// plain words, written out as SVG text. It draws no artwork: every shape
// here is a stand-in that says "a button is here" and no more.

export const WIDTH = 960;

// Greys only. Every pair of text and ground used below has a contrast of
// 4.5 to 1 or more, so the sketches can be read on a light and on a dark page.
export const GREY = {
  paper: "#ffffff",
  chrome: "#ececec",
  tab: "#dcdcdc",
  page: "#f6f6f6",
  block: "#dcdcdc",
  soft: "#bdbdbd",
  line: "#7a7a7a",
  dim: "#595959",
  ink: "#1c1c1c",
};

const FONT = "system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif";

const HEADER = `<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

<!-- Written by docs/design/ux/sketches/make/make.mjs. Change the program, not this file. -->
`;

export function escape(text) {
  return String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

const NARROW = new Set("iljtfr.,:;'|!()[] ".split(""));
const WIDE = new Set("mwMW@%".split(""));

// A generous guess at the width of a text in pixels. It is used only to make
// a button wide enough for its words, never to place one word after another.
export function widthOf(text, size = 14, bold = false) {
  let units = 0;
  for (const letter of String(text)) {
    if (NARROW.has(letter)) units += 0.34;
    else if (WIDE.has(letter)) units += 0.9;
    else if (letter >= "A" && letter <= "Z") units += 0.7;
    else units += 0.57;
  }
  return units * size * (bold ? 1.07 : 1);
}

export function cut(text, room, size = 14, bold = false) {
  if (widthOf(text, size, bold) <= room) return text;
  let kept = text;
  while (kept.length > 1 && widthOf(`${kept}…`, size, bold) > room) kept = kept.slice(0, -1);
  return `${kept.trimEnd()}…`;
}

// Breaks a sentence into lines that fit a width, by the same generous guess.
export function wrap(text, room, size = 14) {
  const rows = [];
  let row = "";
  for (const word of text.split(" ")) {
    const longer = row ? `${row} ${word}` : word;
    if (row && widthOf(longer, size) > room) {
      rows.push(row);
      row = word;
    } else {
      row = longer;
    }
  }
  if (row) rows.push(row);
  return rows;
}

function round(number) {
  return Math.round(number * 10) / 10;
}

export class Sketch {
  constructor(number, title, description, height, width = WIDTH) {
    this.number = number;
    this.title = title;
    this.description = description;
    this.height = height;
    this.width = width;
    this.parts = [];
    this.notes = 0;
    this.rect(0, 0, width, height, { fill: GREY.paper, stroke: "none" });
    this.text(20, 26, `${number}. ${title}`, { size: 16, bold: true });
    if (width === WIDTH) {
      this.text(width - 20, 26, "Rough sketch: where things are, not how they look", {
        size: 12,
        fill: GREY.dim,
        anchor: "end",
      });
    }
  }

  add(part) {
    this.parts.push(part);
  }

  rect(x, y, w, h, { fill = "none", stroke = GREY.line, sw = 1, rx = 0, dash = null } = {}) {
    const dashed = dash ? ` stroke-dasharray="${dash}"` : "";
    const corner = rx ? ` rx="${rx}"` : "";
    this.add(
      `<rect x="${round(x)}" y="${round(y)}" width="${round(w)}" height="${round(h)}"${corner} fill="${fill}" stroke="${stroke}" stroke-width="${sw}"${dashed}/>`,
    );
  }

  line(x1, y1, x2, y2, { stroke = GREY.line, sw = 1, dash = null } = {}) {
    const dashed = dash ? ` stroke-dasharray="${dash}"` : "";
    this.add(
      `<line x1="${round(x1)}" y1="${round(y1)}" x2="${round(x2)}" y2="${round(y2)}" stroke="${stroke}" stroke-width="${sw}"${dashed}/>`,
    );
  }

  path(d, { fill = "none", stroke = GREY.ink, sw = 1.6 } = {}) {
    this.add(
      `<path d="${d}" fill="${fill}" stroke="${stroke}" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round"/>`,
    );
  }

  circle(cx, cy, r, { fill = "none", stroke = GREY.ink, sw = 1.4 } = {}) {
    this.add(`<circle cx="${round(cx)}" cy="${round(cy)}" r="${r}" fill="${fill}" stroke="${stroke}" stroke-width="${sw}"/>`);
  }

  // One line of text. `runs` may be a string, or a list of [words, style]
  // pairs, where a style is "strong", "dim" or "plain".
  text(x, y, runs, { size = 14, bold = false, fill = GREY.ink, anchor = "start", italic = false } = {}) {
    const weight = bold ? ' font-weight="700"' : "";
    const slant = italic ? ' font-style="italic"' : "";
    const place = anchor === "start" ? "" : ` text-anchor="${anchor}"`;
    let inside;
    if (typeof runs === "string") {
      inside = escape(runs);
    } else {
      inside = runs
        .map(([words, style]) => {
          if (style === "strong") return `<tspan font-weight="700" fill="${GREY.ink}">${escape(words)}</tspan>`;
          if (style === "dim") return `<tspan fill="${GREY.dim}">${escape(words)}</tspan>`;
          return `<tspan>${escape(words)}</tspan>`;
        })
        .join("");
    }
    this.add(
      `<text x="${round(x)}" y="${round(y)}" font-size="${size}"${weight}${slant}${place} fill="${fill}" xml:space="preserve">${inside}</text>`,
    );
  }

  // Several lines, one under the other. Returns the y of the line after the last.
  lines(x, y, rows, { size = 14, gap = 20, fill = GREY.ink, bold = false } = {}) {
    let at = y;
    for (const row of rows) {
      this.text(x, at, row, { size, fill, bold });
      at += gap;
    }
    return at;
  }

  // A button with words. Returns its width.
  button(x, y, words, { w = null, h = 28, size = 13, bold = false, grey = false, fill = GREY.chrome, right = false } = {}) {
    const width = w ?? Math.ceil(widthOf(words, size, bold) + 22);
    const left = right ? x - width : x;
    this.rect(left, y, width, h, { fill, stroke: grey ? GREY.soft : GREY.line, rx: 4 });
    this.text(left + width / 2, y + h / 2 + size * 0.36, words, {
      size,
      bold,
      anchor: "middle",
      fill: grey ? GREY.dim : GREY.ink,
    });
    return width;
  }

  // A switch that says its state in words.
  toggle(x, y, state, { right = true } = {}) {
    return this.button(x, y, state, { w: 46, h: 24, right, fill: GREY.paper });
  }

  field(x, y, w, words, { h = 30, size = 14, dim = true } = {}) {
    this.rect(x, y, w, h, { fill: GREY.paper, rx: 4 });
    this.text(x + 10, y + h / 2 + size * 0.36, words, { size, fill: dim ? GREY.dim : GREY.ink });
  }

  // The ring that shows where the keyboard is.
  ring(x, y, w, h, { rx = 6 } = {}) {
    this.rect(x - 4, y - 4, w + 8, h + 8, { stroke: GREY.ink, sw: 3, rx });
  }

  // A numbered mark; the index page says what each number points at.
  note(x, y, number = null) {
    this.notes = number ?? this.notes + 1;
    this.circle(x, y, 11, { fill: GREY.ink, stroke: GREY.paper, sw: 2 });
    this.text(x, y + 4.5, String(this.notes), { size: 13, bold: true, fill: GREY.paper, anchor: "middle" });
  }

  // A panel that hangs over the page.
  panel(x, y, w, h) {
    this.rect(x + 4, y + 4, w, h, { fill: GREY.soft, stroke: "none", rx: 6 });
    this.rect(x, y, w, h, { fill: GREY.paper, stroke: GREY.ink, sw: 1.4, rx: 6 });
  }

  rule(x, y, w) {
    this.line(x, y, x + w, y, { stroke: GREY.soft });
  }

  // Grey bars that stand for a page of the web.
  pageOfTheWeb(x, y, w, h, words = "the page") {
    this.rect(x, y, w, h, { fill: GREY.page, stroke: "none" });
    const left = x + Math.min(60, w * 0.08);
    const room = Math.min(w - 2 * (left - x), 560);
    if (h >= 90) {
      this.rect(left, y + 24, room * 0.5, 18, { fill: GREY.block, stroke: "none" });
      let at = y + 58;
      let row = 0;
      while (at + 10 < y + h - 16) {
        const share = [1, 0.94, 0.98, 0.6][row % 4];
        this.rect(left, at, room * share, 8, { fill: GREY.block, stroke: "none" });
        at += row % 4 === 3 ? 30 : 18;
        row += 1;
      }
    }
    this.text(x + w - 16, y + h - 12, words, { size: 12, fill: GREY.dim, anchor: "end", italic: true });
  }

  // The shapes of the buttons that have no words. Stand-ins, not artwork.
  icon(kind, cx, cy, { grey = false } = {}) {
    const stroke = grey ? GREY.soft : GREY.ink;
    const p = (d, extra = {}) => this.path(d, { stroke, ...extra });
    switch (kind) {
      case "back":
        p(`M ${cx + 6} ${cy} H ${cx - 6} M ${cx - 1} ${cy - 5} L ${cx - 6} ${cy} L ${cx - 1} ${cy + 5}`);
        break;
      case "forward":
        p(`M ${cx - 6} ${cy} H ${cx + 6} M ${cx + 1} ${cy - 5} L ${cx + 6} ${cy} L ${cx + 1} ${cy + 5}`);
        break;
      case "reload":
        p(`M ${cx + 6.5} ${cy} A 6.5 6.5 0 1 1 ${cx + 3.2} ${cy - 5.6}`);
        p(`M ${cx + 3.6} ${cy - 9.4} V ${cy - 5.2} H ${cx - 0.6}`);
        break;
      case "menu":
        p(`M ${cx - 7} ${cy - 5} H ${cx + 7} M ${cx - 7} ${cy} H ${cx + 7} M ${cx - 7} ${cy + 5} H ${cx + 7}`);
        break;
      case "close":
        p(`M ${cx - 4} ${cy - 4} L ${cx + 4} ${cy + 4} M ${cx + 4} ${cy - 4} L ${cx - 4} ${cy + 4}`, { sw: 1.4 });
        break;
      case "plus":
        p(`M ${cx - 5} ${cy} H ${cx + 5} M ${cx} ${cy - 5} V ${cy + 5}`);
        break;
      case "shield":
      case "struck":
        p(`M ${cx - 6} ${cy - 7} H ${cx + 6} V ${cy + 1} L ${cx} ${cy + 8} L ${cx - 6} ${cy + 1} Z`);
        if (kind === "struck") p(`M ${cx - 9} ${cy - 9} L ${cx + 9} ${cy + 9}`, { sw: 2 });
        break;
      case "warning":
        p(`M ${cx} ${cy - 8} L ${cx + 8.5} ${cy + 7} H ${cx - 8.5} Z`);
        this.text(cx, cy + 5.5, "!", { size: 12, bold: true, anchor: "middle" });
        break;
      case "page":
        p(`M ${cx - 5} ${cy - 8} H ${cx + 2} L ${cx + 6} ${cy - 4} V ${cy + 8} H ${cx - 5} Z`);
        p(`M ${cx + 2} ${cy - 8} V ${cy - 4} H ${cx + 6}`, { sw: 1.2 });
        break;
      case "star":
      case "kept": {
        const points = [];
        for (let i = 0; i < 10; i += 1) {
          const radius = i % 2 === 0 ? 8 : 3.4;
          const angle = (Math.PI / 5) * i - Math.PI / 2;
          points.push(`${round(cx + radius * Math.cos(angle))} ${round(cy + radius * Math.sin(angle))}`);
        }
        p(`M ${points.join(" L ")} Z`, { fill: kind === "kept" ? GREY.ink : "none", sw: 1.4 });
        break;
      }
      default:
        throw new Error(`no shape called ${kind}`);
    }
  }

  // A button that is a shape and no words.
  iconButton(kind, x, y, { size = 32, grey = false, frame = true } = {}) {
    if (frame) this.rect(x, y, size, size, { fill: GREY.chrome, stroke: grey ? GREY.soft : GREY.line, rx: 4 });
    this.icon(kind, x + size / 2, y + size / 2, { grey });
  }

  svg() {
    const id = `sketch-${this.number}`;
    return [
      HEADER,
      `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${this.width} ${this.height}" width="${this.width}" height="${this.height}" role="img" aria-labelledby="${id}-title ${id}-desc" font-family="${FONT}">`,
      `<title id="${id}-title">${escape(`Sketch ${this.number}: ${this.title}`)}</title>`,
      `<desc id="${id}-desc">${escape(this.description)}</desc>`,
      ...this.parts,
      "</svg>",
      "",
    ].join("\n");
  }
}

// The window: the system's title bar, the row of tabs, the toolbar. Returns
// where its parts are, so that a sketch can hang a panel from one of them.
export function drawWindow(s, options) {
  const {
    x = 20,
    y = 40,
    w = WIDTH - 40,
    h = 400,
    title = "Example Domain",
    tabs = [{ name: "Example Domain", shown: true }],
    site = "shield",
    count = null,
    beside = null,
    address = [["example.org", "strong"], ["/guide/start", "dim"]],
    typed = null,
    star = "star",
    zoom = null,
    downloads = null,
    worded = null,
    menu = true,
    menuDot = false,
    back = true,
    forward = false,
    reload = true,
    loading = false,
  } = options;
  const g = { x, y, w, h };
  s.rect(x, y, w, h, { fill: GREY.paper, stroke: GREY.ink, sw: 1.4 });

  // The system's title bar.
  s.rect(x, y, w, 28, { fill: GREY.paper, stroke: GREY.soft });
  s.text(x + 12, y + 19, cut(`${title} - (name of the browser)`, w - 130, 12), { size: 12, fill: GREY.dim });
  const bx = x + w - 92;
  s.path(`M ${bx} ${y + 15} H ${bx + 10}`, { stroke: GREY.dim, sw: 1.3 });
  s.rect(bx + 30, y + 9, 10, 10, { stroke: GREY.dim, sw: 1.3 });
  s.path(`M ${bx + 62} ${y + 9} L ${bx + 72} ${y + 19} M ${bx + 72} ${y + 9} L ${bx + 62} ${y + 19}`, {
    stroke: GREY.dim,
    sw: 1.3,
  });
  g.titleBar = { x, y, w, h: 28 };

  // The row of tabs.
  const rowY = y + 28;
  s.rect(x, rowY, w, 38, { fill: GREY.chrome, stroke: "none" });
  const room = w - 20 - 40;
  const tabW = Math.max(96, Math.min(220, Math.floor(room / tabs.length) - 4));
  g.tabs = [];
  let tx = x + 10;
  for (const tab of tabs) {
    if (tx + tabW > x + w - 46) break;
    s.rect(tx, rowY + 5, tabW, 33, { fill: tab.shown ? GREY.paper : GREY.tab, stroke: GREY.line, rx: 4 });
    if (tab.shown) {
      s.rect(tx, rowY + 5, tabW, 3, { fill: GREY.ink, stroke: "none" });
      s.rect(tx + 1, rowY + 30, tabW - 2, 9, { fill: GREY.paper, stroke: "none" });
    }
    s.text(tx + 10, rowY + 27, cut(tab.name, tabW - 44, 13, tab.shown), { size: 13, bold: Boolean(tab.shown) });
    s.icon("close", tx + tabW - 16, rowY + 22);
    g.tabs.push({ x: tx, y: rowY + 5, w: tabW, h: 33 });
    tx += tabW + 4;
  }
  g.hidden = tabs.length - g.tabs.length;
  if (g.hidden > 0) {
    // The row scrolls sideways: the edge of the next tab shows that there are more.
    s.rect(tx, rowY + 5, 10, 33, { fill: GREY.tab, stroke: GREY.line });
    s.rect(tx + 9, rowY + 4, 4, 35, { fill: GREY.chrome, stroke: "none" });
    tx += 12;
  }
  s.iconButton("plus", tx + 2, rowY + 7, { size: 28 });
  g.newTab = { x: tx + 2, y: rowY + 7, w: 28, h: 28 };

  // The toolbar.
  const barY = rowY + 38;
  s.rect(x, barY, w, 46, { fill: GREY.paper, stroke: "none" });
  s.line(x, barY + 46, x + w, barY + 46, { stroke: GREY.soft });
  const by = barY + 7;
  s.iconButton("back", x + 10, by, { grey: !back });
  s.iconButton("forward", x + 46, by, { grey: !forward });
  s.iconButton("reload", x + 82, by, { grey: !reload });
  g.back = { x: x + 10, y: by, w: 32, h: 32 };
  g.forward = { x: x + 46, y: by, w: 32, h: 32 };
  g.reload = { x: x + 82, y: by, w: 32, h: 32 };

  let right = x + w - 10;
  if (menu) {
    s.iconButton("menu", right - 32, by);
    g.menu = { x: right - 32, y: by, w: 32, h: 32 };
    if (menuDot) s.circle(right - 5, by + 5, 4.5, { fill: GREY.ink, stroke: GREY.paper, sw: 1.5 });
    right -= 38;
  }
  if (worded) {
    const ww = Math.ceil(widthOf(worded, 13) + 22);
    s.button(right - ww, by, worded, { w: ww, h: 32 });
    right -= ww + 6;
  }
  if (downloads) {
    const dw = Math.ceil(widthOf(downloads, 13) + 22);
    s.button(right - dw, by, downloads, { w: dw, h: 32 });
    s.line(right - dw + 8, by + 27, right - dw + 8 + (dw - 16) * 0.45, by + 27, { stroke: GREY.ink, sw: 2.5 });
    s.line(right - dw + 8 + (dw - 16) * 0.45, by + 27, right - 8, by + 27, { stroke: GREY.soft, sw: 2.5 });
    g.downloads = { x: right - dw, y: by, w: dw, h: 32 };
    right -= dw + 6;
  }

  // The address field, with the site button at its left end and the star at its right.
  const fx = x + 122;
  const fw = right - fx;
  s.rect(fx, by, fw, 32, { fill: GREY.paper, stroke: GREY.line, rx: 6 });
  g.field = { x: fx, y: by, w: fw, h: 32 };
  let ax = fx + 6;
  s.rect(ax, by + 3, 26, 26, { fill: GREY.chrome, stroke: GREY.soft, rx: 4 });
  s.icon(site, ax + 13, by + 16);
  g.site = { x: ax, y: by + 3, w: 26, h: 26 };
  ax += 32;
  if (count !== null) {
    s.text(ax, by + 21, String(count), { size: 13, bold: true });
    ax += widthOf(String(count), 13, true) + 8;
  }
  if (site === "warning") {
    s.text(ax, by + 21, "Not secure", { size: 13, bold: true });
    ax += widthOf("Not secure", 13, true) + 10;
  }
  for (const item of beside ?? []) {
    if (item.button) {
      const bw = s.button(ax, by + 4, item.words, { h: 24, size: 12 });
      if (item.name) g[item.name] = { x: ax, y: by + 4, w: bw, h: 24 };
      ax += bw + 8;
    } else {
      s.text(ax, by + 21, item.words, { size: 13 });
      ax += widthOf(item.words, 13) + 8;
    }
  }
  let endOfText = fx + fw - 8;
  if (star) {
    s.icon(star === "grey" ? "star" : star, fx + fw - 18, by + 16, { grey: star === "grey" });
    g.star = { x: fx + fw - 32, y: by + 3, w: 28, h: 26 };
    endOfText -= 30;
  }
  if (zoom) {
    const zw = Math.ceil(widthOf(zoom, 12) + 16);
    s.button(endOfText - zw, by + 4, zoom, { w: zw, h: 24, size: 12 });
    g.zoom = { x: endOfText - zw, y: by + 4, w: zw, h: 24 };
    endOfText -= zw + 8;
  }
  g.addressX = ax + 2;
  if (typed !== null) {
    s.text(ax + 2, by + 21, typed, { size: 14 });
    const caret = ax + 2 + widthOf(typed, 14) * 0.93 + 2;
    s.line(caret, by + 8, caret, by + 25, { stroke: GREY.ink, sw: 1.4 });
  } else {
    const whole = address.map(([words]) => words).join("");
    const roomForText = endOfText - ax - 4;
    if (address.length < 2 || widthOf(whole, 14, true) <= roomForText) {
      s.text(ax + 2, by + 21, address, { size: 14 });
    } else {
      // Rule D12 of the address field: the end is cut first, the host is never cut from the
      // right, and when the host does not fit its labels go from the front.
      const host = address.slice(0, -1);
      const path = address[address.length - 1][0];
      const hostWidth = host.reduce((sum, [words, style]) => sum + widthOf(words, 14, style === "strong"), 0);
      if (hostWidth + widthOf("/…", 14) <= roomForText) {
        s.text(ax + 2, by + 21, [...host, [cut(path, roomForText - hostWidth, 14), "dim"]], { size: 14 });
      } else {
        const name = host.filter(([, style]) => style === "strong");
        s.text(ax + 2, by + 21, [["…", "dim"], ...name], { size: 14 });
      }
    }
  }

  // A thin line under the toolbar moves while a page loads.
  if (loading) s.rect(x, barY + 45, w * 0.4, 3, { fill: GREY.ink, stroke: "none" });

  g.pageTop = barY + 47;
  g.pageHeight = y + h - g.pageTop - 1;
  return g;
}
