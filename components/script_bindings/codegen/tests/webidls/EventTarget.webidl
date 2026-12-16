/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// An interface with a constructor and an operation: https://dom.spec.whatwg.org/#interface-eventtarget
// `MakeEventTarget` is a legacy factory function (https://webidl.spec.whatwg.org/#LegacyFactoryFunction), as `Image`
// is for `HTMLImageElement`: a second constructor, by another name, on the global. It has an optional argument, as
// `Image`, `Audio` and `Option` do.
[Exposed=Window, LegacyFactoryFunction=MakeEventTarget(DOMString label, optional DOMString note)]
interface EventTarget {
  constructor();
  boolean dispatch(DOMString type);
};
