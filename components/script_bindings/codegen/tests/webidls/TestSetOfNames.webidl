/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// A setlike declaration: https://webidl.spec.whatwg.org/#idl-setlike
// (The name does not end in `Setlike`: `CGConcreteBindingRoot` takes that suffix off the name of an interface to
// find the interface that an iterator is for, and so skips the interface itself. No interface of the real set
// is named so.)
[Exposed=Window]
interface TestSetOfNames {
  setlike<DOMString>;
};
