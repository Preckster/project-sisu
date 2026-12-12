/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// A named getter, setter and deleter: https://html.spec.whatwg.org/multipage/webstorage.html#the-storage-interface
[Exposed=Window]
interface Storage {
  readonly attribute unsigned long length;
  getter DOMString? getItem(DOMString key);
  setter undefined setItem(DOMString key, DOMString value);
  deleter undefined removeItem(DOMString key);
};
