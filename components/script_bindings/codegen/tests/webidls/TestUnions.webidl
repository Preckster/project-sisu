/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Unions (of primitives, with an interface, nullable) and a typedef of one: https://webidl.spec.whatwg.org/#idl-union
typedef (DOMString or long) TestStringOrNumber;

[Exposed=Window]
interface TestUnions {
  attribute TestStringOrNumber value;
  undefined set((DOMString or Node) target, optional (boolean or double)? flag = null);
  (Node or DOMString)? find(DOMString name);
};
