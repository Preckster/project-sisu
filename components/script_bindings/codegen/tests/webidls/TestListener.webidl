/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// A callback interface with more than one operation: https://webidl.spec.whatwg.org/#idl-callback-interface
// (`TestObserver` has one. An object that can be called is the one operation of that, and is none of these:
// each operation is read from the object by its name.)
[Exposed=Window]
callback interface TestListener {
  undefined start();
  DOMString finish(long code);
  // A sequence is a new array for each call: only the call's arguments hold it until the call is made.
  DOMString describe(sequence<DOMString> items);
};
