// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The external script of build-check-muted.html. A script loaded from a file is cross-origin to its page, so its
// errors are muted: none of these rejections may be told to the page, though the page is what calls the functions.
setTimeout(eval, 0, "globalThis.mutedTimeout = () => { Promise.reject('muted timeout'); }");
var mutedInterval = setInterval(eval, 0,
    "clearInterval(mutedInterval); globalThis.mutedByInterval = () => { Promise.reject('muted interval'); }");
Promise.resolve("globalThis.mutedJob = () => { Promise.reject('muted job'); }; 0").then(eval);
// Called by a timer of the page: the microtask is not the timer's.
function mutedQueues() {
    queueMicrotask(eval.bind(null, "globalThis.mutedMicrotask = () => { Promise.reject('muted microtask'); }"));
}
