/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// The global: https://html.spec.whatwg.org/multipage/#the-window-object
// Its members are properties of the global object itself and not of its prototype object: an attribute, an
// operation, a constant and an unforgeable attribute (issue 22 of docs/design/boa-swap/milestone-3.md).
[Global=Window, Exposed=Window]
interface Window {
  [LegacyUnforgeable] readonly attribute Window window;
  attribute DOMString name;
  undefined note(DOMString text);
  const unsigned short ANSWER = 42;
};
