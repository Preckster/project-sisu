/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Members that script cannot delete, redefine or replace on an object: https://webidl.spec.whatwg.org/#LegacyUnforgeable
// An attribute that is read only and one that is not, an operation, one that is behind a preference, and one
// member that is an ordinary one, for contrast.
[Exposed=Window]
interface TestUnforgeable {
  [LegacyUnforgeable] readonly attribute long id;
  [LegacyUnforgeable] attribute DOMString label;
  [LegacyUnforgeable] DOMString describe(optional DOMString prefix = "");
  [LegacyUnforgeable, Pref="dom_testbinding_enabled"] readonly attribute boolean hidden;
  readonly attribute long ordinary;
};
