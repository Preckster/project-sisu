/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// An interface that has the default `toJSON` of its own, below one that has it too: its object has the attributes
// of both, the ancestor's first (`kind`, `id`, then `flag`):
// https://webidl.spec.whatwg.org/#default-tojson-steps
[Exposed=Window]
interface TestJsonChild : TestJson {
  [Default] object toJSON();
  readonly attribute boolean flag;
};
