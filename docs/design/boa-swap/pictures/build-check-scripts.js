// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The external script of build-check-scripts.html.
log("external ran: 6 x 7 = " + 6 * 7);
// The string is a script with this file's URL, which its error names.
setTimeout("log('timer ran'); null.x;", 0);
setTimeout(() => document.documentElement.classList.remove("reftest-wait"), 20);
null.x;
