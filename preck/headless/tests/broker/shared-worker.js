/* Copyright (c) Preck.Dev

   This Source Code Form is subject to the terms of the Mozilla Public
   License, v. 2.0. If a copy of the MPL was not distributed with this
   file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// The shared worker of shared-worker.html (issue #95): it asks for a file: address, which its
// process does not hold a file: page for, and tells the page what it was answered.
onconnect = function (event) {
  var port = event.ports[0];
  fetch("file:///preck-smoke-no-such-file").then(
    function () { port.postMessage("fetch answered"); },
    function () { port.postMessage("fetch rejected"); }
  );
};
