/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// A namespace: https://console.spec.whatwg.org/
[ClassString="Console", Exposed=*]
namespace console {
  undefined log(any... messages);
  undefined count(optional DOMString label = "default");
};
