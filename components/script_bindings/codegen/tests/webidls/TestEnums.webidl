/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// An enum as an argument, a result and an attribute: https://webidl.spec.whatwg.org/#idl-enums
enum TestDirection { "ltr", "rtl", "auto" };

[Exposed=Window]
interface TestEnums {
  attribute TestDirection direction;
  TestDirection resolve(optional TestDirection hint = "auto");
};
