/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// A callback function, a callback interface and an event handler: https://webidl.spec.whatwg.org/#idl-callback-function
callback TestCallback = undefined (DOMString message);
[Exposed=Window]
callback interface TestObserver {
  undefined handle(DOMString message);
};

[Exposed=Window]
interface TestCallbacks {
  undefined each(TestCallback callback);
  undefined observe(TestObserver observer);
  attribute TestCallback? onmessage;
};
