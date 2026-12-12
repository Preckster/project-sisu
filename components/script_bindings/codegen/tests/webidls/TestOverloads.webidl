/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Overloads, by the number and by the type of the arguments: https://webidl.spec.whatwg.org/#idl-overloading
[Exposed=Window]
interface TestOverloads {
  undefined send();
  undefined send(Node node);
  undefined send(DOMString data, optional boolean flag = false);
  undefined send(long width, long height);
};
