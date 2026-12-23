// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A prelude before `shim.js`: a clock and random numbers that follow from `__seed` alone, so that two
// runs with one seed read the same, and two with different seeds are two visits at different times.
// `__mark()` keeps the path of each script and `__marks()` gives them (`path.py`). The path comes from
// the branch `probe/path-hash` of the Boa fork, whose `JSON.isRawJSON("__path")` gives a hash of all
// instructions that ran since the last call, and their number.
(function () {
  "use strict";
  var g = globalThis;
  var seed = g.__seed;
  delete g.__seed;
  var marks = [];
  var path = JSON.isRawJSON;
  var calls = 0;
  // Another day and hour, and a machine that is a little slower.
  var base = 1798000000000 + seed * 93784567;
  var RealDate = Date;

  function now() { return base + Math.floor(++calls / (2 + seed)); }
  var FixedDate = new Proxy(RealDate, {
    get: function (t, key) { return key === "now" ? now : Reflect.get(t, key); },
    apply: function (t) { return new t(now()).toString(); },
    construct: function (t, args, target) {
      return Reflect.construct(t, args.length === 0 ? [now()] : args, target === FixedDate ? t : target);
    },
  });
  RealDate.prototype.constructor = FixedDate;
  Object.defineProperty(g, "Date", { value: FixedDate, writable: true, configurable: true });

  var state = (seed * 2654435761) >>> 0;
  Math.random = function () {
    state = (state + 0x6D2B79F5) >>> 0;
    var t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };

  Object.defineProperty(g, "__mark", { value: function () { marks.push(path("__path")); } });
  Object.defineProperty(g, "__marks", { value: function () { return marks.join("\n"); } });
})();
