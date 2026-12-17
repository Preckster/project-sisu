/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// The extended attributes of attributes that need their own setters or checks:
// https://webidl.spec.whatwg.org/#PutForwards
[Exposed=Window]
interface TestAttributeExtras {
  [PutForwards=nodeValue] readonly attribute Node child;
  [PutForwards=value] readonly attribute TestForward target;
  [PutForwards=value] readonly attribute TestForward? maybe;
  [Replaceable] readonly attribute long length;
  [LegacyLenientSetter] readonly attribute DOMString lenient;
  [LegacyLenientThis] attribute DOMString lax;
};
