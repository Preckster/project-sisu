// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Works the examples of ../../address-field.md through rules.mjs and prints
// the outcome of each. Run it as README.md says, and compare with expected.txt.

import { cut, focusedForm, readTyped, restingForm } from "./rules.mjs";

// The numbers are those of section 3.4 of the document.
const addresses = [
  [1, "https://example.org/guide/start"],
  [2, "https://www.example.co.uk/"],
  [3, "https://example.org:8443/x"],
  [4, "http://example.com/"],
  [5, "https://shop.example.org/catalogue/garden/tools/spades-and-forks/stainless-steel-digging-spade-with-ash-handle?colour=green&size=large&ref=newsletter-2026-12#reviews"],
  [6, "https://de.wikipedia.org/wiki/Z%C3%BCrich"],
  [7, "https://[2001:db8::1]:8443/"],
  [8, "https://example.com.evil.test/login"],
  [9, "https://www.example.com.evil.test/"],
  [10, "https://example.com.account.security.verification.session.login.evil.test/signin"],
  [11, "https://example.com@evil.test/"],
  [12, "https://example.com:login@evil.test/account"],
  [13, "https://example.com%2Flogin@evil.test/"],
  [14, "https://evil.test/https://example.com/login"],
  [15, "https://example.com-account-security.test/"],
  [16, "https://example-com-account-security.test/"],
  [17, "https://not-really-examplecorp-secure-account-verification-centre.com/"],
  [18, "https://evil.test/login%20%20%20%20%20%20%20%20%20%20%20%20example.com"],
  [19, "https://evil.test/%E2%80%AEmoc.elpmaxe//:sptth"],
  [20, "https://evil.test/%F0%9F%94%92%20example.com"],
  [21, "https://evil.test/example.com%E2%81%84login"],
  [21, "https://evil.test/example.com%EF%BC%8Flogin"],
  [22, "http://3232235777/"],
  [23, "http://0x7f.1/"],
  [24, "data:text/html,<h1>https://example.com/login</h1>"],
  [25, "https://b\u00fccher.example/"],
  [26, "https://\u65e5\u672c\u8a9e.jp/"],
  [27, "https://\u043f\u0440\u0438\u043c\u0435\u0440.\u0440\u0444/"],
  [28, "https://\u0441\u043e\u0440.\u0440\u0444/"],
  [29, "https://\u0430\u0440\u0440\u04cf\u0435.com/"],
  [30, "https://\u0455\u0441\u043e\u0440\u0435.example/"],
  [31, "https://p\u0430ypal.com/"],
  [32, "https://\u{1F512}.evil.test/"],
  [33, "https://\uff45\uff58\uff41\uff4d\uff50\uff4c\uff45.com/"],
  [34, "https://googl\u00e9.com/"],
  [35, "https://example.org/%D8%B5%D9%81%D8%AD%D8%A9"],
  [36, "file:///home/ana/notes/2026/address-field/drafts/second/draft.html"],
  [37, "about:settings"],
  [38, "about:blank"],
  [39, "about:newtab"],
  [40, "blob:https://example.org/3f1c6b1e-8a52-4d0e-9f0b-2f6a1c7d9e10"],
  [41, "blob:null/3f1c6b1e-8a52-4d0e-9f0b-2f6a1c7d9e10"],
];

console.log("== Section 3.4: what the field shows ==");
for (const [number, href] of addresses) {
  const form = restingForm(href);
  const chars = [...form.text];
  const strong = chars.slice(form.strong[0], form.strong[1]).join("");
  console.log(`${number}. ${href}`);
  console.log(`   parsed   ${new URL(href).href}`);
  console.log(`   resting  ${form.label ? form.label + " | " : ""}${form.text || "(empty)"}`);
  console.log(`   strong   ${strong || "(nothing)"}`);
  for (const width of [30, 20]) {
    const shown = cut(form, width);
    if (shown !== form.text) console.log(`   ${width} wide  ${shown}`);
  }
  console.log(`   focused  ${focusedForm(href)}`);
  console.log(`   site     ${form.site ?? "(none)"}${form.failed.length ? "   refused by test " + form.failed.join(", ") + " of D6" : ""}`);
}

const typed = [
  "rust programming",
  "example.org",
  "EXAMPLE.org/Path",
  "example.org:8443/x",
  "b\u00fccher.example",
  "social.example/@ana",
  "localhost:8000",
  "printer.local",
  "192.168.1.1:8080/admin",
  "[::1]:3000",
  "2026",
  "1.5",
  "0x7f.1",
  "3232235777",
  "www.example.gov.np", "example.com.bd",
  "readme.md",
  "rust.rs",
  "index.html",
  "node.js",
  "a.b",
  "intranet",
  "intranet/",
  "intranet:8080",
  "c++",
  "define:rust",
  "what is 2+2",
  "user@example.org",
  "? example.org",
  "https://example.org/a b",
  "https://example.org is down",
  "https://example.com@evil.test/",
  "about:settings",
  "data:text/html,<p>hi</p>",
  "/home/ana/page.html",
  "C:\\Users\\ana\\page.html",
  "javascript:alert(1)",
  "JaVaScRiPt:alert(1)",
  "ftp://example.org/",
  "mailto:ana@example.org",
  "example.org\n/second line",
  "   ",
];

console.log("");
console.log("== Section 5.2: what Enter does ==");
for (const text of typed) {
  const result = readTyped(text);
  let outcome = result.kind;
  if (result.kind === "address") outcome = result.url + (result.droppedUserInfo ? "   (user name removed)" : "");
  if (result.kind === "search") outcome = `search for ${JSON.stringify(result.text)}`;
  if (result.kind === "refused") outcome = `refused: ${result.why}`;
  console.log(`${JSON.stringify(text).padEnd(34)} ${(result.rule ?? "S1").padEnd(4)} ${outcome}`);
}
