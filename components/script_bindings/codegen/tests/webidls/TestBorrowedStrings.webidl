/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// `DOMString` arguments that the method borrows (`borrowed_strings` in `Bindings.conf`): alone, beside another
// argument, and in a method that is not listed: https://webidl.spec.whatwg.org/#idl-DOMString
[Exposed=Window]
interface TestBorrowedStrings {
  [Throws] boolean matches(DOMString selectors);
  DOMString? closest(DOMString selectors, long depth);
  boolean owned(DOMString text);
};
