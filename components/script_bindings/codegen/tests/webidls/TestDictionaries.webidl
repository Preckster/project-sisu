/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Dictionaries: inheritance, required members, defaults, a nested dictionary, `any`:
// https://webidl.spec.whatwg.org/#idl-dictionaries
dictionary TestBaseOptions {
  boolean enabled = true;
  DOMString name = "";
};

dictionary TestOptions : TestBaseOptions {
  required long count;
  double ratio = 0.5;
  TestBaseOptions nested;
  any extra;
};

[Exposed=Window]
interface TestDictionaries {
  constructor(optional TestOptions options = {});
  TestOptions getOptions();
  undefined setOptions(TestOptions options);
};
