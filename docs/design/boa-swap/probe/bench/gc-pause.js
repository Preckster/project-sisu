// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The page of measure/gc_pause.py: how long one full collection takes in the browser with a tree of `div`
// elements that script made. The tree is that of measure/dom_nodes_real.rs (kind `element`, mode `eager`): up to
// eight children for each parent, level by level, and a property set on one node in ten. It is not in the
// document, so that no style or layout is in the times.
//
// `TestUtils.gc()` (preference `dom_testutils_enabled`) collects in a task of its own and then resolves its
// promise, so a time holds the way through the event loop too. The line for 0 nodes says how much that is,
// together with the page's own heap.
//
// One line for each size, times in milliseconds:
//
//     GCPAUSE <nodes> build <ms> longest <ms> pauses <ms>,<ms>,<ms>,<ms>,<ms> freed <ms>
//
// `longest` is the longest time that 1,000 nodes in a row took to make: the longest stop that script itself saw
// while the tree grew. `pauses` are five collections that free nothing, `freed` the one that frees the tree.
(function () {
  "use strict";

  var longest;

  function build(count) {
    var root = document.createElement("div"), level = [root], made = 1;
    var last = performance.now();
    longest = 0;
    while (made < count) {
      var next = [];
      for (var i = 0; i < level.length && made < count; i++) {
        for (var k = 0; k < 8 && made < count; k++) {
          var child = document.createElement("div");
          if (made % 10 === 0) child.expando = made;
          level[i].appendChild(child);
          next.push(child);
          made++;
          if (made % 1000 === 0) {
            var now = performance.now();
            longest = Math.max(longest, now - last);
            last = now;
          }
        }
      }
      level = next;
    }
    return root;
  }

  // Counts the tree again, so that a tree that was not built or not kept cannot pass for a fast collection.
  function size(root) {
    var count = 1;
    for (var child = root.firstChild; child; child = child.nextSibling) count += size(child);
    return count;
  }

  function collect() {
    var start = performance.now();
    return TestUtils.gc().then(function () { return performance.now() - start; });
  }

  async function measure(count) {
    await collect();
    var start = performance.now();
    var root = count ? build(count) : null;
    var took = performance.now() - start;
    if (!count) longest = 0;
    var pauses = [];
    for (var i = 0; i < 5; i++) pauses.push((await collect()).toFixed(2));
    var found = root ? size(root) : 0;
    if (found !== count) throw new Error("the tree has " + found + " nodes, not " + count);
    root = null;
    var freed = await collect();
    console.log("GCPAUSE " + count + " build " + took.toFixed(0) + " longest " + longest.toFixed(2) +
                " pauses " + pauses.join(",") + " freed " + freed.toFixed(2));
  }

  (async function () {
    try {
      for (var count of [0, 100000, 1000000]) await measure(count);
    } catch (error) {
      console.log("GCPAUSE failed: " + error);
    }
    document.documentElement.classList.remove("reftest-wait");
  })();
})();
