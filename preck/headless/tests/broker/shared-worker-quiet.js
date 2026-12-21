/* Copyright (c) Preck.Dev

   This Source Code Form is subject to the terms of the Mozilla Public
   License, v. 2.0. If a copy of the MPL was not distributed with this
   file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// The shared worker of shared-worker-frame-inner.html (issue #400, check 37): it asks for
// nothing and answers each page that connects, so that the first process has nothing to refuse
// for it.
onconnect = function (event) {
  event.ports[0].postMessage("connected");
};
