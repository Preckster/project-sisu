// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The external script of build-check-scripts.html.
log("external ran: 6 x 7 = " + 6 * 7);
// No error in the string: the engines differ there. The specification does not mute it, nor does SpiderMonkey. The
// Boa build goes by the file, which a string of a timer shares with the script that set it, and mutes it.
setTimeout("log('timer ran');", 0);
setTimeout(() => more(), 20);
// Muted: the page is not told of this.
Promise.reject("muted rejection");
null.x;
