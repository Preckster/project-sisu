/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// A stringifier, the default `toJSON`, an unscopable attribute and an unscopable operation: https://webidl.spec.whatwg.org/#idl-stringifiers
[Exposed=Window]
interface TestMemberExtras {
  stringifier attribute DOMString value;
  [Default] object toJSON();
  [Unscopable] readonly attribute long size;
  [Unscopable] undefined clear();
};
