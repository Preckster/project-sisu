/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// What `[PutForwards]` of `TestAttributeExtras` writes to, an interface of the small set that has the attribute and
// nothing else: https://webidl.spec.whatwg.org/#PutForwards
[Exposed=Window]
interface TestForward {
  attribute DOMString value;
};
