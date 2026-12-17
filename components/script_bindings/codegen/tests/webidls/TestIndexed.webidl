/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Indexed properties: https://webidl.spec.whatwg.org/#idl-indexed-properties. The set has `DOMTokenList` (an indexed
// getter); this one has what it does not: an indexed setter. `TestNamed` and `TestOverride` have the named
// properties, with a setter and a deleter, and with `[LegacyOverrideBuiltIns]` and
// `[LegacyUnenumerableNamedProperties]` on an interface that has both kinds of property.

[Exposed=Window]
interface TestIndexed {
  readonly attribute unsigned long length;
  getter DOMString? item(unsigned long index);
  setter undefined (unsigned long index, DOMString value);
  DOMString describe();
};
