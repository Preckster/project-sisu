/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Named properties: https://webidl.spec.whatwg.org/#idl-named-properties, with a getter, a setter and a deleter
// (`Storage` and `DOMStringMap` are the interfaces of the real set that have all three).

[Exposed=Window]
interface TestNamed {
  getter DOMString? namedItem(DOMString name);
  setter undefined (DOMString name, DOMString value);
  deleter undefined (DOMString name);
  DOMString describe();
};
