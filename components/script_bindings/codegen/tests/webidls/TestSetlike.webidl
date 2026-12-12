/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// A setlike declaration: https://webidl.spec.whatwg.org/#idl-setlike
[Exposed=Window]
interface TestSetlike {
  setlike<DOMString>;
};
