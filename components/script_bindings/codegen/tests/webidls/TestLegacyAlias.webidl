/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// An alias on the global: https://webidl.spec.whatwg.org/#LegacyWindowAlias
[Exposed=Window, LegacyWindowAlias=TestAlias]
interface TestLegacyAlias {
  readonly attribute DOMString name;
};
