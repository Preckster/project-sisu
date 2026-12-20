// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Writes the sketches of docs/design/ux/sketches.md as SVG files.
//
//   node docs/design/ux/sketches/make/make.mjs           writes the files
//   node docs/design/ux/sketches/make/make.mjs --check   fails if a file differs from what would be written
//
// It needs Node and nothing else, reads no file but the sketches themselves
// (for --check), and asks no server for anything.

import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { PAGE_SKETCHES } from "./pages.mjs";
import { WINDOW_SKETCHES } from "./window.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const folder = dirname(here);
const check = process.argv.includes("--check");

const problems = [];
const names = new Set();
for (const draw of [...WINDOW_SKETCHES, ...PAGE_SKETCHES]) {
  const [name, sketch] = draw();
  if (names.has(name)) problems.push(`${name}: two sketches have this name`);
  names.add(name);
  const text = sketch.svg();
  const path = join(folder, name);
  if (!check) {
    writeFileSync(path, text, "utf8");
    console.log(`wrote ${name} (${text.length} characters, ${sketch.notes} numbered marks)`);
  } else if (!existsSync(path)) {
    problems.push(`${name}: not there`);
  } else if (readFileSync(path, "utf8") !== text) {
    problems.push(`${name}: differs from what the program writes`);
  }
}
for (const name of readdirSync(folder)) {
  if (name.endsWith(".svg") && !names.has(name)) problems.push(`${name}: no sketch of this name is drawn`);
}

if (problems.length > 0) {
  for (const problem of problems) console.error(problem);
  process.exitCode = 1;
} else {
  console.log(`${names.size} sketches ${check ? "are as the program writes them" : "written"}`);
}
