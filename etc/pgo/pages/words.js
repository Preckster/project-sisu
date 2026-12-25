// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// What the training pages fill themselves with: the same words on every run.

let seed = 7;
const random = (n) => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
const words = ["water", "stone", "a", "of", "the", "evening", "in", "light", "between", "and", "yesterday",
  "considerable", "we", "read", "über", "naïve", "coöperate", "to", "it", "was"];
const sentence = (n) => {
  let text = "";
  for (let i = 0; i < n; i++) text += (i ? " " : "") + words[random(words.length)];
  return text + ".";
};
const many = (n, f) => Array.from({ length: n }, (_, i) => f(i)).join("");
