// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A prelude after `shim.js` that counts how often the scripts read something that can be different
// on the next visit: the time, a random number, what the site stored, the size of the window.
// `__mark()` keeps the counts so far (`reads.py` runs it after each script), `__marks()` gives them.
(function () {
  "use strict";
  var g = globalThis;
  var reads = { time: 0, random: 0, stored: 0, window: 0 };
  var marks = [];

  function counted(kind, f) {
    return function () { reads[kind]++; return f.apply(this, arguments); };
  }
  function countedGet(object, name, kind) {
    var value = object[name];
    Object.defineProperty(object, name, {
      get: function () { reads[kind]++; return value; },
      set: function (v) { value = v; },
      configurable: true,
    });
  }

  var RealDate = Date;
  var now = counted("time", RealDate.now);
  var ProxiedDate = new Proxy(RealDate, {
    get: function (t, key) { return key === "now" ? now : Reflect.get(t, key); },
    apply: function (t) { reads.time++; return t(); },
    construct: function (t, args, target) {
      if (args.length === 0) { reads.time++; }
      return Reflect.construct(t, args, target === ProxiedDate ? t : target);
    },
  });
  RealDate.prototype.constructor = ProxiedDate;
  Object.defineProperty(g, "Date", { value: ProxiedDate, writable: true, configurable: true });
  g.performance.now = counted("time", g.performance.now);
  Math.random = counted("random", Math.random);
  g.crypto.getRandomValues = counted("random", g.crypto.getRandomValues);
  g.crypto.randomUUID = counted("random", g.crypto.randomUUID);
  [g.localStorage, g.sessionStorage].forEach(function (storage) {
    storage.getItem = counted("stored", storage.getItem);
    storage.key = counted("stored", storage.key);
  });
  var own = g.document;
  g.document = new Proxy(own, {
    get: function (t, key) { if (key === "cookie") { reads.stored++; } return t[key]; },
    set: function (t, key, value) { t[key] = value; return true; },
  });
  ["innerWidth", "innerHeight", "outerWidth", "outerHeight", "devicePixelRatio"].forEach(function (name) {
    countedGet(g, name, "window");
  });
  g.matchMedia = counted("window", g.matchMedia);

  Object.defineProperty(g, "__mark", { value: function () {
    marks.push([reads.time, reads.random, reads.stored, reads.window].join(" "));
  } });
  Object.defineProperty(g, "__marks", { value: function () { return marks.join("\n"); } });
})();
