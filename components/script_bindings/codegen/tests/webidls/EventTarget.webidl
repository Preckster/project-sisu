/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// An interface with a constructor and an operation: https://dom.spec.whatwg.org/#interface-eventtarget
[Exposed=Window]
interface EventTarget {
  constructor();
  boolean dispatch(DOMString type);
};
