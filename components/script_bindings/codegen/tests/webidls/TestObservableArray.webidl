/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Observable arrays: https://webidl.spec.whatwg.org/#idl-observable-array. The real set has one, `adoptedStyleSheets`
// of `DocumentOrShadowRoot`, whose items are an interface; this one has a second attribute with a primitive
// item type, which the tests of the glue (`tests/generator_tests/observable_arrays.rs`) use, and an operation
// and an ordinary attribute, for contrast.
[Exposed=Window]
interface TestObservableArray {
  attribute ObservableArray<DOMString> names;
  attribute ObservableArray<EventTarget> targets;
  readonly attribute unsigned long count;
  DOMString describe();
};
