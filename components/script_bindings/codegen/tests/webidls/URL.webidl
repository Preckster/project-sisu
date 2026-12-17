/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Static attributes and operations: https://url.spec.whatwg.org/#url-class
[Exposed=Window]
interface URL {
  constructor(USVString url);
  static boolean canParse(USVString url);
  static readonly attribute DOMString scheme;
  static attribute DOMString lastError;
  readonly attribute USVString href;
};
