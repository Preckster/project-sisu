/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Promises, as a result, an attribute and an argument, and a member that throws, whose error is a rejection:
// https://webidl.spec.whatwg.org/#idl-promise
[Exposed=Window]
interface TestPromises {
  Promise<undefined> flush();
  Promise<DOMString> read(Promise<long> size);
  readonly attribute Promise<boolean> ready;
  [Throws] Promise<long> measure(long size);
  static Promise<undefined> later(DOMString text);
};
