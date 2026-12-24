// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A script after `shim.js` and before those of the site (`visits.py`): the page finds what the visit before it
// stored (`__stored`) and a window of another size (`__size`). `__state()` gives what this visit leaves behind.
// Cookies are kept by name; one that is set to a time in the past is deleted. A new visit has no session storage.
// What it gives is ASCII in pieces of 300 characters, because `preck-js-measure` cuts a longer line.
(function () {
  "use strict";
  var g = globalThis;
  var stringify = JSON.stringify;
  var stored = g.__stored || { local: [], cookies: [] };
  var size = g.__size;
  delete g.__stored;
  delete g.__size;

  stored.local.forEach(function (pair) { g.localStorage.setItem(pair[0], pair[1]); });
  var cookies = new Map(stored.cookies);

  function setCookie(text) {
    var parts = String(text).split(";");
    var at = parts[0].indexOf("=");
    var name = at < 0 ? "" : parts[0].slice(0, at).trim();
    var gone = parts.slice(1).some(function (part) {
      var pair = part.trim().split("=");
      var key = pair[0].toLowerCase();
      return (key === "max-age" && Number(pair[1]) <= 0) || (key === "expires" && Date.parse(pair[1]) < Date.now());
    });
    if (gone) { cookies.delete(name); } else { cookies.set(name, parts[0].slice(at + 1).trim()); }
  }

  var own = g.document;
  g.document = new Proxy(own, {
    get: function (t, key) {
      if (key !== "cookie") { return t[key]; }
      return Array.from(cookies, function (pair) { return pair[0] ? pair.join("=") : pair[1]; }).join("; ");
    },
    set: function (t, key, value) {
      if (key === "cookie") { setCookie(value); } else { t[key] = value; }
      return true;
    },
  });

  if (size) {
    g.innerWidth = g.outerWidth = size[0];
    g.innerHeight = g.outerHeight = size[1];
  }

  Object.defineProperty(g, "__state", { value: function () {
    var local = [];
    for (var i = 0; i < g.localStorage.length; i++) {
      var key = g.localStorage.key(i);
      local.push([String(key), String(g.localStorage.getItem(key))]);
    }
    var text = stringify({ local: local, cookies: Array.from(cookies) });
    text = text.replace(/[^ -~]/g, function (one) {
      return "\\u" + one.charCodeAt(0).toString(16).padStart(4, "0");
    });
    var lines = [];
    for (var at = 0; at < text.length; at += 300) { lines.push("STATE " + text.slice(at, at + 300) + "|"); }
    return lines.join("\n");
  } });
})();
