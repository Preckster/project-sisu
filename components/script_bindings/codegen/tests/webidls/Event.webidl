/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// A dictionary as the argument of a constructor, and an unforgeable member:
// https://dom.spec.whatwg.org/#interface-event
[Exposed=Window]
interface Event {
  constructor(DOMString type, optional EventInit eventInitDict = {});
  readonly attribute DOMString type;
  [LegacyUnforgeable] readonly attribute boolean isTrusted;
};

dictionary EventInit {
  boolean bubbles = false;
  boolean cancelable = false;
};
