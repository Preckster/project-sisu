/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Errors, optional and default arguments, a variadic argument, and the integer conversions of `[Clamp]` and
// `[EnforceRange]`: https://webidl.spec.whatwg.org/#idl-operations
[Exposed=Window]
interface TestArguments {
  [Throws] undefined fail(DOMString kind);
  [Throws] attribute long limit;
  long sum(long first, long... rest);
  DOMString greet(optional DOMString name);
  long scale(long value, optional long factor = 2, optional boolean negate = false);
  octet clamped([Clamp] octet value);
  long enforced([EnforceRange] long value);
};
