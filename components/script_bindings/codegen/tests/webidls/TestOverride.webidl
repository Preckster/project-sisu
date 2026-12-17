/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Both kinds of property on one interface, with the two extended attributes that change what a proxy does:
// https://webidl.spec.whatwg.org/#LegacyOverrideBuiltIns and
// https://webidl.spec.whatwg.org/#LegacyUnenumerableNamedProperties (`HTMLCollection` and `NodeList` are
// near it in the real set).

[Exposed=Window, LegacyOverrideBuiltIns, LegacyUnenumerableNamedProperties]
interface TestOverride {
  readonly attribute unsigned long length;
  getter DOMString? (unsigned long index);
  getter DOMString? (DOMString name);
  DOMString describe();
};
