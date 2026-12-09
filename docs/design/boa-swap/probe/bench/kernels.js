// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Six small kernels with no DOM in them, so the same file runs in a page and
// in a bare engine. Each prints one line: name, milliseconds, checksum.
// `print` is supplied by the host (see page.html and src/bin/bench.rs).
(function () {
  "use strict";

  function fib(n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }

  function sieve(limit) {
    var flags = new Uint8Array(limit + 1), count = 0;
    for (var i = 2; i <= limit; i++) {
      if (flags[i] === 0) {
        count++;
        for (var j = i * 2; j <= limit; j += i) flags[j] = 1;
      }
    }
    return count;
  }

  function objects(n) {
    function Vec(x, y, z) { this.x = x; this.y = y; this.z = z; }
    Vec.prototype.add = function (o) { return new Vec(this.x + o.x, this.y + o.y, this.z + o.z); };
    Vec.prototype.dot = function (o) { return this.x * o.x + this.y * o.y + this.z * o.z; };
    var acc = new Vec(0, 0, 0), sum = 0;
    for (var i = 0; i < n; i++) {
      var v = new Vec(i % 7, i % 11, i % 13);
      acc = acc.add(v);
      sum = (sum + v.dot(acc)) % 1000003;
    }
    return sum;
  }

  function arrays(n) {
    var a = [];
    for (var i = 0; i < n; i++) a.push((i * 7919) % 10007);
    var b = a.map(function (x) { return x * 2; })
             .filter(function (x) { return x % 3 !== 0; })
             .sort(function (x, y) { return x - y; });
    return b.reduce(function (s, x) { return (s + x) % 1000003; }, 0) + b.length;
  }

  function strings(n) {
    var parts = [], hits = 0, re = /(\d+)-([a-z]+)/;
    for (var i = 0; i < n; i++) parts.push(i + "-" + String.fromCharCode(97 + (i % 26)) + "x");
    var text = parts.join(" ");
    var words = text.split(" ");
    for (var k = 0; k < words.length; k++) {
      var m = re.exec(words[k]);
      if (m && m[2].length === 2) hits += m[1].length;
    }
    return hits + text.replace(/x/g, "yy").length;
  }

  function json(n) {
    var list = [];
    for (var i = 0; i < n; i++) {
      list.push({ id: i, name: "item" + i, tags: ["a", "b", i % 5], nested: { ok: i % 2 === 0 } });
    }
    var total = 0;
    for (var r = 0; r < 5; r++) {
      var back = JSON.parse(JSON.stringify(list));
      total += back.length + back[n - 1].tags[2];
    }
    return total;
  }

  var kernels = [
    ["fib(27)", function () { return fib(27); }],
    ["sieve(2e6)", function () { return sieve(2000000); }],
    ["objects(3e5)", function () { return objects(300000); }],
    ["arrays(2e5)", function () { return arrays(200000); }],
    ["strings(4e4)", function () { return strings(40000); }],
    ["json(2e4 x5)", function () { return json(20000); }]
  ];

  var total = 0;
  for (var k = 0; k < kernels.length; k++) {
    var t0 = Date.now();
    var result = kernels[k][1]();
    var ms = Date.now() - t0;
    total += ms;
    print("BENCH " + kernels[k][0] + " " + ms + " ms checksum " + result);
  }
  print("BENCH total " + total + " ms");
})();
