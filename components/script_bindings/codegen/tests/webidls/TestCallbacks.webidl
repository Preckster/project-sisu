/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// A callback function and an event handler: https://webidl.spec.whatwg.org/#idl-callback-function
// (The callback interfaces that it uses are in TestObserver.webidl and TestListener.webidl: the generator names
// the module of an interface after the interface, so each needs a file of its own, as in webidls/.)
callback TestCallback = undefined (DOMString message);

// Optional and variadic arguments, and a result.
callback TestResultCallback = DOMString (long first, optional DOMString second, any... rest);

// An event handler: a value that is not an object is `null`, and an object that cannot be called is `null` too.
[LegacyTreatNonObjectAsNull]
callback TestHandlerNonNull = any (DOMString event);
typedef TestHandlerNonNull? TestHandler;

// A callback function and a string: an object that can be called is the callback, any other value is the string.
typedef (TestCallback or DOMString) TestCallbackOrString;

// Callbacks as the members of a dictionary.
dictionary TestCallbackOptions {
  TestCallback onDone;
  TestObserver? observer;
  TestHandler onHandler;
};

[Exposed=Window]
interface TestCallbacks {
  [Throws] undefined each(TestCallback callback);
  undefined observe(TestObserver observer);
  [Throws] DOMString listen(TestListener listener);
  [Throws] DOMString compute(TestResultCallback callback);
  [Throws] DOMString describe(TestListener listener);
  [Throws] DOMString fire(DOMString event);
  undefined configure(optional TestCallbackOptions options = {});
  TestCallback? current();
  attribute TestCallback? onmessage;
  attribute TestHandler onhandler;
  attribute TestCallbackOrString action;
};
