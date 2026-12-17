/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// The default `toJSON`, which collects the attributes of the interface and of its ancestors that have one, the
// oldest ancestor's first: https://webidl.spec.whatwg.org/#default-tojson-steps
[Exposed=Window]
interface TestJson {
  [Default] object toJSON();
  readonly attribute DOMString kind;
  readonly attribute long id;
};
