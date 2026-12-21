// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The prelude for the six kernels of docs/design/boa-swap/probe/bench/kernels.js: it needs
// `print`, and neither engine has one in a bare global object. `__flush()` gives the lines.
var __lines = [];
function print(text) {
  __lines.push(String(text));
}
function __flush() {
  return __lines.join("\n");
}
